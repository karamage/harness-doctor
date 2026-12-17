//! Diagnosis result types, aggregation and the canonical ordering (docs/rules.md, README「スコアの計算」「JSON の形」).

use serde::ser::{SerializeMap, Serializer};
use serde::Serialize;
use std::cmp::Ordering;
use std::fmt;

/// The seven diagnostic areas, in the canonical order (see docs/rules.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Context,
    Environment,
    Specification,
    Verification,
    Guardrails,
    Loop,
    Observability,
}

impl Category {
    /// All categories in canonical order.
    pub const ALL: [Category; 7] = [
        Category::Context,
        Category::Environment,
        Category::Specification,
        Category::Verification,
        Category::Guardrails,
        Category::Loop,
        Category::Observability,
    ];

    /// The machine name used on the CLI and in JSON.
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Context => "context",
            Category::Environment => "environment",
            Category::Specification => "specification",
            Category::Verification => "verification",
            Category::Guardrails => "guardrails",
            Category::Loop => "loop",
            Category::Observability => "observability",
        }
    }

    /// A short Japanese description for terminal output.
    pub fn label(self) -> &'static str {
        match self {
            Category::Context => "指示とSkills",
            Category::Environment => "開発環境",
            Category::Specification => "検証可能な仕様",
            Category::Verification => "テストとCI",
            Category::Guardrails => "設定と変更管理",
            Category::Loop => "反復の上限と引き継ぎ",
            Category::Observability => "後から確認できる記録",
        }
    }

    /// Parse a CLI value.
    pub fn parse(s: &str) -> Option<Category> {
        Category::ALL.into_iter().find(|c| c.as_str() == s)
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Fixed severity of a rule. Ordered from most to least severe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Critical,
    Warning,
    Info,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Critical => "critical",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

/// Outcome of one rule. Ordered as results are listed: fail → unknown → pass → na.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Fail,
    Unknown,
    Pass,
    Na,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Fail => "fail",
            Status::Unknown => "unknown",
            Status::Pass => "pass",
            Status::Na => "na",
        }
    }
}

/// A location supporting a result: root-relative path, 1-based line, field position.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Evidence {
    pub path: String,
    pub line: Option<usize>,
    pub field: Option<String>,
}

impl Evidence {
    pub fn path(path: impl Into<String>) -> Self {
        Evidence { path: path.into(), line: None, field: None }
    }

    pub fn at(path: impl Into<String>, line: Option<usize>, field: Option<String>) -> Self {
        Evidence { path: path.into(), line, field }
    }

    pub fn line(path: impl Into<String>, line: usize) -> Self {
        Evidence { path: path.into(), line: Some(line), field: None }
    }

    pub fn field(path: impl Into<String>, field: impl Into<String>) -> Self {
        Evidence { path: path.into(), line: None, field: Some(field.into()) }
    }

    pub fn with_line(mut self, line: Option<usize>) -> Self {
        self.line = line;
        self
    }
}

fn cmp_nulls_last<T: Ord>(a: &Option<T>, b: &Option<T>) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) => x.cmp(y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

impl Ord for Evidence {
    fn cmp(&self, other: &Self) -> Ordering {
        self.path
            .cmp(&other.path)
            .then_with(|| cmp_nulls_last(&self.line, &other.line))
            .then_with(|| cmp_nulls_last(&self.field, &other.field))
    }
}

impl PartialOrd for Evidence {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Sort evidence by path, line, field (nulls last) and drop duplicates.
pub fn normalize_evidence(evidence: &mut Vec<Evidence>) {
    evidence.sort();
    evidence.dedup();
}

/// The result of a single rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuleResult {
    pub id: &'static str,
    pub category: Category,
    pub severity: Severity,
    pub status: Status,
    pub title: &'static str,
    pub message: String,
    pub evidence: Vec<Evidence>,
    pub remediation: Option<String>,
}

impl RuleResult {
    fn sort_key(&self) -> (Status, Severity, &'static str) {
        (self.status, self.severity, self.id)
    }
}

/// Counts and derived indicators for a set of results (see README「スコアの計算」).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub pass: usize,
    pub fail: usize,
    pub unknown: usize,
    pub na: usize,
    pub critical_failures: usize,
    pub score: Option<u32>,
    pub coverage: Option<u32>,
}

