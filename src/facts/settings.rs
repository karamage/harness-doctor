//! Facts about `.claude/settings.json` (hooks, permissions) and CODEOWNERS.

use super::instructions::is_path_char;
use super::markdown::lines;
use crate::reason::Reason;
use crate::report::Evidence;
use crate::scan::{normalize, Entry, ReadOutcome, Snapshot};
use serde_json::Value;

pub const SETTINGS: &str = ".claude/settings.json";
/// Read in this order; only the first present file counts (GitHub's lookup order).
pub const CODEOWNERS_FILES: [&str; 3] = [".github/CODEOWNERS", "CODEOWNERS", "docs/CODEOWNERS"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Settings {
    Missing,
    Unreadable(Reason),
    Invalid,
    NotObject,
    Object(SettingsObject),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsObject {
    /// `hooks` or `permissions` present but not an object.
    pub type_problems: Vec<Evidence>,
    pub hooks: Hooks,
    pub allow: Allow,
    /// `permissions.defaultMode: "bypassPermissions"` and hook commands that start an agent
    /// with its permission checks or sandbox turned off (GRD-005).
    pub bypass: Vec<Evidence>,
}

/// Command-line flags that turn off an agent's permission prompts or sandbox.
pub const BYPASS_FLAGS: [&str; 2] = ["--dangerously-skip-permissions", "--dangerously-bypass-approvals-and-sandbox"];

pub const CODEX_CONFIG: &str = ".codex/config.toml";

/// The project-scoped Codex CLI configuration.
#[derive(Debug, Clone, PartialEq)]
pub enum CodexConfig {
    Missing,
    Unreadable(Reason),
    Invalid,
    Table(toml::Table),
}

impl CodexConfig {
    /// Places that set `sandbox_mode = "danger-full-access"`, at the top level or in a profile.
    pub fn full_access(&self) -> Vec<Evidence> {
        let CodexConfig::Table(table) = self else { return Vec::new() };
        let danger = |t: &toml::Table| t.get("sandbox_mode").and_then(|v| v.as_str()) == Some("danger-full-access");
        let mut out = Vec::new();
        if danger(table) {
            out.push(Evidence::field(CODEX_CONFIG, "sandbox_mode"));
        }
        if let Some(profiles) = table.get("profiles").and_then(|p| p.as_table()) {
            for (name, profile) in profiles {
                if profile.as_table().is_some_and(danger) {
                    out.push(Evidence::field(CODEX_CONFIG, format!("profiles.{name}.sandbox_mode")));
                }
            }
        }
        out
    }
}

pub fn codex(snapshot: &Snapshot) -> CodexConfig {
    match snapshot.read(CODEX_CONFIG) {
        ReadOutcome::Missing => CodexConfig::Missing,
        ReadOutcome::Unreadable(r) => CodexConfig::Unreadable(*r),
        ReadOutcome::Text(text) => match text.parse::<toml::Table>() {
            Ok(table) => CodexConfig::Table(table),
            Err(_) => CodexConfig::Invalid,
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hooks {
    Absent,
    Parsed {
        commands: Vec<HookCommand>,
        /// Parts of `hooks` whose array structure is not as expected.
        invalid: Vec<Evidence>,
        /// Commands that pass one of [`BYPASS_FLAGS`].
        bypass: Vec<Evidence>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookCommand {
    /// Points at `hooks.<event>[i].hooks[j].command`.
    pub evidence: Evidence,
    pub target: HookTarget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookTarget {
    /// An ordinary command that names no local script.
    NotAScript,
    Regular,
    Missing,
    NotRegular,
    Unconfirmed(Reason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Allow {
    Absent,
    Invalid(Evidence),
    List { broad: Vec<Evidence>, non_string: Vec<Evidence> },
}

const INTERPRETERS: [&str; 4] = ["sh", "bash", "node", "python3"];
const SHELL_CHARS: [char; 17] = ['|', '&', ';', '<', '>', '$', '`', '"', '\'', '(', ')', '*', '?', '~', '{', '}', '\\'];

fn script_target(snapshot: &Snapshot, path: &str) -> HookTarget {
    if path.starts_with('/') {
        return HookTarget::Unconfirmed(Reason::AbsolutePath);
    }
    if !path.chars().all(is_path_char) {
        return HookTarget::Unconfirmed(Reason::UnsupportedValue);
    }
    match normalize("", path) {
        Err(reason) => HookTarget::Unconfirmed(reason),
        Ok(rel) => match snapshot.probe(&rel) {
            Entry::File => HookTarget::Regular,
            Entry::Missing => HookTarget::Missing,
            Entry::Dir | Entry::Other => HookTarget::NotRegular,
            Entry::Unconfirmed(Reason::Symlink) => HookTarget::Unconfirmed(Reason::LinkedReference),
            Entry::Unconfirmed(reason) => HookTarget::Unconfirmed(reason),
        },
    }
}

/// Which script, if any, a hook command statically names (GRD-002).
pub fn hook_target(snapshot: &Snapshot, command: &str) -> HookTarget {
    let command = command.trim();
    if command.contains(SHELL_CHARS) || command.contains('\n') {
        return complex_target(command);
    }
    let tokens: Vec<&str> = command.split_whitespace().collect();
    match tokens.as_slice() {
        [first, ..] if first.starts_with("./") || first.starts_with("../") || first.starts_with('/') => {
            script_target(snapshot, first)
        }
        [interp, path, ..] if INTERPRETERS.contains(interp) && !path.starts_with('-') => script_target(snapshot, path),
        _ => HookTarget::NotAScript,
    }
}

/// A complex shell expression is not evaluated. It is reported as unconfirmed only when one of
/// its segments looks like it starts a local script, so `jq ... | grep ...` stays ignored.
fn complex_target(command: &str) -> HookTarget {
    for segment in command.split(['|', '&', ';', '(', ')', '\n']) {
        let tokens: Vec<&str> =
            segment.split_whitespace().skip_while(|t| t.contains('=') && !t.starts_with(['"', '\'', '$'])).collect();
        let Some(first) = tokens.first() else { continue };
        let quoted = first.starts_with(['"', '\'']);
        let bare = first.trim_start_matches(['"', '\'']);
        let reason = if bare.starts_with('$') || bare.starts_with('`') {
            Some(Reason::DynamicExpression)
        } else if bare.starts_with('/') || bare.starts_with('~') {
            Some(Reason::AbsolutePath)
        } else if bare.starts_with("../") {
            Some(Reason::OutsideRoot)
        } else if bare.starts_with("./") {
            Some(if quoted { Reason::QuotedPath } else { Reason::ComplexCommand })
        } else if INTERPRETERS.contains(&bare) && tokens.len() > 1 {
            Some(match tokens[1].chars().next() {
                Some('"' | '\'') => Reason::QuotedPath,
                Some('$') => Reason::DynamicExpression,
                _ => Reason::ComplexCommand,
            })
        } else {
            None
        };
        if let Some(reason) = reason {
            return HookTarget::Unconfirmed(reason);
        }
    }
    HookTarget::NotAScript
}

fn hooks(snapshot: &Snapshot, hooks: &serde_json::Map<String, Value>) -> Hooks {
    let mut commands = Vec::new();
    let mut invalid = Vec::new();
    let mut bypass = Vec::new();
    let mut bad = |field: String| invalid.push(Evidence::field(SETTINGS, field));
    for (event, groups) in hooks {
        let Some(groups) = groups.as_array() else {
            bad(format!("hooks.{event}"));
            continue;
        };
        for (i, group) in groups.iter().enumerate() {
            let group_field = format!("hooks.{event}[{i}]");
            let Some(list) = group.get("hooks").and_then(Value::as_array) else {
                bad(format!("{group_field}.hooks"));
                continue;
            };
            for (j, hook) in list.iter().enumerate() {
                let hook_field = format!("{group_field}.hooks[{j}]");
                match hook.get("type").and_then(Value::as_str) {
                    Some("command") => match hook.get("command").and_then(Value::as_str) {
                        Some(cmd) => {
                            let evidence = Evidence::field(SETTINGS, format!("{hook_field}.command"));
                            if cmd.split_whitespace().any(|t| BYPASS_FLAGS.contains(&t)) {
                                bypass.push(evidence.clone());
                            }
                            commands.push(HookCommand { evidence, target: hook_target(snapshot, cmd) });
                        }
                        None => bad(format!("{hook_field}.command")),
                    },
                    Some(_) => {}
                    None => bad(format!("{hook_field}.type")),
                }
            }
        }
    }
    Hooks::Parsed { commands, invalid, bypass }
}

fn allow(permissions: Option<&Value>) -> Allow {
    let Some(permissions) = permissions else { return Allow::Absent };
    let Some(permissions) = permissions.as_object() else {
        return Allow::Invalid(Evidence::field(SETTINGS, "permissions"));
    };
    let Some(list) = permissions.get("allow") else { return Allow::Absent };
    let Some(list) = list.as_array() else {
        return Allow::Invalid(Evidence::field(SETTINGS, "permissions.allow"));
    };
    let mut broad = Vec::new();
    let mut non_string = Vec::new();
    for (i, item) in list.iter().enumerate() {
        let ev = Evidence::field(SETTINGS, format!("permissions.allow[{i}]"));
        match item.as_str() {
            Some(s) if matches!(s.trim(), "*" | "Bash" | "Bash(*)") => broad.push(ev),
            Some(_) => {}
            None => non_string.push(ev),
        }
    }
    Allow::List { broad, non_string }
}

pub fn settings(snapshot: &Snapshot) -> Settings {
    let text = match snapshot.read(SETTINGS) {
        ReadOutcome::Missing => return Settings::Missing,
        ReadOutcome::Unreadable(r) => return Settings::Unreadable(*r),
        ReadOutcome::Text(text) => text,
    };
    let root = match serde_json::from_str::<Value>(text) {
        Err(_) => return Settings::Invalid,
        Ok(Value::Object(map)) => map,
        Ok(_) => return Settings::NotObject,
    };
    let mut type_problems = Vec::new();
    let hooks = match root.get("hooks") {
        None => Hooks::Absent,
        Some(Value::Object(map)) => hooks(snapshot, map),
        Some(_) => {
            type_problems.push(Evidence::field(SETTINGS, "hooks"));
            Hooks::Parsed {
                commands: Vec::new(),
                invalid: vec![Evidence::field(SETTINGS, "hooks")],
                bypass: Vec::new(),
            }
        }
    };
    if root.get("permissions").is_some_and(|p| !p.is_object()) {
        type_problems.push(Evidence::field(SETTINGS, "permissions"));
    }
    let allow = allow(root.get("permissions"));
    let mut bypass = Vec::new();
    if root.get("permissions").and_then(|p| p.get("defaultMode")).and_then(Value::as_str) == Some("bypassPermissions") {
        bypass.push(Evidence::field(SETTINGS, "permissions.defaultMode"));
    }
    if let Hooks::Parsed { bypass: hook_bypass, .. } = &hooks {
        bypass.extend(hook_bypass.iter().cloned());
    }
    Settings::Object(SettingsObject { type_problems, hooks, allow, bypass })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Codeowners {
    AllMissing,
    Unreadable { path: &'static str, reason: Reason },
    Read { path: &'static str, rule_line: Option<usize>, rules: Vec<super::codeowners::OwnerRule> },
}

pub fn codeowners(snapshot: &Snapshot) -> Codeowners {
    for path in CODEOWNERS_FILES {
        match snapshot.read(path) {
            ReadOutcome::Missing => continue,
            ReadOutcome::Unreadable(reason) => return Codeowners::Unreadable { path, reason: *reason },
            ReadOutcome::Text(text) => {
                let rule_line = lines(text)
                    .into_iter()
                    .find(|l| {
                        let t = l.text.trim();
                        !t.is_empty() && !t.starts_with('#') && t.split_whitespace().count() >= 2
                    })
                    .map(|l| l.number);
                return Codeowners::Read { path, rule_line, rules: super::codeowners::parse(text) };
            }
        }
    }
    Codeowners::AllMissing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complex_hook_commands() {
        assert_eq!(complex_target("jq -r .tool_input | grep -q foo"), HookTarget::NotAScript);
        assert_eq!(complex_target("npx prettier --write \"$FILE\""), HookTarget::NotAScript);
        assert_eq!(
            complex_target("\"$CLAUDE_PROJECT_DIR\"/.claude/hooks/check.sh"),
            HookTarget::Unconfirmed(Reason::DynamicExpression)
        );
        assert_eq!(complex_target("bash \"./x.sh\""), HookTarget::Unconfirmed(Reason::QuotedPath));
        assert_eq!(complex_target("./a.sh && ./b.sh"), HookTarget::Unconfirmed(Reason::ComplexCommand));
        assert_eq!(complex_target("FOO=1 /usr/bin/x; true"), HookTarget::Unconfirmed(Reason::AbsolutePath));
    }
}
