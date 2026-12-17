//! Terminal output. Readable without color; color is only an accent.

use super::sanitize;
use crate::report::{Category, Evidence, Report, RuleResult, Severity, Status, Summary};
use std::fmt::Write as _;

/// How to render the human report.
#[derive(Debug, Clone, Copy, Default)]
pub struct HumanOptions {
    /// Show every rule (including pass and na) and every piece of evidence.
    pub verbose: bool,
    /// Use ANSI colors.
    pub color: bool,
}

const EVIDENCE_PREVIEW: usize = 3;

struct Style {
    on: bool,
}

impl Style {
    fn paint(&self, code: &str, text: &str) -> String {
        if self.on {
            format!("\u{1b}[{code}m{text}\u{1b}[0m")
        } else {
            text.to_string()
        }
    }
    fn bold(&self, t: &str) -> String {
        self.paint("1", t)
    }
    fn dim(&self, t: &str) -> String {
        self.paint("2", t)
    }
    fn severity(&self, s: Severity, status: Status) -> String {
        let tag = format!("[{}]", s.as_str());
        if matches!(status, Status::Pass | Status::Na) {
            return self.dim(&tag);
        }
        match s {
            Severity::Critical => self.paint("1;31", &tag),
            Severity::Warning => self.paint("33", &tag),
            Severity::Info => self.paint("36", &tag),
        }
    }
}

/// Display width with East Asian wide characters counted as two columns.
fn width(s: &str) -> usize {
    s.chars()
        .map(|c| {
            let c = c as u32;
            let wide = (0x1100..=0x115f).contains(&c)
                || (0x2e80..=0xa4cf).contains(&c)
                || (0xac00..=0xd7a3).contains(&c)
                || (0xf900..=0xfaff).contains(&c)
                || (0xfe30..=0xfe4f).contains(&c)
                || (0xff00..=0xff60).contains(&c)
                || (0xffe0..=0xffe6).contains(&c);
            if wide {
                2
            } else {
                1
            }
        })
        .sum()
}

fn pad(s: &str, to: usize) -> String {
    format!("{s}{}", " ".repeat(to.saturating_sub(width(s))))
}

fn summary_line(label: &str, label_width: usize, s: &Summary) -> String {
    let score = s.score.map_or("対象なし".to_string(), |v| format!("{v}/100"));
    let coverage = s.coverage.map_or("対象なし".to_string(), |v| format!("{v}%"));
    format!(
        "{}充足率 {score}   判定率 {coverage}   pass {} / fail {} / unknown {} / na {}",
        pad(label, label_width),
        s.pass,
        s.fail,
        s.unknown,
        s.na
    )
}

fn evidence_line(ev: &Evidence) -> String {
    let mut loc = sanitize(&ev.path);
    if let Some(line) = ev.line {
        let _ = write!(loc, ":{line}");
    }
    match &ev.field {
        Some(field) => format!("  {loc}  {}", sanitize(field)),
        None => format!("  {loc}"),
    }
}

fn write_result(out: &mut String, r: &RuleResult, st: &Style, verbose: bool) {
    let message = r.message.strip_suffix('。').unwrap_or(&r.message);
    let _ = writeln!(out, "{} {}  {}", st.severity(r.severity, r.status), st.bold(r.id), message);
    let shown = if verbose { r.evidence.len() } else { r.evidence.len().min(EVIDENCE_PREVIEW) };
    for ev in &r.evidence[..shown] {
        let _ = writeln!(out, "{}", evidence_line(ev));
    }
    if r.evidence.len() > shown {
        let _ = writeln!(out, "  {}", st.dim(&format!("…ほか{}件（--verbose で全件表示）", r.evidence.len() - shown)));
    }
    if let Some(fix) = &r.remediation {
        let _ = writeln!(out, "  改善案  {fix}");
    }
}

fn section_title(status: Status) -> &'static str {
    match status {
        Status::Fail => "指摘 (fail)",
        Status::Unknown => "確認不能 (unknown)",
        Status::Pass => "充足 (pass)",
        Status::Na => "対象外 (na)",
    }
}

fn scope_label(scope: &[Category]) -> String {
    if scope.len() == Category::ALL.len() {
        format!("全7領域・{}ルール", crate::rules::RULES.len())
    } else {
        scope.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", ")
    }
}

/// Render the report for a terminal.
pub fn human(report: &Report, opts: HumanOptions) -> String {
    let st = Style { on: opts.color };
    let mut out = String::new();

    // ① what this is and its scope
    let _ = writeln!(
        out,
        "{}   静的診断 / {}",
        st.bold(&format!("Harness Doctor {}", report.version)),
        scope_label(&report.scope)
    );

    // ② critical failures and unknowns first, independent of the score
    let criticals: Vec<&str> = report
        .results
        .iter()
        .filter(|r| r.status == Status::Fail && r.severity == Severity::Critical)
        .map(|r| r.id)
        .collect();
    let critical_text = if criticals.is_empty() {
        "重大な指摘 0件".to_string()
    } else {
        st.paint("1;31", &format!("重大な指摘 {}件（{}）", criticals.len(), criticals.join(", ")))
    };
    let _ = writeln!(out, "{critical_text}   確認不能 {}件", report.summary.unknown);

    // ③ scores
    let mut rows: Vec<(String, &Summary)> = Vec::new();
    if report.categories.0.len() > 1 {
        rows.push(("全体".to_string(), &report.summary));
    }
    for (cat, summary) in &report.categories.0 {
        rows.push((cat.as_str().to_string(), summary));
    }
    let label_width = rows.iter().map(|(l, _)| width(l)).max().unwrap_or(0) + 3;
    for (label, summary) in &rows {
        let _ = writeln!(out, "{}", summary_line(label, label_width, summary));
    }

    // ④ findings with evidence and remediation
    let statuses: &[Status] = if opts.verbose {
        &[Status::Fail, Status::Unknown, Status::Pass, Status::Na]
    } else {
        &[Status::Fail, Status::Unknown]
    };
    let mut any = false;
    for status in statuses {
        let items: Vec<&RuleResult> = report.results.iter().filter(|r| r.status == *status).collect();
        if items.is_empty() {
            continue;
        }
        any = true;
        let _ = writeln!(out);
        let _ = writeln!(out, "{}", st.bold(&format!("■ {} {}件", section_title(*status), items.len())));
        for r in items {
            let _ = writeln!(out);
            write_result(&mut out, r, &st, opts.verbose);
        }
    }
    if !any {
        let _ = writeln!(out);
        let _ = writeln!(out, "指摘と確認不能な項目はありません。");
    }

    // ⑤ what the score does not mean
    let _ = writeln!(out);
    if !opts.verbose && report.summary.pass + report.summary.na > 0 {
        let _ = writeln!(out, "{}", st.dim("pass / na を含む全ルールと全根拠は --verbose で表示します。"));
    }
    if any {
        let _ = writeln!(
            out,
            "{}",
            st.dim("ルールの判定条件は harness explain <ID>、AIエージェントへの修正依頼文は --format prompt で出力できます。")
        );
    }
    let _ = writeln!(
        out,
        "{}",
        st.dim("充足率は静的チェックの充足率です。テストの成否、品質保証、自律運転の許可を意味しません。")
    );
    let _ = writeln!(out, "自律レベル未判定。実行結果と人の承認範囲は未確認です。");
    out
}
