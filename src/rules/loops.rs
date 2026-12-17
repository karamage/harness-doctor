//! loop: iteration limits and hand-off (LOP-001..004).

use super::{unconfirmed, Outcome};
use crate::facts::loops::Loops;
use crate::facts::{Facts, Unconfirmed};
use crate::reason::Reason;

const NO_DECLARATION: &str = "反復処理の宣言（loop_frames や worker）がないため対象外です。";

fn all_unconfirmed(l: &Loops) -> Vec<Unconfirmed> {
    l.frames_unconfirmed.iter().chain(&l.workers_unconfirmed).cloned().collect()
}

pub fn lop001(f: &Facts) -> Outcome {
    let l = &f.loops;
    let fields = l.frames.iter().map(|fr| &fr.max_iterations).chain(l.workers.iter().map(|w| &w.max_iterations));
    let (mut passes, mut fails) = (Vec::new(), Vec::new());
    for field in fields {
        if field.positive_int().is_some() {
            passes.push(field.evidence.clone());
        } else {
            fails.push(field.evidence.clone());
        }
    }
    if !fails.is_empty() {
        return Outcome::fail(
            "反復回数の上限（max_iterations）が正の整数で明示されていません（実行時の既定値の有無は確認していません）。",
            fails,
            "各 loop_frames の要素と、worker を宣言した仕様の front matter に `max_iterations: 5` のような正の整数を明示してください。上限がないと、AIが同じ修正を際限なく繰り返すおそれがあります。",
        );
    }
    let unknowns = all_unconfirmed(l);
    if !unknowns.is_empty() {
        return Outcome::unknown("反復処理の宣言を確認できません", &unknowns, "");
    }
    if passes.is_empty() {
        return Outcome::na(NO_DECLARATION);
    }
    Outcome::pass("正の整数の上限が明示されています。", passes)
}

/// LOP-002/003 and OBS-001: a non-empty string field required on every frame.
pub(crate) fn frame_field(
    l: &Loops,
    pick: fn(&crate::facts::loops::Frame) -> &crate::facts::loops::Field,
    pass: &str,
    fail: &str,
    remediation: &str,
) -> Outcome {
    let (mut passes, mut fails) = (Vec::new(), Vec::new());
    for frame in &l.frames {
        let field = pick(frame);
        if field.is_non_empty_string() {
            passes.push(field.evidence.clone());
        } else {
            fails.push(field.evidence.clone());
        }
    }
    if !fails.is_empty() {
        return Outcome::fail(fail, fails, remediation);
    }
    if !l.frames_unconfirmed.is_empty() {
        return Outcome::unknown("反復処理のフレーム宣言を確認できません", &l.frames_unconfirmed, "");
    }
    if passes.is_empty() {
        return Outcome::na(if l.workers.is_empty() {
            NO_DECLARATION
        } else {
            "ワーカーだけの宣言で、フレーム（loop_frames）がないため対象外です。"
        });
    }
    Outcome::pass(pass, passes)
}

pub fn lop002(f: &Facts) -> Outcome {
    frame_field(
        &f.loops,
        |fr| &fr.exit_condition,
        "終了条件の記載があります。",
        "終了条件（exit_condition）が未記載のフレームがあります。",
        "各 loop_frames の要素に、`exit_condition: テストがすべて成功` のように、何を満たせば反復を止めるかを書いてください。",
    )
}

pub fn lop003(f: &Facts) -> Outcome {
    frame_field(
        &f.loops,
        |fr| &fr.escalation_target,
        "上限到達時の引き継ぎ先の記載があります。",
        "人への引き継ぎ先が未記載です。",
        "上限到達時に誰へ何を渡すかを記述してください。",
    )
}

pub fn lop004(f: &Facts) -> Outcome {
    let l = &f.loops;
    let (mut passes, mut fails) = (Vec::new(), Vec::new());
    let mut unknowns = l.workers_unconfirmed.clone();
    for w in &l.workers {
        match (w.stuck_threshold.positive_int(), w.max_iterations.positive_int()) {
            (None, _) => fails.push(w.stuck_threshold.evidence.clone()),
            (Some(_), None) => unknowns.push(unconfirmed(w.max_iterations.evidence.clone(), Reason::InvalidLimit)),
            (Some(stuck), Some(max)) if stuck > max => {
                fails.push(w.stuck_threshold.evidence.clone());
                fails.push(w.max_iterations.evidence.clone());
            }
            (Some(_), Some(_)) => passes.push(w.stuck_threshold.evidence.clone()),
        }
    }
    if !fails.is_empty() {
        return Outcome::fail(
            "停滞判定（stuck_threshold）が正の整数で未設定か、max_iterations を超えています。",
            fails,
            "worker を宣言した仕様の front matter に、max_iterations 以下の正の整数で `stuck_threshold: 2` のように書いてください。同じ失敗が続いたときに早めに止めて人に戻すための値です。",
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown("停滞判定を確認できません", &unknowns, "");
    }
    if passes.is_empty() {
        return Outcome::na("対象のワーカー宣言がありません。");
    }
    Outcome::pass("停滞判定が max_iterations 以下の正の整数で設定されています。", passes)
}
