//! observability: records that can be checked later (OBS-001..004).

use super::loops::frame_field;
use super::verification::{without_tests, DETECTION_HINT};
use super::Outcome;
use crate::facts::ci::WorkflowData;
use crate::facts::Facts;
use crate::report::Evidence;

pub fn obs001(f: &Facts) -> Outcome {
    let out = frame_field(
        &f.loops,
        |fr| &fr.progress_file,
        "すべてのフレームに進捗ファイルの記載があります（生成済みかは確認していません）。",
        "進捗ファイル（progress_file）が未記載のフレームがあります。",
        "各 loop_frames の要素に `progress_file: .harness/progress/fix.md` のような記録先を書き、反復ごとの経過を後から追えるようにしてください。",
    );
    if out.status == crate::report::Status::Na {
        return Outcome::na("フレーム（loop_frames）の宣言がないため対象外です。");
    }
    out
}

/// OBS-002/003: any workflow with tests has the given record.
fn any_test_workflow(
    f: &Facts,
    pick: fn(&WorkflowData) -> &Option<Evidence>,
    pass: &str,
    fail: &str,
    remediation: &str,
) -> Outcome {
    if let Some(outcome) = without_tests(f) {
        return outcome;
    }
    let mut passes = Vec::new();
    let mut fails = Vec::new();
    for (path, data) in f.ci.parsed().filter(|(_, d)| !d.tests.is_empty()) {
        match pick(data) {
            Some(ev) => passes.push(ev.clone()),
            None => fails.push(Evidence::path(path)),
        }
    }
    if !passes.is_empty() {
        return Outcome::pass(pass, passes);
    }
    let unknowns = f.ci.undetermined();
    if !unknowns.is_empty() {
        return Outcome::unknown("テストを含むワークフローを確認しきれません", &unknowns, DETECTION_HINT);
    }
    Outcome::fail(fail, fails, remediation)
}

pub fn obs002(f: &Facts) -> Outcome {
    any_test_workflow(
        f,
        |d| &d.artifact,
        "テストを含むワークフローに actions/upload-artifact のステップがあります（保存の成否は確認していません）。",
        "テストを含むワークフローに、成果物を保存する actions/upload-artifact（with.path 付き）のステップがありません。",
        "テストのレポートやログを `uses: actions/upload-artifact@v4` と `with.path` で保存してください。失敗時にも残すには `if: always()` を付けます。",
    )
}

pub fn obs003(f: &Facts) -> Outcome {
    any_test_workflow(
        f,
        |d| &d.step_summary,
        "テストを含むワークフローがジョブサマリー（$GITHUB_STEP_SUMMARY）に書き出しています（内容は確認していません）。",
        "テストを含むワークフローに、ジョブサマリー（$GITHUB_STEP_SUMMARY）への書き出しがありません。",
        "テスト結果の要約を `echo \"...\" >> \"$GITHUB_STEP_SUMMARY\"` でジョブサマリーに書き出し、PRの画面から結果を追えるようにしてください。",
    )
}

pub fn obs004(f: &Facts) -> Outcome {
    if let Some(outcome) = without_tests(f) {
        return outcome;
    }
    let (mut passes, mut fails) = (Vec::new(), Vec::new());
    for t in f.ci.tests() {
        if t.named {
            passes.push(t.evidence.clone());
        } else {
            fails.push(t.evidence.clone());
        }
    }
    if !fails.is_empty() {
        return Outcome::fail(
            "名前（name）も id もないテストステップがあります。",
            fails,
            "テストを実行するステップに `name: Unit tests` のような名前（または id）を付け、ログやチェックの一覧でどのステップか分かるようにしてください。",
        );
    }
    let unknowns = f.ci.undetermined();
    if !unknowns.is_empty() {
        return Outcome::unknown("すべてのテストステップを確認しきれません", &unknowns, DETECTION_HINT);
    }
    Outcome::pass("テストを実行するステップすべてに name または id があります。", passes)
}
