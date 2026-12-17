//! Facts about instruction files (`AGENTS.md`, `CLAUDE.md`) and Skills.

use super::markdown::{Document, FrontMatter};
use super::yaml;
use super::Unconfirmed;
use crate::reason::Reason;
use crate::report::Evidence;
use crate::scan::{normalize, Entry, ReadOutcome, Snapshot};

pub const INSTRUCTION_FILES: [&str; 2] = ["AGENTS.md", "CLAUDE.md"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instruction {
    pub path: &'static str,
    pub state: InstructionState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstructionState {
    Missing,
    Unreadable(Reason),
    /// The front matter is not closed, so the body cannot be determined.
    BodyUnknown,
    Read {
        non_empty: bool,
        /// Non-blank lines, trimmed (for CTX-005).
        normalized: Vec<String>,
        references: Vec<Reference>,
    },
}

/// An `@path.md` reference found outside code fences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub line: usize,
    pub target: RefTarget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefTarget {
    Regular,
    Missing,
    NotRegular,
    /// Absolute or climbing above the root. Never looked up.
    Escapes,
    Unconfirmed(Reason),
}

/// `^@[A-Za-z0-9_./-]+[.]md$`
pub fn is_reference_token(token: &str) -> bool {
    let Some(rest) = token.strip_prefix('@') else { return false };
    let Some(stem) = rest.strip_suffix(".md") else { return false };
    !stem.is_empty() && stem.chars().all(is_path_char)
}

/// The path characters allowed in references and hook scripts.
pub fn is_path_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-')
}

fn resolve(snapshot: &Snapshot, base: &str, reference: &str) -> RefTarget {
    match normalize(base, reference) {
        Err(_) => RefTarget::Escapes,
        Ok(rel) => match snapshot.probe(&rel) {
            Entry::File => RefTarget::Regular,
            Entry::Missing => RefTarget::Missing,
            Entry::Dir | Entry::Other => RefTarget::NotRegular,
            Entry::Unconfirmed(Reason::Symlink) => RefTarget::Unconfirmed(Reason::LinkedReference),
            Entry::Unconfirmed(reason) => RefTarget::Unconfirmed(reason),
        },
    }
}

pub fn instructions(snapshot: &Snapshot) -> Vec<Instruction> {
    INSTRUCTION_FILES
        .iter()
        .map(|path| {
            let state = match snapshot.read(path) {
                ReadOutcome::Missing => InstructionState::Missing,
                ReadOutcome::Unreadable(reason) => InstructionState::Unreadable(*reason),
                ReadOutcome::Text(text) => {
                    let doc = Document::parse(text);
                    if doc.front_matter == FrontMatter::Unclosed {
                        InstructionState::BodyUnknown
                    } else {
                        let normalized = doc
                            .body
                            .iter()
                            .map(|l| l.text.trim())
                            .filter(|t| !t.is_empty())
                            .map(str::to_string)
                            .collect();
                        let base = path.rsplit_once('/').map_or("", |(dir, _)| dir);
                        let references = doc
                            .prose()
                            .iter()
                            .flat_map(|line| {
                                line.text
                                    .split_whitespace()
                                    .filter(|t| is_reference_token(t))
                                    .map(|t| Reference { line: line.number, target: resolve(snapshot, base, &t[1..]) })
                                    .collect::<Vec<_>>()
                            })
                            .collect();
                        InstructionState::Read { non_empty: doc.body_is_non_empty(), normalized, references }
                    }
                }
            };
            Instruction { path, state }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub path: String,
    pub state: SkillState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillState {
    Unreadable(Reason),
    Checked {
        /// The trimmed name when it is a non-empty string.
        name: Option<String>,
        name_line: Option<usize>,
        /// Locations that violate CTX-003.
        problems: Vec<Evidence>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Skills {
    pub skills: Vec<Skill>,
    /// Entries under the skill directories that could not be confirmed.
    pub unconfirmed: Vec<Unconfirmed>,
}

fn check_skill(path: &str, text: &str) -> SkillState {
    let doc = Document::parse(text);
    let whole = |line: Option<usize>| SkillState::Checked {
        name: None,
        name_line: None,
        problems: vec![Evidence::at(path, line, None)],
    };
    let (yaml_text, first_line) = match doc.front_matter {
        FrontMatter::Closed { yaml, first_line } => (yaml, first_line),
        FrontMatter::Absent | FrontMatter::Unclosed => return whole(Some(1)),
    };
    let root = match yaml::parse(&yaml_text, first_line) {
        Ok(Some(root)) if root.as_map().is_some() => root,
        _ => return whole(Some(1)),
    };
    let mut problems = Vec::new();
    let mut name = None;
    let mut name_line = None;
    for field in ["name", "description"] {
        let entry = root.entry(field);
        let ok = entry.is_some_and(|e| e.value.is_non_empty_str());
        if !ok {
            problems.push(Evidence::at(path, entry.map(|e| e.key_line), Some(field.to_string())));
        } else if field == "name" {
            let e = entry.expect("checked above");
            name = e.value.as_str().map(|s| s.trim().to_string());
            name_line = Some(e.key_line);
        }
    }
    SkillState::Checked { name, name_line, problems }
}

pub fn skills(snapshot: &Snapshot) -> Skills {
    let listing = &snapshot.skills;
    let skills = listing
        .files
        .iter()
        .map(|path| {
            let state = match snapshot.read(path) {
                ReadOutcome::Text(text) => check_skill(path, text),
                ReadOutcome::Unreadable(reason) => SkillState::Unreadable(*reason),
                ReadOutcome::Missing => SkillState::Unreadable(Reason::Io),
            };
            Skill { path: path.clone(), state }
        })
        .collect();
    let unconfirmed = listing.issues.iter().map(|(p, r)| Unconfirmed::new(Evidence::path(p), *r)).collect();
    Skills { skills, unconfirmed }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_tokens() {
        for ok in ["@docs/foo.md", "@README.md", "@../x.md", "@./a-b_c.md", "@/etc/x.md"] {
            assert!(is_reference_token(ok), "{ok}");
        }
        for ng in ["@docs/foo.txt", "`@docs/foo.md`", "@docs/foo.md,", "docs/foo.md", "@.md", "@docs/fo o.md", "@ü.md"]
        {
            assert!(!is_reference_token(ng), "{ng}");
        }
    }

    #[test]
    fn skill_checks() {
        let ok = check_skill("s", "---\nname: a\ndescription: b\n---\nbody");
        assert!(
            matches!(ok, SkillState::Checked { ref name, ref problems, .. } if name.as_deref() == Some("a") && problems.is_empty())
        );
        let missing = check_skill("s", "---\nname: \"  \"\n---\n");
        assert!(matches!(missing, SkillState::Checked { name: None, ref problems, .. } if problems.len() == 2));
        let none = check_skill("s", "# no front matter");
        assert!(matches!(none, SkillState::Checked { ref problems, .. } if problems.len() == 1));
    }
}
