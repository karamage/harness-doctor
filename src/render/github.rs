//! GitHub Actions workflow commands: one annotation per finding, shown on the run and in the
//! pull request's changed files.

use crate::baseline::Baseline;
use crate::report::{Report, Severity, Status};
use std::fmt::Write as _;

fn escape_data(s: &str) -> String {
    s.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A")
}

fn escape_property(s: &str) -> String {
    escape_data(s).replace(':', "%3A").replace(',', "%2C")
}

pub fn github(report: &Report, baseline: Option<&Baseline>) -> String {
    let mut out = String::new();
    for r in &report.results {
        if !matches!(r.status, Status::Fail | Status::Unknown) || baseline.is_some_and(|b| b.is_known(r)) {
            continue;
        }
        let command = match (r.status, r.severity) {
            (Status::Fail, Severity::Critical) => "error",
            (Status::Fail, Severity::Warning) => "warning",
            _ => "notice",
        };
        let mut props = Vec::new();
        if let Some(ev) = r.evidence.first() {
            props.push(format!("file={}", escape_property(&ev.path)));
            if let Some(line) = ev.line {
                props.push(format!("line={line}"));
            }
        }
        let status = if r.status == Status::Unknown { " (unknown)" } else { "" };
        props.push(format!("title={}", escape_property(&format!("{} {}{status}", r.id, r.title))));
        let mut text = r.message.clone();
        if let Some(fix) = &r.remediation {
            let _ = write!(text, " 改善案: {fix}");
        }
        let _ = writeln!(out, "::{command} {}::{}", props.join(","), escape_data(&text));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping() {
        assert_eq!(escape_property("a:b,c%\n"), "a%3Ab%2Cc%25%0A");
        assert_eq!(escape_data("50%: x\ny"), "50%25: x%0Ay");
    }
}
