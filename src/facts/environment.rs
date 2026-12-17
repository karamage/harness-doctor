//! Facts about root manifests, lock files and setup instructions.

use super::command::{doc_tokens, is_node_setup, is_rust_setup};
use super::markdown::lines;
use super::Unconfirmed;
use crate::reason::Reason;
use crate::report::Evidence;
use crate::scan::{Entry, ReadOutcome, Snapshot};
use std::collections::BTreeSet;

/// Node.js lock files and the runner family each belongs to.
pub const NODE_LOCKS: [(&str, &str); 6] = [
    ("package-lock.json", "npm"),
    ("npm-shrinkwrap.json", "npm"),
    ("pnpm-lock.yaml", "pnpm"),
    ("yarn.lock", "yarn"),
    ("bun.lock", "bun"),
    ("bun.lockb", "bun"),
];

/// Documents searched for setup steps (ENV-004).
pub const SETUP_DOCS: [&str; 4] = ["README.md", "README.ja.md", "AGENTS.md", "CLAUDE.md"];

#[derive(Debug, Clone, PartialEq)]
pub enum JsonManifest {
    Missing,
    Unreadable(Reason),
    Invalid,
    NotObject,
    Object(serde_json::Map<String, serde_json::Value>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum TomlManifest {
    Missing,
    Unreadable(Reason),
    Invalid,
    Table(toml::Table),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupState {
    Missing,
    Unreadable(Reason),
    Read { node_lines: Vec<usize>, rust_lines: Vec<usize> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupDoc {
    pub path: &'static str,
    pub state: SetupState,
}

/// Makefile names GNU make looks up, in its order.
pub const MAKEFILES: [&str; 3] = ["GNUmakefile", "makefile", "Makefile"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Makefile {
    Missing,
    Unreadable {
        path: &'static str,
        reason: Reason,
    },
    Read {
        path: &'static str,
        targets: BTreeSet<String>,
        /// False when targets may come from `include` files, pattern rules or variables.
        complete: bool,
    },
}

/// Whether the runtime version of a detected language is pinned in the repository (ENV-007).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pin {
    Found(Vec<Evidence>),
    Missing,
    Unconfirmed(Vec<Unconfirmed>),
}

/// Files that pin a Node.js version, and files that pin a Rust toolchain.
pub const NODE_PIN_FILES: [&str; 5] = [".nvmrc", ".node-version", ".tool-versions", "mise.toml", ".mise.toml"];
pub const RUST_PIN_FILES: [&str; 5] =
    ["rust-toolchain.toml", "rust-toolchain", ".tool-versions", "mise.toml", ".mise.toml"];

#[derive(Debug, Clone, PartialEq)]
pub struct Environment {
    pub package_json: JsonManifest,
    pub cargo_toml: TomlManifest,
    /// Every known Node lock name with what is found at the root.
    pub node_locks: Vec<(&'static str, &'static str, Entry)>,
    pub cargo_lock: Entry,
    pub setup_docs: Vec<SetupDoc>,
    pub makefile: Makefile,
    pub node_pin: Pin,
    pub rust_pin: Pin,
}

impl Environment {
    /// The single runner family of the Node.js lock files present, when there is exactly one.
    pub fn lock_runner(&self) -> Option<(&'static str, &'static str)> {
        let present: Vec<(&str, &str)> =
            self.node_locks.iter().filter(|(_, _, e)| *e == Entry::File).map(|(n, r, _)| (*n, *r)).collect();
        let first = *present.first()?;
        present.iter().all(|(_, r)| *r == first.1).then_some(first)
    }

    /// Script names of the root `package.json`, when it is a readable object.
    pub fn scripts(&self) -> Option<BTreeSet<String>> {
        match &self.package_json {
            JsonManifest::Object(map) => Some(
                map.get("scripts").and_then(|s| s.as_object()).map(|m| m.keys().cloned().collect()).unwrap_or_default(),
            ),
            _ => None,
        }
    }

    /// Node.js is detected by the presence of a root `package.json` (readable or not).
    pub fn has_node(&self) -> bool {
        !matches!(self.package_json, JsonManifest::Missing)
    }

    /// Rust is detected by the presence of a root `Cargo.toml` (readable or not).
    pub fn has_rust(&self) -> bool {
        !matches!(self.cargo_toml, TomlManifest::Missing)
    }
}

pub fn environment(snapshot: &Snapshot) -> Environment {
    let package_json = match snapshot.read("package.json") {
        ReadOutcome::Missing => JsonManifest::Missing,
        ReadOutcome::Unreadable(r) => JsonManifest::Unreadable(*r),
        ReadOutcome::Text(text) => match serde_json::from_str::<serde_json::Value>(text) {
            Ok(serde_json::Value::Object(map)) => JsonManifest::Object(map),
            Ok(_) => JsonManifest::NotObject,
            Err(_) => JsonManifest::Invalid,
        },
    };
    let cargo_toml = match snapshot.read("Cargo.toml") {
        ReadOutcome::Missing => TomlManifest::Missing,
        ReadOutcome::Unreadable(r) => TomlManifest::Unreadable(*r),
        ReadOutcome::Text(text) => match text.parse::<toml::Table>() {
            Ok(table) => TomlManifest::Table(table),
            Err(_) => TomlManifest::Invalid,
        },
    };
    let node_locks = NODE_LOCKS.iter().map(|(name, runner)| (*name, *runner, snapshot.probe(name))).collect();
    let cargo_lock = snapshot.probe("Cargo.lock");
    let setup_docs = SETUP_DOCS
        .iter()
        .map(|path| {
            let state = match snapshot.read(path) {
                ReadOutcome::Missing => SetupState::Missing,
                ReadOutcome::Unreadable(r) => SetupState::Unreadable(*r),
                ReadOutcome::Text(text) => {
                    let mut node_lines = Vec::new();
                    let mut rust_lines = Vec::new();
                    for line in lines(text) {
                        let tokens = doc_tokens(line.text);
                        if is_node_setup(&tokens) {
                            node_lines.push(line.number);
                        }
                        if is_rust_setup(&tokens) {
                            rust_lines.push(line.number);
                        }
                    }
                    SetupState::Read { node_lines, rust_lines }
                }
            };
            SetupDoc { path, state }
        })
        .collect();
    let makefile = makefile(snapshot);
    let node_pin = pin(snapshot, &NODE_PIN_FILES, node_manifest_pin(&package_json));
    let rust_pin = pin(snapshot, &RUST_PIN_FILES, rust_manifest_pin(&cargo_toml));
    Environment { package_json, cargo_toml, node_locks, cargo_lock, setup_docs, makefile, node_pin, rust_pin }
}

fn node_manifest_pin(manifest: &JsonManifest) -> Option<Evidence> {
    let JsonManifest::Object(map) = manifest else { return None };
    let non_empty = |v: Option<&serde_json::Value>| v.and_then(|v| v.as_str()).is_some_and(|s| !s.trim().is_empty());
    if non_empty(map.get("engines").and_then(|e| e.get("node"))) {
        return Some(Evidence::field("package.json", "engines.node"));
    }
    if non_empty(map.get("volta").and_then(|e| e.get("node"))) {
        return Some(Evidence::field("package.json", "volta.node"));
    }
    None
}

fn rust_manifest_pin(manifest: &TomlManifest) -> Option<Evidence> {
    let TomlManifest::Table(table) = manifest else { return None };
    if table.get("package").and_then(|p| p.get("rust-version")).is_some() {
        return Some(Evidence::field("Cargo.toml", "package.rust-version"));
    }
    if table.get("workspace").and_then(|w| w.get("package")).and_then(|p| p.get("rust-version")).is_some() {
        return Some(Evidence::field("Cargo.toml", "workspace.package.rust-version"));
    }
    None
}

fn pin(snapshot: &Snapshot, files: &[&str], manifest: Option<Evidence>) -> Pin {
    let mut found: Vec<Evidence> = manifest.into_iter().collect();
    let mut unsure = Vec::new();
    for name in files {
        match snapshot.probe(name) {
            Entry::File => found.push(Evidence::path(*name)),
            Entry::Unconfirmed(reason) => unsure.push(Unconfirmed::new(Evidence::path(*name), reason)),
            Entry::Missing | Entry::Dir | Entry::Other => {}
        }
    }
    if !found.is_empty() {
        Pin::Found(found)
    } else if !unsure.is_empty() {
        Pin::Unconfirmed(unsure)
    } else {
        Pin::Missing
    }
}

/// Targets defined by rule lines of a Makefile. Recipes, comments, assignments, conditionals
/// and `define` blocks are skipped; special targets such as `.PHONY` are not targets.
pub fn makefile_targets(text: &str) -> (BTreeSet<String>, bool) {
    let mut targets = BTreeSet::new();
    let mut complete = true;
    let mut in_define = false;
    for raw in text.lines() {
        if raw.starts_with('\t') {
            continue;
        }
        let line = raw.split('#').next().unwrap_or("").trim_end();
        let trimmed = line.trim_start();
        if in_define {
            if trimmed.starts_with("endef") {
                in_define = false;
            }
            continue;
        }
        let first = trimmed.split_whitespace().next().unwrap_or("");
        match first {
            "" => continue,
            "define" => {
                in_define = true;
                continue;
            }
            "include" | "-include" | "sinclude" => {
                complete = false;
                continue;
            }
            "ifeq" | "ifneq" | "ifdef" | "ifndef" | "else" | "endif" | "export" | "unexport" | "override" | "vpath" => {
                continue
            }
            _ => {}
        }
        let Some(colon) = trimmed.find(':') else { continue };
        let left = &trimmed[..colon];
        let after = &trimmed[colon + 1..];
        if left.contains('=') || after.starts_with('=') || after.starts_with(":=") {
            continue; // an assignment such as `X = a:b` or `X := y`
        }
        for name in left.split_whitespace() {
            if name.contains('$') || name.contains('%') {
                complete = false;
            } else if !name.starts_with('.') {
                targets.insert(name.to_string());
            }
        }
    }
    (targets, complete)
}

fn makefile(snapshot: &Snapshot) -> Makefile {
    for path in MAKEFILES {
        match snapshot.read(path) {
            ReadOutcome::Missing => continue,
            ReadOutcome::Unreadable(reason) => return Makefile::Unreadable { path, reason: *reason },
            ReadOutcome::Text(text) => {
                let (targets, complete) = makefile_targets(text);
                return Makefile::Read { path, targets, complete };
            }
        }
    }
    Makefile::Missing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makefile_rules() {
        let (t, complete) = makefile_targets(
            ".PHONY: test build\nCC := gcc\nX = a:b\ntest build: deps\n\tcargo test\nfmt::\n# lint:\ndefine T\nfake:\nendef\n",
        );
        assert_eq!(t.into_iter().collect::<Vec<_>>(), vec!["build", "fmt", "test"]);
        assert!(complete);
        let (_, complete) = makefile_targets("include common.mk\nall:\n");
        assert!(!complete);
        let (_, complete) = makefile_targets("%.o: %.c\n");
        assert!(!complete);
    }
}
