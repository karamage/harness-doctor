//! Accepting known findings: a previous `harness-doctor/v1` JSON report used as a baseline.
//!
//! A `fail` or `unknown` result is *known* when the baseline holds the same rule ID with the
//! same status and every piece of current evidence already appears in it, compared by path
//! and field (line numbers move with unrelated edits). Known results stay in every report;
//! they only stop counting toward the exit code, so a new finding — or evidence in a new file
//! or field for an old one — still fails the gate.

use crate::report::{Evidence, Report, RuleResult, Status, SCHEMA};
use serde_json::Value;
use std::fmt;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Baseline {
    entries: Vec<(String, Status, Vec<Evidence>)>,
}

/// Why a baseline could not be used. Messages never contain paths or file content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaselineError {
    NotJson,
    WrongSchema,
}

impl fmt::Display for BaselineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            BaselineError::NotJson => "--baseline のファイルをJSONとして読めません",
            BaselineError::WrongSchema => "--baseline のファイルは harness-doctor/v1 のJSONレポートではありません",
        })
    }
}

impl std::error::Error for BaselineError {}

fn status_of(s: &str) -> Option<Status> {
    match s {
        "fail" => Some(Status::Fail),
        "unknown" => Some(Status::Unknown),
        _ => None,
    }
}

fn evidence_of(v: &Value) -> Option<Evidence> {
    Some(Evidence {
        path: v.get("path")?.as_str()?.to_string(),
        line: v.get("line").and_then(Value::as_u64).map(|n| n as usize),
        field: v.get("field").and_then(Value::as_str).map(str::to_string),
    })
}

impl Baseline {
    /// Parse a `harness-doctor/v1` JSON report. Only `fail` and `unknown` results are kept.
    pub fn parse(json: &str) -> Result<Baseline, BaselineError> {
        let root: Value = serde_json::from_str(json).map_err(|_| BaselineError::NotJson)?;
        if root.get("schema").and_then(Value::as_str) != Some(SCHEMA) {
            return Err(BaselineError::WrongSchema);
        }
        let results = root.get("results").and_then(Value::as_array).ok_or(BaselineError::WrongSchema)?;
        let entries = results
            .iter()
            .filter_map(|r| {
                let id = r.get("id")?.as_str()?.to_string();
                let status = status_of(r.get("status")?.as_str()?)?;
                let evidence = r.get("evidence")?.as_array()?.iter().filter_map(evidence_of).collect();
                Some((id, status, evidence))
            })
            .collect();
        Ok(Baseline { entries })
    }

    /// Whether a result was already present in the baseline.
    pub fn is_known(&self, r: &RuleResult) -> bool {
        matches!(r.status, Status::Fail | Status::Unknown)
            && self.entries.iter().any(|(id, status, ev)| {
                id == r.id
                    && *status == r.status
                    && r.evidence.iter().all(|e| ev.iter().any(|b| b.path == e.path && b.field == e.field))
            })
    }

    /// How many results of the report are known.
    pub fn known_count(&self, report: &Report) -> usize {
        report.results.iter().filter(|r| self.is_known(r)).count()
    }
}
