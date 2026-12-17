//! Facts about loop declarations: Studio `loop_frames` and spec `worker` front matter.
//!
//! Only explicit keys in the raw front matter count. Nothing is inferred from diagrams and no
//! defaults are filled in.

use super::markdown::{Document, FrontMatter};
use super::yaml::{self, Node, Value};
use super::Unconfirmed;
use crate::reason::Reason;
use crate::report::Evidence;
use crate::scan::{ReadOutcome, Snapshot};

/// What an explicit field holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldValue {
    Missing,
    PositiveInt(i64),
    NonEmptyString,
    /// Present, but neither a positive integer nor a non-empty string.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub value: FieldValue,
    pub evidence: Evidence,
}

impl Field {
    fn read(path: &str, node: Option<&Node>, key: &str, field: String) -> Field {
        let entry = node.and_then(|n| n.entry(key));
        let value = match entry.map(|e| &e.value) {
            None => FieldValue::Missing,
            Some(Node { value: Value::Int(n), .. }) if *n > 0 => FieldValue::PositiveInt(*n),
            Some(n) if n.is_non_empty_str() => FieldValue::NonEmptyString,
            Some(_) => FieldValue::Other,
        };
        Field { value, evidence: Evidence::at(path, entry.map(|e| e.key_line), Some(field)) }
    }

    pub fn positive_int(&self) -> Option<i64> {
        match self.value {
            FieldValue::PositiveInt(n) => Some(n),
            _ => None,
        }
    }

    pub fn is_non_empty_string(&self) -> bool {
        self.value == FieldValue::NonEmptyString
    }
}

/// One element of a Studio workflow's `loop_frames`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub max_iterations: Field,
    pub exit_condition: Field,
    pub escalation_target: Field,
    pub progress_file: Field,
}

/// A spec whose front matter declares a non-empty `worker`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worker {
    pub max_iterations: Field,
    pub stuck_threshold: Field,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Loops {
    pub frames: Vec<Frame>,
    pub workers: Vec<Worker>,
    /// Files whose declarations could not be determined (affects frames).
    pub frames_unconfirmed: Vec<Unconfirmed>,
    /// Spec files whose `worker` declaration could not be determined.
    pub workers_unconfirmed: Vec<Unconfirmed>,
}

/// The front matter mapping of a document, `Ok(None)` when it declares nothing.
fn front_matter(text: &str) -> Result<Option<Node>, Reason> {
    match Document::parse(text).front_matter {
        FrontMatter::Absent => Ok(None),
        FrontMatter::Unclosed => Err(Reason::FrontMatterUnclosed),
        FrontMatter::Closed { yaml, first_line } => match yaml::parse(&yaml, first_line) {
            Ok(node) => Ok(node),
            Err(_) => Err(Reason::SyntaxError),
        },
    }
}

fn worker_declared(node: &Node) -> bool {
    match node.get("worker").map(|n| &n.value) {
        Some(Value::Str(s)) => !s.trim().is_empty(),
        Some(Value::Map(m)) => !m.is_empty(),
        Some(Value::Seq(s)) => !s.is_empty(),
        _ => false,
    }
}

pub fn loops(snapshot: &Snapshot) -> Loops {
    let mut out = Loops::default();

    let studio = &snapshot.studio_workflows;
    out.frames_unconfirmed.extend(studio.issues.iter().map(|(p, r)| Unconfirmed::new(Evidence::path(p), *r)));
    for path in &studio.files {
        let text = match snapshot.read(path) {
            ReadOutcome::Text(text) => text,
            ReadOutcome::Unreadable(r) => {
                out.frames_unconfirmed.push(Unconfirmed::new(Evidence::path(path), *r));
                continue;
            }
            ReadOutcome::Missing => continue,
        };
        let root = match front_matter(text) {
            Ok(Some(root)) => root,
            Ok(None) => continue,
            Err(reason) => {
                out.frames_unconfirmed.push(Unconfirmed::new(Evidence::path(path), reason));
                continue;
            }
        };
        let Some(entry) = root.entry("loop_frames") else { continue };
        match &entry.value.value {
            Value::Null => {}
            Value::Seq(items) => {
                for (i, item) in items.iter().enumerate() {
                    let node = item.as_map().map(|_| item);
                    let f = |key: &str| Field::read(path, node, key, format!("loop_frames[{i}].{key}"));
                    out.frames.push(Frame {
                        max_iterations: f("max_iterations"),
                        exit_condition: f("exit_condition"),
                        escalation_target: f("escalation_target"),
                        progress_file: f("progress_file"),
                    });
                }
            }
            _ => out.frames_unconfirmed.push(Unconfirmed::new(
                Evidence::at(path, Some(entry.key_line), Some("loop_frames".into())),
                Reason::InvalidStructure,
            )),
        }
    }

    let specs = &snapshot.specs;
    out.workers_unconfirmed.extend(specs.issues.iter().map(|(p, r)| Unconfirmed::new(Evidence::path(p), *r)));
    for path in &specs.files {
        let text = match snapshot.read(path) {
            ReadOutcome::Text(text) => text,
            ReadOutcome::Unreadable(r) => {
                out.workers_unconfirmed.push(Unconfirmed::new(Evidence::path(path), *r));
                continue;
            }
            ReadOutcome::Missing => continue,
        };
        match front_matter(text) {
            Ok(Some(root)) if worker_declared(&root) => out.workers.push(Worker {
                max_iterations: Field::read(path, Some(&root), "max_iterations", "max_iterations".into()),
                stuck_threshold: Field::read(path, Some(&root), "stuck_threshold", "stuck_threshold".into()),
            }),
            Ok(_) => {}
            Err(reason) => out.workers_unconfirmed.push(Unconfirmed::new(Evidence::path(path), reason)),
        }
    }
    out
}
