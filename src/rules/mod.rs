//! The 43 rules (documented in docs/rules.md): the registry, and how outcomes are built.
//!
//! A rule is a pure function from [`Facts`] to an [`Outcome`]. Rules never touch the file
//! system. IDs are never reused for a different meaning.

mod context;
mod environment;
mod guardrails;
mod loops;
mod observability;
mod specification;
mod verification;

use crate::facts::{Facts, Unconfirmed};
use crate::reason::{describe_all, fix_all, Reason};
use crate::report::{Category, Evidence, RuleResult, Severity, Status};

/// What a rule concluded. Constructors enforce that `fail` and `unknown` carry a remediation
/// and that `pass` and `na` do not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub status: Status,
    pub message: String,
    pub evidence: Vec<Evidence>,
    pub remediation: Option<String>,
}

impl Outcome {
    pub fn pass(message: impl Into<String>, evidence: Vec<Evidence>) -> Outcome {
        Outcome { status: Status::Pass, message: message.into(), evidence, remediation: None }
    }

    pub fn na(message: impl Into<String>) -> Outcome {
        Outcome { status: Status::Na, message: message.into(), evidence: Vec::new(), remediation: None }
    }

    pub fn fail(message: impl Into<String>, evidence: Vec<Evidence>, remediation: impl Into<String>) -> Outcome {
        Outcome { status: Status::Fail, message: message.into(), evidence, remediation: Some(remediation.into()) }
    }

    /// `base` states what could not be confirmed; the reasons are appended to it. The
    /// remediation is `extra` (rule-specific advice, may be empty) followed by how to fix
    /// each reason.
    pub fn unknown(base: &str, unknowns: &[Unconfirmed], extra: &str) -> Outcome {
        let reasons = describe_all(unknowns.iter().map(|u| u.reason));
        let mut remediation = format!("{extra}{}", fix_all(unknowns.iter().map(|u| u.reason)));
        if remediation.is_empty() {
            remediation.push_str("根拠の入力を静的に確認できる状態にしてから再実行してください。");
        }
        let message = if reasons.is_empty() { format!("{base}。") } else { format!("{base}。理由: {reasons}。") };
        Outcome {
            status: Status::Unknown,
            message,
            evidence: unknowns.iter().map(|u| u.evidence.clone()).collect(),
            remediation: Some(remediation),
        }
    }
}

pub(crate) fn unconfirmed(evidence: Evidence, reason: Reason) -> Unconfirmed {
    Unconfirmed::new(evidence, reason)
}

/// A registered rule.
#[derive(Clone, Copy)]
pub struct Rule {
    pub id: &'static str,
    pub category: Category,
    pub severity: Severity,
    pub title: &'static str,
    pub check: fn(&Facts) -> Outcome,
}

impl std::fmt::Debug for Rule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rule").field("id", &self.id).field("category", &self.category).finish()
    }
}

impl Rule {
    pub fn evaluate(&self, facts: &Facts) -> RuleResult {
        let outcome = (self.check)(facts);
        RuleResult {
            id: self.id,
            category: self.category,
            severity: self.severity,
            status: outcome.status,
            title: self.title,
            message: outcome.message,
            evidence: outcome.evidence,
            remediation: outcome.remediation,
        }
    }
}

macro_rules! rule {
    ($id:literal, $cat:ident, $sev:ident, $title:literal, $check:path) => {
        Rule { id: $id, category: Category::$cat, severity: Severity::$sev, title: $title, check: $check }
    };
}

