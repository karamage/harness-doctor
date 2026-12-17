//! Path-scoped rule files of Claude Code, Cursor and GitHub Copilot (CTX-009).
//!
//! A file without front matter is valid for every tool. When front matter is present it must
//! be closed and, for Claude Code and Copilot, be a YAML mapping whose scoping key has the
//! documented type. Cursor's `.mdc` header is not strict YAML (`globs: *.ts` is common), so
//! only its `key: value` shape and the boolean `alwaysApply` are checked.

use super::markdown::{lines, Document, FrontMatter};
use super::yaml::{self, Node, Value};
use super::Unconfirmed;
use crate::report::Evidence;
use crate::scan::{ReadOutcome, Snapshot};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleFiles {
    /// Files read and checked.
    pub checked: Vec<String>,
    /// Locations that violate CTX-009.
    pub problems: Vec<Evidence>,
    pub unconfirmed: Vec<Unconfirmed>,
}

/// A non-empty string, or a non-empty list of non-empty strings.
fn is_glob_list(node: &Node) -> bool {
    match &node.value {
        Value::Str(s) => !s.trim().is_empty(),
        Value::Seq(items) => !items.is_empty() && items.iter().all(Node::is_non_empty_str),
        _ => false,
    }
}

fn check_yaml(path: &str, yaml_text: &str, first_line: usize, key: &str, problems: &mut Vec<Evidence>) {
    let root = match yaml::parse(yaml_text, first_line) {
        Err(_) => return problems.push(Evidence::line(path, 1)),
        Ok(None) => return,
        Ok(Some(root)) => root,
    };
    if root.as_map().is_none() {
        return problems.push(Evidence::line(path, 1));
    }
    if let Some(entry) = root.entry(key) {
        if !is_glob_list(&entry.value) {
            problems.push(Evidence::at(path, Some(entry.key_line), Some(key.to_string())));
        }
    }
}

fn check_mdc(path: &str, yaml_text: &str, first_line: usize, problems: &mut Vec<Evidence>) {
    for line in lines(yaml_text) {
        let text = line.text.trim();
        let number = line.number + first_line - 1;
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let Some((key, value)) = text.split_once(':') else {
            problems.push(Evidence::line(path, number));
            continue;
        };
        let key = key.trim();
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            problems.push(Evidence::line(path, number));
        } else if key == "alwaysApply" && !matches!(value.trim(), "true" | "false") {
            problems.push(Evidence::at(path, Some(number), Some("alwaysApply".into())));
        }
    }
}

pub fn rule_files(snapshot: &Snapshot) -> RuleFiles {
    let listing = &snapshot.rule_files;
    let mut out = RuleFiles {
        unconfirmed: listing.issues.iter().map(|(p, r)| Unconfirmed::new(Evidence::path(p), *r)).collect(),
        ..RuleFiles::default()
    };
    for path in &listing.files {
        let text = match snapshot.read(path) {
            ReadOutcome::Text(text) => text,
            ReadOutcome::Unreadable(reason) => {
                out.unconfirmed.push(Unconfirmed::new(Evidence::path(path), *reason));
                continue;
            }
            ReadOutcome::Missing => continue,
        };
        out.checked.push(path.clone());
        match Document::parse(text).front_matter {
            FrontMatter::Absent => {}
            FrontMatter::Unclosed => out.problems.push(Evidence::line(path, 1)),
            FrontMatter::Closed { yaml, first_line } => {
                if path.starts_with(".cursor/") {
                    check_mdc(path, &yaml, first_line, &mut out.problems);
                } else if path.starts_with(".github/") {
                    check_yaml(path, &yaml, first_line, "applyTo", &mut out.problems);
                } else {
                    check_yaml(path, &yaml, first_line, "paths", &mut out.problems);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn yaml_problems(text: &str, key: &str) -> usize {
        let mut p = Vec::new();
        check_yaml("f", text, 2, key, &mut p);
        p.len()
    }

    #[test]
    fn claude_and_copilot_keys() {
        assert_eq!(yaml_problems("paths:\n  - \"src/**/*.ts\"", "paths"), 0);
        assert_eq!(yaml_problems("paths: src/**", "paths"), 0);
        assert_eq!(yaml_problems("paths: []", "paths"), 1);
        assert_eq!(yaml_problems("paths: 3", "paths"), 1);
        assert_eq!(yaml_problems("paths: **/*.ts", "paths"), 1, "an unquoted leading * is a YAML alias");
        assert_eq!(yaml_problems("applyTo: \"**/*.py\"", "applyTo"), 0);
        assert_eq!(yaml_problems("- a", "paths"), 1);
    }

    #[test]
    fn cursor_headers_are_lenient() {
        let mut p = Vec::new();
        check_mdc("r.mdc", "description: x\nglobs: *.ts, src/**\nalwaysApply: false", 2, &mut p);
        assert!(p.is_empty(), "{p:?}");
        check_mdc("r.mdc", "alwaysApply: yes\njust text", 2, &mut p);
        assert_eq!(p.len(), 2);
    }
}
