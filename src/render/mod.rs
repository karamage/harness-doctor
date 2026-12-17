//! Output formats: human-readable text, JSON v1, Markdown, SARIF, GitHub annotations and a
//! fix prompt for coding agents. Every format shows the same evidence and nothing more.

mod github;
mod human;
mod markdown;
mod prompt;
mod sarif;

pub use github::github;
pub use human::{human, HumanOptions};
pub use markdown::markdown;
pub use prompt::prompt;
pub use sarif::sarif;

use crate::report::Report;

/// The JSON v1 document followed by one newline. Byte-identical for identical inputs.
pub fn json(report: &Report) -> String {
    let mut out = serde_json::to_string_pretty(report).expect("report serialization cannot fail");
    out.push('\n');
    out
}

/// Escape control and bidirectional-override characters so that untrusted path names cannot
/// rewrite the terminal or disguise text.
pub fn sanitize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let bidi = matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
        if c.is_control() || bidi {
            out.push_str(&format!("\\u{{{:04x}}}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_controls() {
        assert_eq!(sanitize("a\u{1b}[31mb"), "a\\u{001b}[31mb");
        assert_eq!(sanitize("x\u{202e}y"), "x\\u{202e}y");
        assert_eq!(sanitize("日本語/path.md"), "日本語/path.md");
    }
}
