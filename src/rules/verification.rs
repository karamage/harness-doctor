//! verification: tests and CI (VER-001..006).

use super::{unconfirmed, Outcome};
use crate::facts::ci::{Detection, Flag, WorkflowState};
use crate::facts::environment::{JsonManifest, TomlManifest};
use crate::facts::{Facts, Unconfirmed};
use crate::reason::Reason;
use crate::report::Evidence;

pub fn ver001(f: &Facts) -> Outcome {
    let env = &f.environment;
    if !env.has_node() && !env.has_rust() {
        return Outcome::na("対応する言語（Node.js / Rust）を検出しなかったため対象外です。");
    }
    let mut fails = Vec::new();
    let mut unknowns = Vec::new();
    let mut passes = Vec::new();
    match &env.package_json {
        JsonManifest::Missing => {}
        JsonManifest::Object(map) => {
            let test = map.get("scripts").and_then(|s| s.get("test")).and_then(|t| t.as_str());
            let ok = test.is_some_and(|t| {
                let t = t.trim();
                !t.is_empty() && !t.contains("Error: no test specified") && t != "true" && t != "exit 0"
            });
            let ev = Evidence::field("package.json", "scripts.test");
            if ok {
                passes.push(ev);
            } else {
                fails.push(ev);
            }
        }
        JsonManifest::Invalid => unknowns.push(unconfirmed(Evidence::path("package.json"), Reason::SyntaxError)),
        JsonManifest::NotObject => unknowns.push(unconfirmed(Evidence::path("package.json"), Reason::InvalidStructure)),
        JsonManifest::Unreadable(r) => unknowns.push(unconfirmed(Evidence::path("package.json"), *r)),
    }
    match &env.cargo_toml {
        TomlManifest::Missing => {}
        TomlManifest::Table(table) => {
            if table.get("package").is_some_and(|p| p.is_table()) {
                passes.push(Evidence::field("Cargo.toml", "package"));
            } else if table.contains_key("workspace") {
                unknowns.push(unconfirmed(Evidence::field("Cargo.toml", "workspace"), Reason::VirtualWorkspace));
            } else {
                fails.push(Evidence::field("Cargo.toml", "package"));
            }
        }
        TomlManifest::Invalid => unknowns.push(unconfirmed(Evidence::path("Cargo.toml"), Reason::SyntaxError)),
        TomlManifest::Unreadable(r) => unknowns.push(unconfirmed(Evidence::path("Cargo.toml"), *r)),
    }
    if !fails.is_empty() {
        return Outcome::fail(
            "標準のテストの入口がありません（scripts.test が未設定・既定のまま・何もしない、または Cargo.toml に [package] がない）。",
            fails,
            "package.json の scripts.test に実際のテストコマンド（例: \"vitest run\"）を設定してください。Rust では [package] を持つ Cargo.toml にして `cargo test` が動くようにしてください。",
        );
    }
    if !unknowns.is_empty() {
        let extra = if unknowns.iter().any(|u| u.reason == Reason::VirtualWorkspace) {
            "仮想ワークスペースでは各メンバーのテストを静的に確認しません。メンバーのテストをCIで実行しているかは VER-003 で確認してください。"
        } else {
            ""
        };
        return Outcome::unknown("テストの入口を確認できません", &unknowns, extra);
    }
    Outcome::pass("標準のテストの入口があります（テスト件数や実効性は確認していません）。", passes)
}

