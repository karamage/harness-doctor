//! A static approximation of GitHub's CODEOWNERS matching (GRD-008).
//!
//! Patterns follow the documented subset of gitignore syntax: a leading `/` anchors to the
//! root, a pattern with an inner `/` is relative to the root, a pattern without one matches at
//! any depth, a trailing `/` matches a directory's contents, `*` and `?` stay within one path
//! segment and `**` spans segments. `dir/*` owns only the files directly in `dir`. The last
//! matching rule wins, and a rule without owners leaves the path unowned. Lines that use
//! syntax GitHub does not support (`!`, `[`, `\`) are ignored.

use super::markdown::lines;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerRule {
    pub pattern: String,
    pub owned: bool,
    pub line: usize,
}

pub fn parse(text: &str) -> Vec<OwnerRule> {
    lines(text)
        .into_iter()
        .filter_map(|l| {
            let t = l.text.trim();
            if t.is_empty() || t.starts_with('#') {
                return None;
            }
            let mut tokens = t.split_whitespace();
            let pattern = tokens.next()?;
            if pattern.contains(['!', '[', ']', '\\']) {
                return None;
            }
            let owned = tokens.take_while(|o| !o.starts_with('#')).next().is_some();
            Some(OwnerRule { pattern: pattern.to_string(), owned, line: l.number })
        })
        .collect()
}

fn segment_matches(pattern: &[u8], text: &[u8]) -> bool {
    match (pattern.first(), text.first()) {
        (None, None) => true,
        (Some(b'*'), _) => {
            segment_matches(&pattern[1..], text) || (!text.is_empty() && segment_matches(pattern, &text[1..]))
        }
        (Some(b'?'), Some(_)) => segment_matches(&pattern[1..], &text[1..]),
        (Some(p), Some(t)) if p == t => segment_matches(&pattern[1..], &text[1..]),
        _ => false,
    }
}

fn segments_match(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.first() {
        None => path.is_empty(),
        Some(&"**") => (0..=path.len()).any(|skip| segments_match(&pattern[1..], &path[skip..])),
        Some(p) => {
            !path.is_empty()
                && segment_matches(p.as_bytes(), path[0].as_bytes())
                && segments_match(&pattern[1..], &path[1..])
        }
    }
}

/// Whether one CODEOWNERS pattern applies to the root-relative file `path`.
pub fn pattern_matches(pattern: &str, path: &str) -> bool {
    let anchored = pattern.starts_with('/');
    let body = pattern.trim_start_matches('/');
    let dir_only = body.ends_with('/');
    let body = body.trim_end_matches('/');
    if body.is_empty() {
        return anchored;
    }
    let pat: Vec<&str> = body.split('/').collect();
    let rooted = anchored || pat.len() > 1;
    let files_only = pat.len() > 1 && pat.last() == Some(&"*");
    let segs: Vec<&str> = path.split('/').collect();
    (1..=segs.len()).any(|end| {
        let is_file = end == segs.len();
        if (dir_only && is_file) || (files_only && !is_file) {
            return false;
        }
        let candidate = &segs[..end];
        if rooted {
            segments_match(&pat, candidate)
        } else {
            (0..candidate.len())
                .any(|start| segments_match(&pat, &candidate[start..]) && start + pat.len() <= candidate.len())
        }
    })
}

/// Whether the last rule that matches `path` names at least one owner.
pub fn owned(rules: &[OwnerRule], path: &str) -> bool {
    rules.iter().rev().find(|r| pattern_matches(&r.pattern, path)).is_some_and(|r| r.owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_documented_examples() {
        assert!(pattern_matches("*", "a/b/c.md"));
        assert!(pattern_matches("*.js", "src/x/app.js"));
        assert!(!pattern_matches("*.js", "src/app.ts"));
        assert!(pattern_matches("/build/logs/", "build/logs/a/b.log"));
        assert!(!pattern_matches("/build/logs/", "x/build/logs/a.log"));
        assert!(pattern_matches("docs/*", "docs/getting-started.md"));
        assert!(!pattern_matches("docs/*", "docs/build-app/troubleshooting.md"));
        assert!(pattern_matches("apps/", "x/apps/y.rs"));
        assert!(pattern_matches("/docs/", "docs/a/b.md"));
        assert!(!pattern_matches("/docs/", "x/docs/a.md"));
        assert!(pattern_matches("**/logs", "a/b/logs/x.txt"));
        assert!(pattern_matches(".github/", ".github/workflows/ci.yml"));
        assert!(pattern_matches("/.github/workflows/", ".github/workflows/ci.yml"));
        assert!(pattern_matches("AGENTS.md", "AGENTS.md"));
        assert!(!pattern_matches("/AGENTS.md", "pkg/AGENTS.md"));
    }

    #[test]
    fn last_match_wins_and_empty_owner_unowns() {
        let rules = parse("* @team\n/.github/ \n# comment\n!x @a\n");
        assert_eq!(rules.len(), 2);
        assert!(owned(&rules, "src/a.rs"));
        assert!(!owned(&rules, ".github/workflows/ci.yml"));
        assert!(!owned(&parse(""), "a"));
    }
}
