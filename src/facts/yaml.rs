//! A small YAML 1.2 (core schema) tree with line numbers, built from `yaml-rust2` events.
//!
//! Only `true`/`false` are booleans, so an unquoted `on:` stays the string key `"on"`.
//! Tags are never executed: the standard `!!str`, `!!int`, ... tags are honoured and any other
//! tag makes the value [`Value::Other`]. Aliases are expanded under a node budget so a
//! "billion laughs" document is reported as invalid instead of exhausting memory.

use std::collections::HashMap;
use yaml_rust2::parser::{Event, MarkedEventReceiver, Parser, Tag};
use yaml_rust2::scanner::{Marker, TScalarStyle};

/// One YAML node and the 1-based line where it starts.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub value: Value,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float,
    Str(String),
    Seq(Vec<Node>),
    Map(Vec<Entry>),
    /// A custom tag, an out-of-range integer or a non-scalar key.
    Other,
}

/// A mapping entry. Keys are kept as their scalar text.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub key: String,
    pub key_line: usize,
    pub value: Node,
}

impl Node {
    pub fn as_map(&self) -> Option<&[Entry]> {
        match &self.value {
            Value::Map(entries) => Some(entries),
            _ => None,
        }
    }

    pub fn as_seq(&self) -> Option<&[Node]> {
        match &self.value {
            Value::Seq(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match &self.value {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    /// The first entry with this key, when the node is a mapping.
    pub fn entry(&self, key: &str) -> Option<&Entry> {
        self.as_map()?.iter().find(|e| e.key == key)
    }

    pub fn get(&self, key: &str) -> Option<&Node> {
        self.entry(key).map(|e| &e.value)
    }

    /// A string whose trimmed length is positive.
    pub fn is_non_empty_str(&self) -> bool {
        self.as_str().is_some_and(|s| !s.trim().is_empty())
    }

    pub fn is_null(&self) -> bool {
        matches!(self.value, Value::Null)
    }
}

/// Why YAML text could not be turned into a single document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YamlError {
    Syntax,
    MultipleDocuments,
    TooComplex,
}

const NODE_BUDGET: usize = 200_000;

/// Parse a single YAML document. `first_line` is the file line of the first text line, so that
/// front matter reports file line numbers. Returns `Ok(None)` for an empty stream.
pub fn parse(text: &str, first_line: usize) -> Result<Option<Node>, YamlError> {
    let mut builder = Builder { offset: first_line.saturating_sub(1), ..Builder::default() };
    let mut parser = Parser::new_from_str(text);
    if parser.load(&mut builder, true).is_err() {
        return Err(YamlError::Syntax);
    }
    if let Some(err) = builder.error {
        return Err(err);
    }
    match builder.docs.len() {
        0 => Ok(None),
        1 => Ok(builder.docs.pop()),
        _ => Err(YamlError::MultipleDocuments),
    }
}

#[derive(Default)]
struct Builder {
    offset: usize,
    stack: Vec<Frame>,
    anchors: HashMap<usize, Node>,
    docs: Vec<Node>,
    nodes: usize,
    error: Option<YamlError>,
}

enum Frame {
    Seq { items: Vec<Node>, line: usize, anchor: usize },
    Map { entries: Vec<Entry>, key: Option<(String, usize)>, line: usize, anchor: usize },
}

fn count_nodes(node: &Node) -> usize {
    match &node.value {
        Value::Seq(items) => 1 + items.iter().map(count_nodes).sum::<usize>(),
        Value::Map(entries) => 1 + entries.iter().map(|e| 1 + count_nodes(&e.value)).sum::<usize>(),
        _ => 1,
    }
}

impl Builder {
    fn line(&self, mark: Marker) -> usize {
        mark.line() + self.offset
    }

    fn finish(&mut self, node: Node, key_text: Option<String>, anchor: usize) {
        if self.error.is_some() {
            return;
        }
        if anchor > 0 {
            self.anchors.insert(anchor, node.clone());
        }
        match self.stack.last_mut() {
            None => self.docs.push(node),
            Some(Frame::Seq { items, .. }) => items.push(node),
            Some(Frame::Map { entries, key, .. }) => match key.take() {
                None => {
                    // Complex (non-scalar) keys never match a field name.
                    let text = key_text.unwrap_or_else(|| "\u{0}complex".to_string());
                    *key = Some((text, node.line));
                }
                Some((key, key_line)) => entries.push(Entry { key, key_line, value: node }),
            },
        }
    }

    fn charge(&mut self, n: usize) -> bool {
        self.nodes += n;
        if self.nodes > NODE_BUDGET {
            self.error = Some(YamlError::TooComplex);
            false
        } else {
            true
        }
    }
}

fn resolve_plain(s: &str) -> Value {
    match s {
        "" | "~" | "null" | "Null" | "NULL" => return Value::Null,
        "true" | "True" | "TRUE" => return Value::Bool(true),
        "false" | "False" | "FALSE" => return Value::Bool(false),
        ".inf" | ".Inf" | ".INF" | "+.inf" | "+.Inf" | "+.INF" | "-.inf" | "-.Inf" | "-.INF" | ".nan" | ".NaN"
        | ".NAN" => return Value::Float,
        _ => {}
    }
    if let Some(v) = parse_int(s) {
        return v;
    }
    if is_float(s) {
        return Value::Float;
    }
    Value::Str(s.to_string())
}

fn parse_int(s: &str) -> Option<Value> {
    let parsed = if let Some(hex) = s.strip_prefix("0x") {
        if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        i64::from_str_radix(hex, 16)
    } else if let Some(oct) = s.strip_prefix("0o") {
        if oct.is_empty() || !oct.bytes().all(|b| (b'0'..=b'7').contains(&b)) {
            return None;
        }
        i64::from_str_radix(oct, 8)
    } else {
        let digits = s.strip_prefix(['-', '+']).unwrap_or(s);
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse::<i64>()
    };
    Some(parsed.map(Value::Int).unwrap_or(Value::Other))
}

fn is_float(s: &str) -> bool {
    let body = s.strip_prefix(['-', '+']).unwrap_or(s);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    let mantissa_ok = match mantissa.split_once('.') {
        Some((int, frac)) => {
            (!int.is_empty() || !frac.is_empty())
                && int.bytes().all(|b| b.is_ascii_digit())
                && frac.bytes().all(|b| b.is_ascii_digit())
        }
        None => !mantissa.is_empty() && mantissa.bytes().all(|b| b.is_ascii_digit()),
    };
    let exponent_ok = match exponent {
        None => true,
        Some(e) => {
            let digits = e.strip_prefix(['-', '+']).unwrap_or(e);
            !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
        }
    };
    mantissa_ok && exponent_ok
}

fn resolve_tagged(tag: &Tag, s: &str) -> Value {
    let standard = tag.handle == "tag:yaml.org,2002:" || tag.handle == "!!";
    if !standard {
        return Value::Other;
    }
    match tag.suffix.as_str() {
        "str" => Value::Str(s.to_string()),
        "int" => match parse_int(s) {
            Some(v) => v,
            None => Value::Other,
        },
        "bool" | "null" | "float" => match resolve_plain(s) {
            v @ (Value::Bool(_) | Value::Null | Value::Float) => v,
            _ => Value::Other,
        },
        _ => Value::Other,
    }
}

impl MarkedEventReceiver for Builder {
    fn on_event(&mut self, ev: Event, mark: Marker) {
        if self.error.is_some() {
            return;
        }
        let line = self.line(mark);
        match ev {
            Event::Scalar(text, style, anchor, tag) => {
                if !self.charge(1) {
                    return;
                }
                let value = match (&tag, style) {
                    (Some(tag), _) => resolve_tagged(tag, &text),
                    (None, TScalarStyle::Plain) => resolve_plain(&text),
                    (None, _) => Value::Str(text.clone()),
                };
                self.finish(Node { value, line }, Some(text), anchor);
            }
            Event::SequenceStart(anchor, _) => {
                self.stack.push(Frame::Seq { items: Vec::new(), line, anchor });
            }
            Event::MappingStart(anchor, _) => {
                self.stack.push(Frame::Map { entries: Vec::new(), key: None, line, anchor });
            }
            Event::SequenceEnd => {
                if let Some(Frame::Seq { items, line, anchor }) = self.stack.pop() {
                    if self.charge(1) {
                        self.finish(Node { value: Value::Seq(items), line }, None, anchor);
                    }
                }
            }
            Event::MappingEnd => {
                if let Some(Frame::Map { entries, line, anchor, .. }) = self.stack.pop() {
                    if self.charge(1) {
                        self.finish(Node { value: Value::Map(entries), line }, None, anchor);
                    }
                }
            }
            Event::Alias(id) => match self.anchors.get(&id).cloned() {
                None => self.error = Some(YamlError::Syntax),
                Some(mut node) => {
                    if self.charge(count_nodes(&node)) {
                        node.line = line;
                        let key_text = match &node.value {
                            Value::Str(s) => Some(s.clone()),
                            _ => None,
                        };
                        self.finish(node, key_text, 0);
                    }
                }
            },
            Event::Nothing | Event::StreamStart | Event::StreamEnd | Event::DocumentStart | Event::DocumentEnd => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(text: &str) -> Node {
        parse(text, 1).unwrap().unwrap()
    }

    #[test]
    fn unquoted_on_is_a_string_key() {
        let n = doc("on: [pull_request]\njobs: {}\n");
        assert!(n.get("on").is_some());
        let n = doc("on: yes\n");
        assert_eq!(n.get("on").unwrap().as_str(), Some("yes"));
    }

    #[test]
    fn scalars_follow_the_core_schema() {
        let n =
            doc("a: 3\nb: \"3\"\nc: true\nd: ~\ne: 1.5\nf: 0x10\ng: !!str 4\nh: !custom 5\ni: 99999999999999999999\n");
        assert_eq!(n.get("a").unwrap().value, Value::Int(3));
        assert_eq!(n.get("b").unwrap().value, Value::Str("3".into()));
        assert_eq!(n.get("c").unwrap().value, Value::Bool(true));
        assert_eq!(n.get("d").unwrap().value, Value::Null);
        assert_eq!(n.get("e").unwrap().value, Value::Float);
        assert_eq!(n.get("f").unwrap().value, Value::Int(16));
        assert_eq!(n.get("g").unwrap().value, Value::Str("4".into()));
        assert_eq!(n.get("h").unwrap().value, Value::Other);
        assert_eq!(n.get("i").unwrap().value, Value::Other);
    }

    #[test]
    fn lines_are_one_based_and_offset() {
        let n = parse("loop_frames:\n  - max_iterations: 3\n    exit_condition: x\n", 2).unwrap().unwrap();
        let frame = &n.get("loop_frames").unwrap().as_seq().unwrap()[0];
        assert_eq!(frame.entry("max_iterations").unwrap().key_line, 3);
        assert_eq!(frame.entry("exit_condition").unwrap().key_line, 4);
    }

    #[test]
    fn errors_are_reported() {
        assert_eq!(parse("a: [1, 2\n", 1), Err(YamlError::Syntax));
        assert_eq!(parse("a: 1\n---\nb: 2\n", 1), Err(YamlError::MultipleDocuments));
        assert_eq!(parse("", 1), Ok(None));
        assert_eq!(parse("a: *nope\n", 1), Err(YamlError::Syntax));
    }

    #[test]
    fn aliases_expand_with_a_budget() {
        let n = doc("base: &b {x: 1}\nother: *b\n");
        assert_eq!(n.get("other").unwrap().get("x").unwrap().value, Value::Int(1));
        let mut bomb = String::from("a: &a [x,x,x,x,x,x,x,x,x,x]\n");
        for (prev, name) in ["a", "b", "c", "d", "e", "f", "g"].iter().zip(["b", "c", "d", "e", "f", "g", "h"]) {
            bomb.push_str(&format!(
                "{name}: &{name} [*{prev},*{prev},*{prev},*{prev},*{prev},*{prev},*{prev},*{prev},*{prev},*{prev}]\n"
            ));
        }
        assert_eq!(parse(&bomb, 1), Err(YamlError::TooComplex));
    }
}