pub fn ver002(f: &Facts) -> Outcome {
    let ci = &f.ci;
    if ci.workflows.is_empty() && ci.unconfirmed.is_empty() {
        return Outcome::fail(
            "GitHub Actions未検出: .github/workflows/*.yml（*.yaml）がありません。",
            vec![Evidence::path(".github/workflows")],
            ".github/workflows/ci.yml を作り、pull_request で起動してテストを実行するジョブを定義してください。初版はGitHub Actions以外のCIを読みません。",
        );
    }
    let mut fails = Vec::new();
    let mut unknowns = ci.unconfirmed.clone();
    let mut passes = Vec::new();
    for wf in &ci.workflows {
        match &wf.state {
            WorkflowState::Parsed(_) => passes.push(Evidence::path(&wf.path)),
            WorkflowState::Invalid { evidence, .. } => fails.push(evidence.clone()),
            WorkflowState::Unreadable(r) => unknowns.push(unconfirmed(Evidence::path(&wf.path), *r)),
        }
    }
    if !fails.is_empty() {
        return Outcome::fail(
            "YAMLの構文が不正か、空でない jobs を持たないワークフローがあります。",
            fails,
            "根拠のワークフローを、トップレベルがマッピングで、空でない jobs マッピングを持つ正しいYAMLに直してください。`actionlint` などで手元で確認できます。",
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown("ワークフローを確認できません", &unknowns, "");
    }
    Outcome::pass("GitHub Actionsのワークフローはすべて読めて、jobs があります。", passes)
}

/// Remediation for an undetermined test detection.
pub(crate) const DETECTION_HINT: &str =
    "テストは `run: npm test` や `run: cargo test --locked` のような単独行で書くと確実に検出できます。";

/// Shared handling when there is no positive test invocation.
pub(crate) fn without_tests(f: &Facts) -> Option<Outcome> {
    match f.ci.detection() {
        Detection::Found => None,
        Detection::NoCi | Detection::NotFound => Some(Outcome::na("CIにテスト呼び出しがないため対象外です。")),
        Detection::Undetermined => {
            Some(Outcome::unknown("CIのテスト呼び出しを検出できません", &f.ci.undetermined(), DETECTION_HINT))
        }
    }
}

pub fn ver003(f: &Facts) -> Outcome {
    match f.ci.detection() {
        Detection::NoCi => Outcome::na("CIのワークフローがないため対象外です。"),
        Detection::Found => Outcome::pass(
            "CIにテスト呼び出しのステップがあります（実際に実行・成功したかは確認していません）。",
            f.ci.tests().map(|t| t.evidence.clone()).collect(),
        ),
        Detection::NotFound => Outcome::fail(
            "CIの run にテスト呼び出しが見つかりません。初版が認識するのは npm / pnpm / yarn / bun の `test`・`run test` と `cargo test` の単独行だけです。",
            f.ci.workflows.iter().map(|w| Evidence::path(&w.path)).collect(),
            "pull_request で動くワークフローに、`run: npm test` や `run: cargo test --locked` のような単独行のテストステップを追加してください。",
        ),
        Detection::Undetermined => {
            Outcome::unknown("CIのテスト呼び出しの有無を確認できません", &f.ci.undetermined(), DETECTION_HINT)
        }
    }
}

pub fn ver004(f: &Facts) -> Outcome {
    if let Some(outcome) = without_tests(f) {
        return outcome;
    }
    let mut fails = Vec::new();
    let mut unknowns: Vec<Unconfirmed> = f.ci.undetermined();
    let mut passes = Vec::new();
    for t in f.ci.tests() {
        for (flag, ev) in [(t.step_flag, &t.step_flag_evidence), (t.job_flag, &t.job_flag_evidence)] {
            match flag {
                Flag::True => fails.push(ev.clone()),
                Flag::Other => unknowns.push(unconfirmed(ev.clone(), Reason::DynamicExpression)),
                Flag::Absent | Flag::False => {}
            }
        }
        passes.push(t.evidence.clone());
    }
    if !fails.is_empty() {
        return Outcome::fail(
            "テストのステップまたはその親ジョブが continue-on-error: true で、テストが失敗してもCIが成功扱いになります。",
            fails,
            "根拠の continue-on-error: true を削除するか false にし、テストが失敗したらCIが失敗するようにしてください。不安定なテストは別のジョブに隔離して直してください。",
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown(
            "テストの失敗がCIの失敗になるかを確認できません",
            &unknowns,
            "テストのステップとジョブの continue-on-error は、式ではなく false を明示するか削除してください。",
        );
    }
    Outcome::pass("テストのステップは失敗を許容していません（テストが実際に成功するかは確認していません）。", passes)
}

pub fn ver005(f: &Facts) -> Outcome {
    if let Some(outcome) = without_tests(f) {
        return outcome;
    }
    let mut passes = Vec::new();
    let mut fails = Vec::new();
    for (path, data) in f.ci.parsed().filter(|(_, d)| !d.tests.is_empty()) {
        match &data.pull_request {
            Some(ev) => passes.push(ev.clone()),
            None => fails.push(Evidence::field(path, "on")),
        }
    }
    if !passes.is_empty() {
        return Outcome::pass(
            "テストを実行するワークフローが pull_request で起動します（パス・ブランチ条件と必須チェックは確認していません）。",
            passes,
        );
    }
    let unknowns = f.ci.undetermined();
    if !unknowns.is_empty() {
        return Outcome::unknown("プルリクエストでテストが動くかを確認できません", &unknowns, DETECTION_HINT);
    }
    Outcome::fail(
        "テストを実行するワークフローが pull_request で起動しません。",
        fails,
        "テストを実行するワークフローの on に pull_request を追加してください。マージ前に必ず通すには、ブランチ保護でこのチェックを必須にしてください。",
    )
}

pub fn ver006(f: &Facts) -> Outcome {
    if let Some(outcome) = without_tests(f) {
        return outcome;
    }
    let mut fails = Vec::new();
    let mut unknowns: Vec<Unconfirmed> = Vec::new();
    let mut passes = Vec::new();
    for t in f.ci.tests() {
        fails.extend(t.swallowed.iter().cloned());
        unknowns.extend(t.swallow_unsure.iter().cloned());
        passes.push(t.evidence.clone());
    }
    if !fails.is_empty() {
        return Outcome::fail(
            "テストの行が `|| true` のような常に成功する後続か、pipefail のないシェルでのパイプ（`npm test | tee log` など）で終わっていて、テストが失敗してもステップが成功します。",
            fails,
            "`|| true` などを削除してください。ログを残したいパイプは、ステップに `shell: bash` を指定するか（GitHub は `bash -eo pipefail` で実行します）、`set -o pipefail` を先に書いてください。",
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown(
            "パイプしたテストの失敗がステップの失敗になるかを確認できません",
            &unknowns,
            "パイプでテストを流すステップには `shell: bash` を明示すると静的に確認できます。",
        );
    }
    Outcome::pass("テストの行は失敗を打ち消していません（テストが実際に成功するかは確認していません）。", passes)
}
