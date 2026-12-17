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

/// Byte ranges of inline code spans (`` `code` ``, ``` ``code`` ```) in one line, delimiters
/// included. An unmatched run of backticks is literal text, as in CommonMark.
fn code_span_ranges(line: &str) -> Vec<(usize, usize, usize)> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'`' {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && bytes[i] == b'`' {
            i += 1;
        }
        let run = i - start;
        // Find a closing run of exactly the same length.
        let mut j = i;
        let mut closed = None;
        while j < bytes.len() {
            if bytes[j] == b'`' {
                let s = j;
                while j < bytes.len() && bytes[j] == b'`' {
                    j += 1;
                }
                if j - s == run {
                    closed = Some((s, j));
                    break;
                }
            } else {
                j += 1;
            }
        }
        if let Some((_, close_end)) = closed {
            out.push((start, close_end, run));
            i = close_end;
        }
    }
    out
}

/// The contents of the inline code spans of one line, trimmed.
pub fn code_spans(line: &str) -> Vec<&str> {
    code_span_ranges(line).into_iter().map(|(s, e, run)| line[s + run..e - run].trim()).collect()
}

/// The line with every inline code span replaced by spaces, so that offsets are kept and the
/// code is not mistaken for prose.
pub fn mask_code_spans(line: &str) -> String {
    let mut out = line.to_string();
    for (s, e, _) in code_span_ranges(line).into_iter().rev() {
        out.replace_range(s..e, &" ".repeat(e - s));
    }
    out
}

/// Whether `token` occurs in the line only inside inline code spans (and at least once).
pub fn only_in_code_spans(line: &str, token: &str) -> bool {
    line.split_whitespace().any(|t| t.contains(token)) && !mask_code_spans(line).contains(token)
}

/// The destinations of inline links and images (`[text](dest)`, `![alt](dest)`) and of link
/// reference definitions (`[id]: dest`) in a prose line whose code spans are already masked.
/// Titles and angle brackets are removed; destinations are otherwise returned as written.
pub fn link_destinations(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let trimmed = line.trim_start();
    // Reference definition: `[id]: dest "title"`
    if trimmed.starts_with('[') && !trimmed.starts_with("[^") {
        if let Some(close) = trimmed.find("]:") {
            let label = &trimmed[1..close];
            if !label.is_empty() && !label.contains(']') {
                let rest = trimmed[close + 2..].trim();
                if let Some(dest) = destination(rest) {
                    out.push(dest);
                }
                return out;
            }
        }
    }
    let bytes = line.as_bytes();
    let mut i = 0;
    while let Some(pos) = line[i..].find("](") {
        let open = i + pos + 2;
        // Balanced parentheses inside the destination.
        let mut depth = 1usize;
        let mut j = open;
        while j < bytes.len() {
            match bytes[j] {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            j += 1;
        }
        if j >= bytes.len() {
            break;
        }
        if let Some(dest) = destination(&line[open..j]) {
            out.push(dest);
        }
        i = j + 1;
    }
    out
}

fn destination(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if let Some(rest) = raw.strip_prefix('<') {
        return rest.split_once('>').map(|(d, _)| d.to_string()).filter(|d| !d.is_empty());
    }
    let dest = raw.split_whitespace().next()?;
    Some(dest.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_code_spans() {
        assert_eq!(code_spans("run `npm test` then ``a ` b``"), vec!["npm test", "a ` b"]);
        assert_eq!(code_spans("unmatched ` tick"), Vec::<&str>::new());
        assert_eq!(mask_code_spans("a `@x.md` b"), format!("a{}b", " ".repeat(9)));
        assert!(only_in_code_spans("see `@AGENTS.md`", "@AGENTS.md"));
        assert!(!only_in_code_spans("@AGENTS.md and `@AGENTS.md`", "@AGENTS.md"));
        assert!(!only_in_code_spans("nothing here", "@AGENTS.md"));
    }

    #[test]
    fn links() {
        assert_eq!(link_destinations("see [a](docs/a.md) and ![i](img/x.png \"t\")"), vec!["docs/a.md", "img/x.png"]);
        assert_eq!(link_destinations("[w](https://x.y/(a)) [b](<my file.md>)"), vec!["https://x.y/(a)", "my file.md"]);
        assert_eq!(link_destinations("[ref]: ./guide.md \"Guide\""), vec!["./guide.md"]);
        assert_eq!(link_destinations("[^1]: footnote"), Vec::<String>::new());
        assert_eq!(link_destinations("no links (here)"), Vec::<String>::new());
    }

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
