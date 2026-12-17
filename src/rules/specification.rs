//! specification: verifiable spec hints (SPC-001..004).

use super::{unconfirmed, Outcome};
use crate::facts::spec::{Declaration, SpecState};
use crate::facts::{Facts, Unconfirmed};
use crate::reason::Reason;
use crate::report::Evidence;
use std::collections::BTreeMap;

/// Spec files whose body could not be read, plus unlisted entries.
fn unreadable(f: &Facts) -> Vec<Unconfirmed> {
    let mut out = f.specs.unconfirmed.clone();
    for file in &f.specs.files {
        match &file.state {
            SpecState::Unreadable(r) => out.push(unconfirmed(Evidence::path(&file.path), *r)),
            SpecState::BodyUnknown => out.push(unconfirmed(Evidence::line(&file.path, 1), Reason::FrontMatterUnclosed)),
            SpecState::Read { .. } => {}
        }
    }
    out
}

fn declarations(f: &Facts) -> Vec<(&str, &Declaration)> {
    f.specs
        .files
        .iter()
        .flat_map(|file| match &file.state {
            SpecState::Read { declarations, .. } => declarations.iter().map(|d| (file.path.as_str(), d)).collect(),
            _ => Vec::new(),
        })
        .collect()
}

const ID_FORMAT: &str = "`- **ABC-001** 要件の説明`";

pub fn spc001(f: &Facts) -> Outcome {
    let passes: Vec<Evidence> = f
        .specs
        .files
        .iter()
        .filter(|file| matches!(file.state, SpecState::Read { non_empty: true, .. }))
        .map(|file| Evidence::path(&file.path))
        .collect();
    if !passes.is_empty() {
        return Outcome::pass("本文のある仕様ファイルがあります。", passes);
    }
    let unknowns = unreadable(f);
    if !unknowns.is_empty() {
        return Outcome::unknown("仕様ファイルの本文を確認できません", &unknowns, "");
    }
    let (message, evidence) = if f.specs.files.is_empty() {
        ("所定の場所（spec.md、SPEC.md、specs/、docs/specs/）に仕様ファイルが見つかりません。", Vec::new())
    } else {
        (
            "仕様ファイルはありますが、本文が空です。",
            f.specs.files.iter().map(|file| Evidence::path(&file.path)).collect(),
        )
    };
    Outcome::fail(
        message,
        evidence,
        "specs/<機能名>.md（または spec.md）を作り、AIに任せる機能の要件を、検証できる粒度の箇条書きで書いてください。別の場所に仕様がある場合は、その要点か参照をここに置いてください。",
    )
}

pub fn spc002(f: &Facts) -> Outcome {
    let mut fails = Vec::new();
    let mut passes = Vec::new();
    for file in &f.specs.files {
        if let SpecState::Read { non_empty: true, declarations } = &file.state {
            match declarations.first() {
                None => fails.push(Evidence::path(&file.path)),
                Some(d) => passes.push(Evidence::line(&file.path, d.line)),
            }
        }
    }
    if !fails.is_empty() {
        return Outcome::fail(
            format!("要件IDの宣言（{ID_FORMAT} の形式）がない仕様ファイルがあります。この形式で見つからないだけで、要件がないとは限りません。"),
            fails,
            format!("各仕様の要件を {ID_FORMAT} の形式で宣言してください。IDは英大文字で始め、ハイフンと番号で終えます（例: CSV-001）。"),
        );
    }
    let unknowns = unreadable(f);
    if !unknowns.is_empty() {
        return Outcome::unknown("要件IDの宣言を確認できない仕様ファイルがあります", &unknowns, "");
    }
    if passes.is_empty() {
        return Outcome::na("本文のある仕様ファイルがないため対象外です。");
    }
    Outcome::pass("本文のある仕様ファイルすべてに要件IDの宣言があります。", passes)
}

pub fn spc003(f: &Facts) -> Outcome {
    let decls = declarations(f);
    let mut by_id: BTreeMap<&str, Vec<Evidence>> = BTreeMap::new();
    for (path, d) in &decls {
        by_id.entry(d.id.as_str()).or_default().push(Evidence::line(*path, d.line));
    }
    let duplicates: Vec<Evidence> = by_id.values().filter(|v| v.len() > 1).flatten().cloned().collect();
    if !duplicates.is_empty() {
        return Outcome::fail(
            "同じ要件IDが複数回宣言されています。",
            duplicates,
            "重複したIDの片方を未使用の番号に振り直し、そのIDを参照しているテストやコメントも合わせて更新してください。",
        );
    }
    let unknowns = unreadable(f);
    if !unknowns.is_empty() {
        return Outcome::unknown("要件IDの重複を確認できない仕様ファイルがあります", &unknowns, "");
    }
    if decls.is_empty() {
        return Outcome::na("要件IDの宣言がないため対象外です。");
    }
    Outcome::pass(format!("{}件の要件IDに重複はありません。", by_id.len()), Vec::new())
}

pub fn spc004(f: &Facts) -> Outcome {
    let decls = declarations(f);
    let fails: Vec<Evidence> =
        decls.iter().filter(|(_, d)| !d.bound).map(|(path, d)| Evidence::line(*path, d.line)).collect();
    if !fails.is_empty() {
        return Outcome::fail(
            "検証への紐付け（Verify: / 検証: など）がない要件IDがあります。",
            fails,
            "根拠の要件の直下に、字下げした箇条書きで `- Verify: <検証コマンドやテスト名>` を追加してください（Bind: / Trace: / 検証: / 照合: / 追跡: も可）。実際のテストの存在や成否はこのルールでは確認しません。",
        );
    }
    let unknowns = unreadable(f);
    if !unknowns.is_empty() {
        return Outcome::unknown("検証への紐付けを確認できない仕様ファイルがあります", &unknowns, "");
    }
    if decls.is_empty() {
        return Outcome::na("要件IDの宣言がないため対象外です。");
    }
    Outcome::pass(
        format!("{}件の要件すべてに検証への紐付けがあります（テストの存在や成否は確認していません）。", decls.len()),
        Vec::new(),
    )
}
