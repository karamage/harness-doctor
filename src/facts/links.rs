//! Relative Markdown links in instruction files and Skills (CTX-008).
//!
//! Only destinations are looked up, never opened. URLs, in-page anchors and e-mail links are
//! ignored. A destination starting with `/` is resolved from the repository root, as GitHub
//! renders it.

use super::instructions::{alias_of, INSTRUCTION_FILES};
use super::markdown::{link_destinations, mask_code_spans, Document, FrontMatter};
use super::Unconfirmed;
use crate::reason::Reason;
use crate::report::Evidence;
use crate::scan::{normalize, Entry, ReadOutcome, Snapshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkTarget {
    /// A regular file or a directory inside the root.
    Present,
    Missing,
    Unconfirmed(Reason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// The document and line of the link. The destination itself is never reported.
    pub evidence: Evidence,
    pub target: LinkTarget,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Links {
    pub links: Vec<Link>,
    /// Documents that exist but could not be read.
    pub unreadable: Vec<Unconfirmed>,
}

/// What a link destination points at, or `None` when it is not a repository path.
fn target(snapshot: &Snapshot, base: &str, dest: &str) -> Option<LinkTarget> {
    let lower = dest.to_ascii_lowercase();
    if dest.starts_with('#') || dest.starts_with("//") || lower.contains("://") {
        return None;
    }
    if ["mailto:", "tel:", "data:", "javascript:"].iter().any(|p| lower.starts_with(p)) {
        return None;
    }
    let path = dest.split(['#', '?']).next().unwrap_or("");
    if path.is_empty() {
        return None;
    }
    if path.contains('%') || path.contains('\\') || path.chars().any(char::is_control) {
        return Some(LinkTarget::Unconfirmed(Reason::UnsupportedValue));
    }
    let (base, path) = match path.strip_prefix('/') {
        Some(rest) => ("", rest),
        None => (base, path),
    };
    if path.is_empty() {
        return Some(LinkTarget::Present);
    }
    Some(match normalize(base, path) {
        // `./`, `..` back to the root and similar point at the root directory itself.
        Err(Reason::OutsideRoot) if normalize(base, &format!("{path}/_")).as_deref() == Ok("_") => LinkTarget::Present,
        Err(reason) => LinkTarget::Unconfirmed(reason),
        Ok(rel) => match snapshot.probe(&rel) {
            Entry::File | Entry::Dir => LinkTarget::Present,
            Entry::Missing | Entry::Other => LinkTarget::Missing,
            Entry::Unconfirmed(Reason::Symlink) => LinkTarget::Unconfirmed(Reason::LinkedReference),
            Entry::Unconfirmed(reason) => LinkTarget::Unconfirmed(reason),
        },
    })
}

fn document_links(snapshot: &Snapshot, path: &str, text: &str, out: &mut Links) {
    let doc = Document::parse(text);
    if doc.front_matter == FrontMatter::Unclosed {
        out.unreadable.push(Unconfirmed::new(Evidence::path(path), Reason::FrontMatterUnclosed));
        return;
    }
    let base = path.rsplit_once('/').map_or("", |(dir, _)| dir);
    for line in doc.prose() {
        for dest in link_destinations(&mask_code_spans(line.text)) {
            if let Some(target) = target(snapshot, base, &dest) {
                out.links.push(Link { evidence: Evidence::line(path, line.number), target });
            }
        }
    }
}

pub fn links(snapshot: &Snapshot) -> Links {
    let mut out = Links::default();
    let docs = INSTRUCTION_FILES
        .iter()
        .filter(|p| alias_of(snapshot, p).is_none())
        .map(|p| p.to_string())
        .chain(snapshot.skills.files.iter().cloned());
    for path in docs {
        match snapshot.read(&path) {
            ReadOutcome::Missing => {}
            ReadOutcome::Unreadable(reason) => out.unreadable.push(Unconfirmed::new(Evidence::path(&path), *reason)),
            ReadOutcome::Text(text) => document_links(snapshot, &path, text, &mut out),
        }
    }
    out
}
