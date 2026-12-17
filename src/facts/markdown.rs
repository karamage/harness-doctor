//! Markdown helpers: lines with numbers, YAML front matter and code fences.

/// A line of text and its 1-based line number. A trailing `\r` is removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line<'a> {
    pub number: usize,
    pub text: &'a str,
}

/// All lines of a text, accepting LF and CRLF.
pub fn lines(text: &str) -> Vec<Line<'_>> {
    text.split('\n')
        .enumerate()
        .map(|(i, raw)| Line { number: i + 1, text: raw.strip_suffix('\r').unwrap_or(raw) })
        .collect()
}

/// The split of a Markdown document into front matter and body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrontMatter {
    /// The first line is not `---`.
    Absent,
    /// `yaml` holds the lines between the delimiters, starting at file line `first_line`.
    Closed { yaml: String, first_line: usize },
    /// The first line is `---` but no closing `---` line follows.
    Unclosed,
}

/// A Markdown document split into front matter and body.
#[derive(Debug, Clone)]
pub struct Document<'a> {
    pub front_matter: FrontMatter,
    /// Body lines (after the front matter), with their file line numbers.
    pub body: Vec<Line<'a>>,
}

fn is_delimiter(line: &str) -> bool {
    line.trim_end() == "---"
}

impl<'a> Document<'a> {
    pub fn parse(text: &'a str) -> Document<'a> {
        let all = lines(text);
        if all.first().map_or(true, |l| !is_delimiter(l.text)) {
            return Document { front_matter: FrontMatter::Absent, body: all };
        }
        match all.iter().skip(1).position(|l| is_delimiter(l.text)) {
            None => Document { front_matter: FrontMatter::Unclosed, body: Vec::new() },
            Some(offset) => {
                let close = offset + 1;
                let yaml = all[1..close].iter().map(|l| l.text).collect::<Vec<_>>().join("\n");
                Document { front_matter: FrontMatter::Closed { yaml, first_line: 2 }, body: all[close + 1..].to_vec() }
            }
        }
    }

    /// Whether the body has any non-whitespace character.
    pub fn body_is_non_empty(&self) -> bool {
        self.body.iter().any(|l| !l.text.trim().is_empty())
    }

    /// Body lines outside fenced code blocks (fence delimiter lines excluded too).
    pub fn prose(&self) -> Vec<Line<'a>> {
        outside_fences(&self.body)
    }
}

/// An opening or closing code fence: up to three spaces, then three or more ` or ~.
fn fence_of(line: &str) -> Option<(char, usize)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let ch = rest.chars().next()?;
    if ch != '`' && ch != '~' {
        return None;
    }
    let len = rest.chars().take_while(|c| *c == ch).count();
    if len < 3 {
        return None;
    }
    if ch == '`' && rest[len..].contains('`') {
        return None;
    }
    Some((ch, len))
}

/// Lines that are not inside (or delimiting) a fenced code block.
pub fn outside_fences<'a>(input: &[Line<'a>]) -> Vec<Line<'a>> {
    let mut out = Vec::new();
    let mut open: Option<(char, usize)> = None;
    for line in input {
        match open {
            None => {
                if let Some(fence) = fence_of(line.text) {
                    open = Some(fence);
                } else {
                    out.push(*line);
                }
            }
            Some((ch, len)) => {
                if let Some((c, l)) = fence_of(line.text) {
                    let only_fence = line.text.trim().chars().all(|x| x == c);
                    if c == ch && l >= len && only_fence {
                        open = None;
                    }
                }
            }
        }
    }
    out
}

/// Whether a line is an ATX heading (`#` to `######` followed by a space or end of line).
pub fn is_heading(line: &str) -> bool {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return false;
    }
    let rest = &line[indent..];
    let hashes = rest.chars().take_while(|c| *c == '#').count();
    (1..=6).contains(&hashes) && rest[hashes..].chars().next().map_or(true, |c| c == ' ' || c == '\t')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_matter_split() {
        let d = Document::parse("---\na: 1\n---\n# Title\n");
        assert_eq!(d.front_matter, FrontMatter::Closed { yaml: "a: 1".into(), first_line: 2 });
        assert_eq!(d.body[0], Line { number: 4, text: "# Title" });
        assert!(d.body_is_non_empty());

        let d = Document::parse("---\na: 1\n# no close\n");
        assert_eq!(d.front_matter, FrontMatter::Unclosed);

        let d = Document::parse("---\r\na: 1\r\n---\r\n\r\n");
        assert!(matches!(d.front_matter, FrontMatter::Closed { .. }));
        assert!(!d.body_is_non_empty());

        let d = Document::parse("text\n---\n");
        assert_eq!(d.front_matter, FrontMatter::Absent);
    }

    #[test]
    fn fences_are_skipped() {
        let text = "a\n```md\n@x.md\n```\nb\n~~~~\n```\nc\n~~~~\nd\n";
        let prose: Vec<&str> = Document::parse(text).prose().iter().map(|l| l.text).collect();
        assert_eq!(prose, vec!["a", "b", "d", ""]);
    }

    #[test]
    fn unclosed_fence_hides_the_rest() {
        let prose = Document::parse("a\n```\nb\n").prose();
        assert_eq!(prose.len(), 1);
    }

    #[test]
    fn headings() {
        assert!(is_heading("# a"));
        assert!(is_heading("###"));
        assert!(!is_heading("#hashtag"));
        assert!(!is_heading("####### seven"));
        assert!(!is_heading("    # code"));
    }
}
