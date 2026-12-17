//! A ready-to-paste instruction for a coding agent, built only from the report: the same
//! paths, fields and remediations, ordered by severity. No model is called.

use super::sanitize;
use crate::baseline::Baseline;
use crate::report::{Evidence, Report, RuleResult, Status};
use std::fmt::Write as _;

fn location(ev: &Evidence) -> String {
    let mut loc = format!("`{}", sanitize(&ev.path).replace('`', "'"));
    if let Some(line) = ev.line {
        let _ = write!(loc, ":{line}");
    }
    loc.push('`');
    if let Some(field) = &ev.field {
        let _ = write!(loc, "（{}）", sanitize(field));
    }
    loc
}

fn task(out: &mut String, n: usize, r: &RuleResult) {
    let _ = writeln!(out, "### {n}. [{}] {} {}", r.severity.as_str(), r.id, r.title);
    let _ = writeln!(out);
    let _ = writeln!(out, "- 問題: {}", sanitize(&r.message));
    if !r.evidence.is_empty() {
        let shown: Vec<String> = r.evidence.iter().take(10).map(location).collect();
        let more = if r.evidence.len() > 10 { format!(" ほか{}件", r.evidence.len() - 10) } else { String::new() };
        let _ = writeln!(out, "- 根拠: {}{more}", shown.join("、"));
    }
    if let Some(fix) = &r.remediation {
        let _ = writeln!(out, "- 直し方: {}", sanitize(fix));
    }
    let _ = writeln!(out, "- 判定条件: `harness explain {}`", r.id);
    let _ = writeln!(out);
}

pub fn prompt(report: &Report, baseline: Option<&Baseline>) -> String {
    let open = |status: Status| -> Vec<&RuleResult> {
        report.results.iter().filter(|r| r.status == status && !baseline.is_some_and(|b| b.is_known(r))).collect()
    };
    let fails = open(Status::Fail);
    let unknowns = open(Status::Unknown);
    let mut out = String::new();
    let _ = writeln!(out, "# AIエージェント向けハーネスの修正依頼");
    let _ = writeln!(out);
    if fails.is_empty() && unknowns.is_empty() {
        let _ = writeln!(
            out,
            "`harness doctor` の静的診断では、直す項目も確認が必要な項目もありませんでした。作業は不要です。"
        );
        return out;
    }
    let _ = writeln!(
        out,
        "このリポジトリを `harness doctor`（harness-doctor {}）で静的に診断したところ、AIエージェントが安全に作業するための土台に次の問題が見つかりました。上から順に直してください。",
        report.version
    );
    let _ = writeln!(out);
    let _ = writeln!(out, "## 守ること");
    let _ = writeln!(out);
    let _ = writeln!(out, "- 根拠のファイルを読んでから変更する。コマンド・パス・設定キーを推測で書かない。");
    let _ = writeln!(out, "- テストや CI のチェックを弱めたり、ルールを無効にしたりして通さない。");
    let _ = writeln!(out, "- シークレットの値を表示・コミットしない。漏えいした値は人に失効を依頼する。");
    let _ = writeln!(out, "- 方針の判断が要る変更（担当者の決定、権限の範囲など）は、案を示して人に確認する。");
    let _ = writeln!(out, "- 直したら `harness doctor` を再実行し、指摘が消えたことを確かめる。");
    let mut n = 0;
    if !fails.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "## 直す項目（{}件）", fails.len());
        let _ = writeln!(out);
        for r in fails {
            n += 1;
            task(&mut out, n, r);
        }
    }
    if !unknowns.is_empty() {
        let _ = writeln!(out, "## 静的に確認できなかった項目（{}件）", unknowns.len());
        let _ = writeln!(out);
        let _ = writeln!(out, "次の項目は、読めない入力や動的な式のため判定できませんでした。確認できる形に直せるなら直し、意図した構成なら理由を報告してください。");
        let _ = writeln!(out);
        for r in unknowns {
            n += 1;
            task(&mut out, n, r);
        }
    }
    out
}
