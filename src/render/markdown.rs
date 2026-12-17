//! Markdown for pull-request comments and `$GITHUB_STEP_SUMMARY`.

use super::sanitize;
use crate::baseline::Baseline;
use crate::report::{Evidence, Report, RuleResult, Status, Summary};
use std::fmt::Write as _;

/// Inline code that cannot be broken out of: backticks inside become `'`.
fn code(s: &str) -> String {
    format!("`{}`", sanitize(s).replace('`', "'"))
}

fn location(ev: &Evidence) -> String {
    let mut loc = ev.path.clone();
    if let Some(line) = ev.line {
        let _ = write!(loc, ":{line}");
    }
    match &ev.field {
        Some(field) => format!("{} {}", code(&loc), code(field)),
        None => code(&loc),
    }
}

fn pct(v: Option<u32>, unit: &str) -> String {
    v.map_or("—".to_string(), |v| format!("{v}{unit}"))
}

fn row(label: &str, s: &Summary) -> String {
    format!(
        "| {label} | {} | {} | {} | {} | {} | {} |",
        pct(s.score, "/100"),
        pct(s.coverage, "%"),
        s.pass,
        s.fail,
        s.unknown,
        s.na
    )
}

fn item(out: &mut String, r: &RuleResult, known: bool) {
    let tag = if known { " _(baseline)_" } else { "" };
    let _ = writeln!(out, "- **{} [{}]** {}{tag}", r.id, r.severity.as_str(), sanitize(&r.message));
    for ev in r.evidence.iter().take(10) {
        let _ = writeln!(out, "  - {}", location(ev));
    }
    if r.evidence.len() > 10 {
        let _ = writeln!(out, "  - …ほか{}件", r.evidence.len() - 10);
    }
    if let Some(fix) = &r.remediation {
        let _ = writeln!(out, "  - 改善案: {}", sanitize(fix));
    }
}

pub fn markdown(report: &Report, baseline: Option<&Baseline>) -> String {
    let mut out = String::new();
    let s = &report.summary;
    let icon = if s.critical_failures > 0 {
        "🔴"
    } else if s.fail > 0 {
        "🟡"
    } else {
        "🟢"
    };
    let _ = writeln!(out, "## {icon} Harness Doctor {} — 静的診断", report.version);
    let _ = writeln!(out);
    let _ = writeln!(out, "重大な指摘 **{}件** · 指摘 {}件 · 確認不能 {}件", s.critical_failures, s.fail, s.unknown);
    if let Some(b) = baseline {
        let _ = writeln!(out, "（うち baseline にある既知の結果 {}件は終了コードに数えません）", b.known_count(report));
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "| 領域 | 充足率 | 判定率 | pass | fail | unknown | na |");
    let _ = writeln!(out, "|---|---:|---:|---:|---:|---:|---:|");
    if report.categories.0.len() > 1 {
        let _ = writeln!(out, "{}", row("**全体**", s));
    }
    for (cat, summary) in &report.categories.0 {
        let _ = writeln!(out, "{}", row(cat.as_str(), summary));
    }
    for (status, title) in [(Status::Fail, "指摘 (fail)"), (Status::Unknown, "確認不能 (unknown)")] {
        let items: Vec<&RuleResult> = report.results.iter().filter(|r| r.status == status).collect();
        if items.is_empty() {
            continue;
        }
        let _ = writeln!(out);
        let _ = writeln!(out, "### {title} {}件", items.len());
        let _ = writeln!(out);
        for r in items {
            item(&mut out, r, baseline.is_some_and(|b| b.is_known(r)));
        }
    }
    let passed: Vec<&RuleResult> = report.results.iter().filter(|r| r.status == Status::Pass).collect();
    if !passed.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "<details><summary>充足 (pass) {}件</summary>", passed.len());
        let _ = writeln!(out);
        for r in passed {
            let _ = writeln!(out, "- {} {}", r.id, sanitize(r.title));
        }
        let _ = writeln!(out);
        let _ = writeln!(out, "</details>");
    }
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "<sub>充足率は静的チェックの充足率で、テストの成否や自律運転の許可を意味しません。 [harness-doctor](https://github.com/karamage/harness-doctor)</sub>"
    );
    out
}