/// All rules in canonical order: by category, then by ID.
pub static RULES: [Rule; 43] = [
    rule!("CTX-001", Context, Warning, "指示書の本文", context::ctx001),
    rule!("CTX-002", Context, Critical, "指示書の参照先", context::ctx002),
    rule!("CTX-003", Context, Warning, "Skillsの定義", context::ctx003),
    rule!("CTX-004", Context, Warning, "Skill名の重複", context::ctx004),
    rule!("CTX-005", Context, Info, "指示書の二重管理", context::ctx005),
    rule!("CTX-006", Context, Warning, "Claude CodeからのAGENTS.mdの読み込み", context::ctx006),
    rule!("CTX-007", Context, Warning, "指示書のサイズ", context::ctx007),
    rule!("CTX-008", Context, Warning, "指示書のリンク切れ", context::ctx008),
    rule!("CTX-009", Context, Warning, "ルールファイルの書式", context::ctx009),
    rule!("CTX-010", Context, Warning, "指示書の検証コマンド", context::ctx010),
    rule!("ENV-001", Environment, Warning, "ルートマニフェスト", environment::env001),
    rule!("ENV-002", Environment, Warning, "ロックファイル", environment::env002),
    rule!("ENV-003", Environment, Warning, "パッケージマネージャの一貫性", environment::env003),
    rule!("ENV-004", Environment, Info, "セットアップ手順", environment::env004),
    rule!("ENV-005", Environment, Warning, "指示書のスクリプト参照", environment::env005),
    rule!("ENV-006", Environment, Warning, "指示書のパッケージマネージャ", environment::env006),
    rule!("ENV-007", Environment, Info, "実行環境の版の固定", environment::env007),
    rule!("SPC-001", Specification, Warning, "仕様ファイル", specification::spc001),
    rule!("SPC-002", Specification, Warning, "要件IDの宣言", specification::spc002),
    rule!("SPC-003", Specification, Warning, "要件IDの重複", specification::spc003),
    rule!("SPC-004", Specification, Warning, "要件と検証の紐付け", specification::spc004),
    rule!("VER-001", Verification, Warning, "テストの入口", verification::ver001),
    rule!("VER-002", Verification, Warning, "CIワークフロー", verification::ver002),
    rule!("VER-003", Verification, Warning, "CIでのテスト実行", verification::ver003),
    rule!("VER-004", Verification, Critical, "テスト失敗の扱い", verification::ver004),
    rule!("VER-005", Verification, Warning, "プルリクエストでのCI", verification::ver005),
    rule!("VER-006", Verification, Critical, "テスト失敗の握りつぶし", verification::ver006),
    rule!("GRD-001", Guardrails, Warning, "Claude Code設定の構文", guardrails::grd001),
    rule!("GRD-002", Guardrails, Critical, "フックのスクリプト", guardrails::grd002),
    rule!("GRD-003", Guardrails, Warning, "広すぎる許可", guardrails::grd003),
    rule!("GRD-004", Guardrails, Info, "コードオーナー", guardrails::grd004),
    rule!("GRD-005", Guardrails, Warning, "権限確認とサンドボックスの無効化", guardrails::grd005),
    rule!("GRD-006", Guardrails, Critical, "平文のシークレット", guardrails::grd006),
    rule!("GRD-007", Guardrails, Warning, "MCPサーバーの定義", guardrails::grd007),
    rule!("GRD-008", Guardrails, Info, "検証基盤のコードオーナー", guardrails::grd008),
    rule!("LOP-001", Loop, Critical, "反復回数の上限", loops::lop001),
    rule!("LOP-002", Loop, Warning, "終了条件", loops::lop002),
    rule!("LOP-003", Loop, Warning, "人への引き継ぎ先", loops::lop003),
    rule!("LOP-004", Loop, Warning, "停滞判定", loops::lop004),
    rule!("OBS-001", Observability, Info, "進捗の記録先", observability::obs001),
    rule!("OBS-002", Observability, Info, "テスト結果の保存", observability::obs002),
    rule!("OBS-003", Observability, Info, "ジョブサマリー", observability::obs003),
    rule!("OBS-004", Observability, Info, "テストステップの名前", observability::obs004),
];

/// Look up a rule by ID.
pub fn find(id: &str) -> Option<&'static Rule> {
    RULES.iter().find(|r| r.id == id)
}

/// Evaluate the rules of the given categories.
pub fn evaluate(facts: &Facts, scope: &[Category]) -> Vec<RuleResult> {
    RULES.iter().filter(|r| scope.contains(&r.category)).map(|r| r.evaluate(facts)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn registry_has_unique_ids_and_expected_counts() {
        let ids: HashSet<&str> = RULES.iter().map(|r| r.id).collect();
        assert_eq!(ids.len(), RULES.len());
        let counts: Vec<usize> =
            Category::ALL.iter().map(|c| RULES.iter().filter(|r| r.category == *c).count()).collect();
        assert_eq!(counts, vec![10, 7, 4, 6, 8, 4, 4]);
        let mut sorted: Vec<&str> = RULES.iter().map(|r| r.id).collect();
        sorted.sort_by_key(|id| (Category::ALL.iter().position(|c| find(id).unwrap().category == *c), *id));
        assert_eq!(sorted, RULES.iter().map(|r| r.id).collect::<Vec<_>>(), "registry is in canonical order");
    }

    #[test]
    fn ids_match_their_category_prefix() {
        for rule in &RULES {
            let prefix = match rule.category {
                Category::Context => "CTX-",
                Category::Environment => "ENV-",
                Category::Specification => "SPC-",
                Category::Verification => "VER-",
                Category::Guardrails => "GRD-",
                Category::Loop => "LOP-",
                Category::Observability => "OBS-",
            };
            assert!(rule.id.starts_with(prefix), "{}", rule.id);
        }
    }
}
