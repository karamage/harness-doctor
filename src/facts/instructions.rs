//! Facts about instruction files (`AGENTS.md`, `CLAUDE.md`) and Skills.

use super::command::{doc_commands, DocCommand};
use super::markdown::{only_in_code_spans, Document, FrontMatter};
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
    /// Size of the whole file in bytes, when it was read (CTX-007).
    pub bytes: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstructionState {
    Missing,
    /// A symbolic link to the other root instruction file (`CLAUDE.md -> AGENTS.md`): the
    /// same content under a second name. Its content is judged through the target.
    Alias(&'static str),
    Unreadable(Reason),
    /// The front matter is not closed, so the body cannot be determined.
    BodyUnknown,
    Read {
        non_empty: bool,
        /// Non-blank lines, trimmed (for CTX-005).
        normalized: Vec<String>,
        references: Vec<Reference>,
        /// Lines where `@AGENTS.md` is written only inside code, so it is not imported (CTX-006).
        inert_agents_imports: Vec<usize>,
        /// Simple commands written in the body (CTX-010, ENV-005, ENV-006).
        commands: Vec<DocCommand>,
    },
}

impl Instruction {
    /// Whether the file imports the root `AGENTS.md` with a bare `@` reference.
    pub fn imports_agents(&self) -> bool {
        matches!(&self.state, InstructionState::Read { references, .. }
            if references.iter().any(|r| r.normalized.as_deref() == Some("AGENTS.md")))
    }
}

/// An `@path.md` reference found outside code fences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub line: usize,
    pub target: RefTarget,
    /// The root-relative path the reference resolves to, when it stays inside the root.
    pub normalized: Option<String>,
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

/// The other root instruction file that `path` is a symbolic link to, when that file is a
/// regular file. Such a link adds no content of its own.
pub fn alias_of(snapshot: &Snapshot, path: &str) -> Option<&'static str> {
    let target = snapshot.alias(path)?;
    INSTRUCTION_FILES.iter().copied().find(|p| *p == target && *p != path)
}

pub fn instructions(snapshot: &Snapshot) -> Vec<Instruction> {
    INSTRUCTION_FILES
        .iter()
        .map(|path| {
            let state = match snapshot.read(path) {
                ReadOutcome::Missing => InstructionState::Missing,
                ReadOutcome::Unreadable(Reason::Symlink) if alias_of(snapshot, path).is_some() => {
                    InstructionState::Alias(alias_of(snapshot, path).expect("checked"))
                }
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
                                    .map(|t| Reference {
                                        line: line.number,
                                        target: resolve(snapshot, base, &t[1..]),
                                        normalized: normalize(base, &t[1..]).ok(),
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .collect();
                        let prose: Vec<usize> = doc.prose().iter().map(|l| l.number).collect();
                        let inert_agents_imports = doc
                            .body
                            .iter()
                            .filter(|l| {
                                let in_fence = !prose.contains(&l.number);
                                let mentioned = l.text.split_whitespace().any(|t| t.contains("@AGENTS.md"));
                                mentioned && (in_fence || only_in_code_spans(l.text, "@AGENTS.md"))
                            })
                            .map(|l| l.number)
                            .collect();
                        InstructionState::Read {
                            non_empty: doc.body_is_non_empty(),
                            normalized,
                            references,
                            inert_agents_imports,
                            commands: doc_commands(&doc.body),
                        }
                    }
                }
            };
            let bytes = match snapshot.read(path) {
                ReadOutcome::Text(text) => Some(text.len()),
                _ => None,
            };
            Instruction { path, state, bytes }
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