impl Summary {
    pub fn from_results<'a>(results: impl IntoIterator<Item = &'a RuleResult>) -> Summary {
        let mut s = Summary::default();
        for r in results {
            match r.status {
                Status::Pass => s.pass += 1,
                Status::Fail => {
                    s.fail += 1;
                    if r.severity == Severity::Critical {
                        s.critical_failures += 1;
                    }
                }
                Status::Unknown => s.unknown += 1,
                Status::Na => s.na += 1,
            }
        }
        let applicable = s.pass + s.fail + s.unknown;
        // Floor division on non-negative integers; `None` when nothing is applicable.
        s.score = (100 * s.pass).checked_div(applicable).map(|v| v as u32);
        s.coverage = (100 * (s.pass + s.fail)).checked_div(applicable).map(|v| v as u32);
        s
    }

    /// Number of rules that count toward the score (`pass + fail + unknown`).
    pub fn applicable(&self) -> usize {
        self.pass + self.fail + self.unknown
    }
}

/// Categories serialized as a JSON object in canonical order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategorySummaries(pub Vec<(Category, Summary)>);

impl Serialize for CategorySummaries {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (cat, summary) in &self.0 {
            map.serialize_entry(cat.as_str(), summary)?;
        }
        map.end()
    }
}

/// The complete diagnosis — the JSON v1 document (see README「JSON の形」).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub schema: &'static str,
    pub version: &'static str,
    pub mode: &'static str,
    pub scope: Vec<Category>,
    pub autonomy_level: Option<u8>,
    pub summary: Summary,
    pub categories: CategorySummaries,
    pub results: Vec<RuleResult>,
}

/// JSON schema identifier.
pub const SCHEMA: &str = "harness-doctor/v1";

impl Report {
    /// Build a report from the results of the selected scope.
    pub fn new(scope: Vec<Category>, mut results: Vec<RuleResult>) -> Report {
        for r in &mut results {
            normalize_evidence(&mut r.evidence);
        }
        results.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        let summary = Summary::from_results(&results);
        let categories = scope
            .iter()
            .map(|cat| (*cat, Summary::from_results(results.iter().filter(|r| r.category == *cat))))
            .collect();
        Report {
            schema: SCHEMA,
            version: crate::VERSION,
            mode: "static",
            scope,
            autonomy_level: None,
            summary,
            categories: CategorySummaries(categories),
            results,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(status: Status, n: usize) -> Vec<RuleResult> {
        (0..n)
            .map(|_| RuleResult {
                id: "X-001",
                category: Category::Loop,
                severity: Severity::Warning,
                status,
                title: "",
                message: String::new(),
                evidence: vec![],
                remediation: None,
            })
            .collect()
    }

    #[test]
    fn score_example_from_spec() {
        let mut all = result(Status::Pass, 6);
        all.extend(result(Status::Fail, 2));
        all.extend(result(Status::Unknown, 2));
        all.extend(result(Status::Na, 3));
        let s = Summary::from_results(&all);
        assert_eq!((s.score, s.coverage), (Some(60), Some(80)));
    }

    #[test]
    fn all_unknown_is_zero_and_all_na_is_null() {
        let s = Summary::from_results(&result(Status::Unknown, 3));
        assert_eq!((s.score, s.coverage), (Some(0), Some(0)));
        let s = Summary::from_results(&result(Status::Na, 3));
        assert_eq!((s.score, s.coverage), (None, None));
    }

    #[test]
    fn score_is_floored() {
        let mut all = result(Status::Pass, 2);
        all.extend(result(Status::Fail, 1));
        assert_eq!(Summary::from_results(&all).score, Some(66));
    }

    #[test]
    fn evidence_orders_nulls_last_and_dedups() {
        let mut ev = vec![
            Evidence::path("b"),
            Evidence::at("a", None, Some("x".into())),
            Evidence::line("a", 3),
            Evidence::line("a", 3),
            Evidence::at("a", Some(3), Some("f".into())),
        ];
        normalize_evidence(&mut ev);
        assert_eq!(
            ev,
            vec![
                Evidence::at("a", Some(3), Some("f".into())),
                Evidence::line("a", 3),
                Evidence::at("a", None, Some("x".into())),
                Evidence::path("b"),
            ]
        );
    }
}
