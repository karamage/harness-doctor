//! Facts about root manifests, lock files and setup instructions.

use super::command::{doc_tokens, is_node_setup, is_rust_setup};
use super::markdown::lines;
use crate::reason::Reason;
use crate::scan::{Entry, ReadOutcome, Snapshot};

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

#[derive(Debug, Clone, PartialEq)]
pub struct Environment {
    pub package_json: JsonManifest,
    pub cargo_toml: TomlManifest,
    /// Every known Node lock name with what is found at the root.
    pub node_locks: Vec<(&'static str, &'static str, Entry)>,
    pub cargo_lock: Entry,
    pub setup_docs: Vec<SetupDoc>,
}

impl Environment {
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
    Environment { package_json, cargo_toml, node_locks, cargo_lock, setup_docs }
}
