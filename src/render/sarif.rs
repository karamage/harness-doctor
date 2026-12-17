//! SARIF 2.1.0 for GitHub code scanning and other static-analysis dashboards.
//!
//! `fail` results become alerts with the rule's severity; `unknown` results become notes so
//! that what could not be checked stays visible. Each result carries a fingerprint built from
//! the rule, status, paths and fields (not line numbers), so alerts survive unrelated edits.

use crate::baseline::Baseline;
use crate::report::{Category, Report, RuleResult, Severity, Status};
use crate::rules::{Rule, RULES};
use serde_json::{json, Value};

const INFO_URI: &str = "https://github.com/karamage/harness-doctor";

fn level(severity: Severity) -> &'static str {
    match severity {
        Severity::Critical => "error",
        Severity::Warning => "warning",
        Severity::Info => "note",
    }
}

fn help_uri() -> String {
    format!("{INFO_URI}/blob/main/docs/rules.en.md")
}

/// FNV-1a, 64 bit: stable across platforms and versions, no dependency.
fn fingerprint(r: &RuleResult) -> String {
    let mut text = format!("{}|{}", r.id, r.status.as_str());
    for ev in &r.evidence {
        text.push('|');
        text.push_str(&ev.path);
        text.push('#');
        text.push_str(ev.field.as_deref().unwrap_or(""));
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn location(path: &str, line: Option<usize>, field: Option<&str>) -> Value {
    // GitHub code scanning requires a region; a whole-file finding points at its first line.
    let mut loc = json!({
        "physicalLocation": {
            "artifactLocation": { "uri": path, "uriBaseId": "%SRCROOT%" },
            "region": { "startLine": line.unwrap_or(1) },
        }
    });
    if let Some(field) = field {
        loc["message"] = json!({ "text": field });
    }
    loc
}

/// Where a finding without evidence belongs: the file the rule asks for.
fn expected_file(r: &RuleResult) -> &'static str {
    match r.category {
        Category::Specification => "spec.md",
        Category::Verification | Category::Observability => ".github/workflows",
        Category::Guardrails => ".github/CODEOWNERS",
        _ => "AGENTS.md",
    }
}

fn locations(r: &RuleResult) -> Vec<Value> {
    let out: Vec<Value> =
        r.evidence.iter().take(10).map(|ev| location(&ev.path, ev.line, ev.field.as_deref())).collect();
    if out.is_empty() {
        return vec![location(expected_file(r), None, None)];
    }
    out
}

pub fn sarif(report: &Report, baseline: Option<&Baseline>) -> String {
    let rules: Vec<&Rule> = RULES.iter().filter(|r| report.scope.contains(&r.category)).collect();
    let descriptors: Vec<Value> = rules
        .iter()
        .map(|r| {
            json!({
                "id": r.id,
                "name": r.id.replace('-', ""),
                "shortDescription": { "text": r.title },
                "helpUri": help_uri(),
                "defaultConfiguration": { "level": level(r.severity) },
                "properties": { "category": r.category.as_str(), "severity": r.severity.as_str(), "tags": ["ai-agents", "harness", r.category.as_str()] },
            })
        })
        .collect();
    let results: Vec<Value> = report
        .results
        .iter()
        .filter(|r| matches!(r.status, Status::Fail | Status::Unknown))
        .map(|r| {
            let (lvl, prefix) = match r.status {
                Status::Fail => (level(r.severity), ""),
                _ => ("note", "[unknown] "),
            };
            let mut text = format!("{prefix}{}", r.message);
            if let Some(fix) = &r.remediation {
                text.push_str(" 改善案: ");
                text.push_str(fix);
            }
            let mut result = json!({
                "ruleId": r.id,
                "ruleIndex": rules.iter().position(|d| d.id == r.id),
                "level": lvl,
                "message": { "text": text },
                "locations": locations(r),
                "partialFingerprints": { "harnessDoctor/v1": fingerprint(r) },
            });
            if let Some(b) = baseline {
                result["baselineState"] = json!(if b.is_known(r) { "unchanged" } else { "new" });
            }
            result
        })
        .collect();
    let doc = json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": { "driver": { "name": "harness-doctor", "version": report.version, "informationUri": INFO_URI, "rules": descriptors } },
            "automationDetails": { "id": "harness-doctor/" },
            "results": results,
        }],
    });
    let mut out = serde_json::to_string_pretty(&doc).expect("sarif serialization cannot fail");
    out.push('\n');
    out
}
