//! Offline rule documentation for `harness explain` and `harness rules`, taken from the
//! bundled docs/rules.md so that the reference and the binary never disagree.

use crate::rules::{Rule, RULES};
use std::fmt::Write as _;

const RULES_MD: &str = include_str!("../docs/rules.md");
const DOCS_URL: &str = "https://github.com/karamage/harness-doctor/blob/main/docs/rules.md";

/// The cells of a Markdown table row; `\|` is a literal pipe inside a cell.
fn cells(row: &str) -> Vec<String> {
    let row = row.trim().trim_start_matches('|').trim_end_matches('|');
    let mut out = vec![String::new()];
    let mut chars = row.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                out.last_mut().expect("never empty").push('|');
                chars.next();
            }
            '|' => out.push(String::new()),
            _ => out.last_mut().expect("never empty").push(c),
        }
    }
    out.iter().map(|c| c.trim().to_string()).collect()
}

/// The `## <category>` section of the reference.
fn section(rule: &Rule) -> &'static str {
    let heading = format!("## {}", rule.category.as_str());
    let Some(start) = RULES_MD.lines().position(|l| l.starts_with(&heading)) else { return "" };
    let offset: usize = RULES_MD.lines().take(start).map(|l| l.len() + 1).sum();
    let rest = &RULES_MD[offset..];
    let end = rest
        .lines()
        .skip(1)
        .position(|l| l.starts_with("## "))
        .map(|i| rest.lines().take(i + 1).map(|l| l.len() + 1).sum::<usize>());
    match end {
        Some(end) => &rest[..end],
        None => rest,
    }
}

fn is_rule_id(token: &str) -> bool {
    RULES.iter().any(|r| token.starts_with(r.id))
}

/// Text blocks separated by blank lines, without fenced-code awareness (the reference has
/// only short fences, and they are kept whole as continuation blocks).
fn blocks(section: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for line in section.lines() {
        if line.trim().is_empty() {
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
        } else {
            current.push_str(line);
            current.push('\n');
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// A block that belongs to the prose before it: a list, table or code sample.
fn is_continuation(block: &str) -> bool {
    let first = block.trim_start();
    first.starts_with("- ") || first.starts_with('|') || first.starts_with("```")
}

/// Only the sentences naming `id`, for a summary paragraph that covers many rules.
fn sentences_naming(block: &str, id: &str) -> String {
    let text: String = block.lines().collect::<Vec<_>>().join("");
    text.split_inclusive('。').filter(|s| s.contains(id)).map(str::trim).collect::<Vec<_>>().join("")
}

/// The documentation of one rule: its table row as labelled fields, then every paragraph of
/// its section that is about it, with the lists and tables that follow such a paragraph.
pub fn explain(id: &str) -> Option<String> {
    let rule = crate::rules::find(id)?;
    let sec = section(rule);
    let mut out = String::new();
    let _ = writeln!(out, "{}  {}", rule.id, rule.title);
    let _ = writeln!(
        out,
        "領域: {}（{}）   重要度: {}",
        rule.category.as_str(),
        rule.category.label(),
        rule.severity.as_str()
    );
    let lines: Vec<&str> = sec.lines().collect();
    let header = lines.iter().find(|l| l.starts_with("| ID |")).map(|l| cells(l));
    let row =
        lines.iter().map(|l| cells(l)).find(|c| c.first().is_some_and(|first| first.trim_end_matches('†') == rule.id));
    if let (Some(header), Some(row)) = (header, row) {
        let _ = writeln!(out);
        for (h, c) in header.iter().zip(row.iter()).skip(2) {
            let _ = writeln!(out, "{h}: {c}");
        }
    }
    let mut following = false;
    for block in blocks(sec) {
        if block.starts_with('#') || block.starts_with("| ID |") || block.starts_with("> ") {
            following = false;
            continue;
        }
        let mut ids: Vec<&str> =
            block.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).filter(|t| is_rule_id(t)).collect();
        ids.sort_unstable();
        ids.dedup();
        let text = if block.contains(rule.id) && !is_continuation(&block) {
            following = true;
            // A summary paragraph covering many rules: keep only what concerns this one.
            if ids.len() > 4 {
                sentences_naming(&block, rule.id)
            } else {
                block.trim_end().to_string()
            }
        } else if following && is_continuation(&block) {
            block.trim_end().to_string()
        } else {
            following = false;
            continue;
        };
        let _ = writeln!(out);
        let _ = writeln!(out, "{text}");
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "詳しくは {DOCS_URL}");
    Some(out)
}

/// One line per rule, aligned, for `harness rules`.
pub fn list() -> String {
    let mut out = String::new();
    for r in &RULES {
        let _ = writeln!(out, "{}  {:<13} {:<8}  {}", r.id, r.category.as_str(), r.severity.as_str(), r.title);
    }
    out
}

/// The registry as JSON, for `harness rules --format json`.
pub fn list_json() -> String {
    let items: Vec<serde_json::Value> = RULES
        .iter()
        .map(|r| {
            serde_json::json!({
                "id": r.id,
                "category": r.category.as_str(),
                "severity": r.severity.as_str(),
                "title": r.title,
            })
        })
        .collect();
    let mut s = serde_json::to_string_pretty(&items).expect("serializable");
    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_is_documented() {
        for r in &RULES {
            let text = explain(r.id).expect("known id");
            assert!(text.contains("pass の条件"), "{} has no table row in docs/rules.md", r.id);
        }
        assert!(explain("NOPE-001").is_none());
    }
}
