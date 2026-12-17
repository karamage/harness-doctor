//! Facts about specification files: requirement declarations and their verification links.

use super::markdown::{is_heading, Document, FrontMatter};
use super::Unconfirmed;
use crate::reason::Reason;
use crate::report::Evidence;
use crate::scan::{ReadOutcome, Snapshot};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub id: String,
    pub line: usize,
    /// Has a `Verify:`/`Bind:`/`Trace:`/`検証:`/`照合:`/`追跡:` item with a value.
    pub bound: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecState {
    Unreadable(Reason),
    /// The front matter is not closed, so the body cannot be determined.
    BodyUnknown,
    Read {
        non_empty: bool,
        declarations: Vec<Declaration>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecFile {
    pub path: String,
    pub state: SpecState,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Specs {
    pub files: Vec<SpecFile>,
    pub unconfirmed: Vec<Unconfirmed>,
}

const BIND_KEYS: [&str; 6] = ["Verify", "Bind", "Trace", "検証", "照合", "追跡"];

fn strip_bullet(s: &str) -> Option<&str> {
    let rest = s.strip_prefix(['-', '*', '+'])?;
    let trimmed = rest.trim_start();
    (trimmed.len() < rest.len()).then_some(trimmed)
}

/// `^\s*[-*+]\s+\*\*([A-Z][A-Z0-9_]*-[0-9]+)\*\*`
pub fn declaration_id(line: &str) -> Option<&str> {
    let rest = strip_bullet(line.trim_start())?;
    let rest = rest.strip_prefix("**")?;
    let bytes = rest.as_bytes();
    let mut i = 0;
    if !bytes.first()?.is_ascii_uppercase() {
        return None;
    }
    i += 1;
    while i < bytes.len() && (bytes[i].is_ascii_uppercase() || bytes[i].is_ascii_digit() || bytes[i] == b'_') {
        i += 1;
    }
    if bytes.get(i) != Some(&b'-') {
        return None;
    }
    i += 1;
    let digits_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == digits_start || !rest[i..].starts_with("**") {
        return None;
    }
    Some(&rest[..i])
}

/// An indented bullet such as `  - Verify: <value>` (full-width colon accepted).
pub fn is_binding(line: &str) -> bool {
    let trimmed = line.trim_start();
    if trimmed.len() == line.len() {
        return false;
    }
    let Some(item) = strip_bullet(trimmed) else { return false };
    BIND_KEYS.iter().any(|key| {
        item.strip_prefix(key)
            .and_then(|r| r.strip_prefix(':').or_else(|| r.strip_prefix('：')))
            .is_some_and(|value| !value.trim().is_empty())
    })
}

fn declarations(doc: &Document<'_>) -> Vec<Declaration> {
    let mut out: Vec<Declaration> = Vec::new();
    let mut open = false;
    for line in doc.prose() {
        if let Some(id) = declaration_id(line.text) {
            out.push(Declaration { id: id.to_string(), line: line.number, bound: false });
            open = true;
        } else if is_heading(line.text) {
            open = false;
        } else if open && is_binding(line.text) {
            if let Some(last) = out.last_mut() {
                last.bound = true;
            }
        }
    }
    out
}

pub fn specs(snapshot: &Snapshot) -> Specs {
    let listing = &snapshot.specs;
    let files = listing
        .files
        .iter()
        .map(|path| {
            let state = match snapshot.read(path) {
                ReadOutcome::Unreadable(r) => SpecState::Unreadable(*r),
                ReadOutcome::Missing => SpecState::Unreadable(Reason::Io),
                ReadOutcome::Text(text) => {
                    let doc = Document::parse(text);
                    if doc.front_matter == FrontMatter::Unclosed {
                        SpecState::BodyUnknown
                    } else {
                        SpecState::Read { non_empty: doc.body_is_non_empty(), declarations: declarations(&doc) }
                    }
                }
            };
            SpecFile { path: path.clone(), state }
        })
        .collect();
    let unconfirmed = listing.issues.iter().map(|(p, r)| Unconfirmed::new(Evidence::path(p), *r)).collect();
    Specs { files, unconfirmed }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declaration_ids() {
        assert_eq!(declaration_id("- **CSV-001** text"), Some("CSV-001"));
        assert_eq!(declaration_id("  * **A_B2-12** x"), Some("A_B2-12"));
        assert_eq!(declaration_id("+\t**X-1**"), Some("X-1"));
        assert_eq!(declaration_id("- **csv-001**"), None);
        assert_eq!(declaration_id("-**CSV-001**"), None);
        assert_eq!(declaration_id("- CSV-001"), None);
        assert_eq!(declaration_id("- **CSV-**"), None);
        assert_eq!(declaration_id("- **A-B-1**"), None);
        assert_eq!(declaration_id("See **CSV-001**"), None);
    }

    #[test]
    fn bindings() {
        assert!(is_binding("  - Verify: `cmd`"));
        assert!(is_binding("    * 照合：手順"));
        assert!(!is_binding("- Verify: top level"));
        assert!(!is_binding("  - Verify:   "));
        assert!(!is_binding("  - Hint: x"));
        assert!(!is_binding("  - verify: x"));
    }

    #[test]
    fn declaration_blocks_end_at_headings() {
        let text = "- **A-1** x\n# H\n  - Verify: y\n- **A-2** z\n  - Trace: t\n";
        let decls = declarations(&Document::parse(text));
        assert_eq!(decls.iter().map(|d| d.bound).collect::<Vec<_>>(), vec![false, true]);
    }

    #[test]
    fn fenced_declarations_are_ignored() {
        let text = "```\n- **A-1** x\n```\n";
        assert!(declarations(&Document::parse(text)).is_empty());
    }
}
