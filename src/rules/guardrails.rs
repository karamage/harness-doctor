//! guardrails: Claude Code settings and change ownership (GRD-001..004).

use super::{unconfirmed, Outcome};
use crate::facts::settings::{Allow, Codeowners, HookTarget, Hooks, Settings, SettingsObject, SETTINGS};
use crate::facts::Facts;
use crate::reason::Reason;
use crate::report::Evidence;

/// The settings object, or the outcome to return when it is not available.
fn object<'a>(f: &'a Facts, missing: &str, what: &str) -> Result<&'a SettingsObject, Outcome> {
    let reason = match &f.settings {
        Settings::Object(obj) => return Ok(obj),
        Settings::Missing => return Err(Outcome::na(missing)),
        Settings::Unreadable(r) => *r,
        Settings::Invalid => Reason::SyntaxError,
        Settings::NotObject => Reason::InvalidStructure,
    };
    Err(Outcome::unknown(
        what,
        &[unconfirmed(Evidence::path(SETTINGS), reason)],
        "GRD-001 の指摘を先に直してください。",
    ))
}

pub fn grd001(f: &Facts) -> Outcome {
    let remediation = "`.claude/settings.json` を、トップレベルがオブジェクトの正しいJSONに直し、hooks と permissions もオブジェクトで書いてください。`jq . .claude/settings.json` で構文を確認できます。";
    match &f.settings {
        Settings::Missing => Outcome::na("`.claude/settings.json` がないため対象外です。"),
        Settings::Unreadable(r) => Outcome::unknown(
            "`.claude/settings.json` を確認できません",
            &[unconfirmed(Evidence::path(SETTINGS), *r)],
            "",
        ),
        Settings::Invalid => Outcome::fail(
            "`.claude/settings.json` をJSONとして解析できません。",
            vec![Evidence::path(SETTINGS)],
            remediation,
        ),
        Settings::NotObject => Outcome::fail(
            "`.claude/settings.json` のトップレベルがオブジェクトではありません。",
            vec![Evidence::path(SETTINGS)],
            remediation,
        ),
        Settings::Object(obj) if !obj.type_problems.is_empty() => Outcome::fail(
            "`.claude/settings.json` の hooks または permissions がオブジェクトではありません。",
            obj.type_problems.clone(),
            remediation,
        ),
        Settings::Object(_) => Outcome::pass(
            "`.claude/settings.json` の構文と hooks / permissions の型は正しく読めます。",
            vec![Evidence::path(SETTINGS)],
        ),
    }
}

pub fn grd002(f: &Facts) -> Outcome {
    let obj = match object(f, "`.claude/settings.json` がないため対象外です。", "フックの設定を確認できません")
    {
        Ok(obj) => obj,
        Err(outcome) => return outcome,
    };
    let (commands, invalid) = match &obj.hooks {
        Hooks::Absent => return Outcome::na("フックが設定されていないため対象外です。"),
        Hooks::Parsed { commands, invalid } => (commands, invalid),
    };
    let mut fails = Vec::new();
    let mut unknowns: Vec<_> = invalid.iter().map(|ev| unconfirmed(ev.clone(), Reason::InvalidStructure)).collect();
    let mut passes = Vec::new();
    for cmd in commands {
        match cmd.target {
            HookTarget::NotAScript => {}
            HookTarget::Regular => passes.push(cmd.evidence.clone()),
            HookTarget::Missing | HookTarget::NotRegular => fails.push(cmd.evidence.clone()),
            HookTarget::Unconfirmed(reason) => unknowns.push(unconfirmed(cmd.evidence.clone(), reason)),
        }
    }
    if !fails.is_empty() {
        return Outcome::fail(
            "フックが呼ぶローカルスクリプトが、通常ファイルとして存在しません。",
            fails,
            "根拠のフックが指すスクリプトを作成してコミットするか、command のパスを実在するファイルに直してください。フックが失敗すると、AIの作業が止まるかガードが効かなくなります。",
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown(
            "フックが呼ぶスクリプトを静的に確認できません",
            &unknowns,
            "フックの command は `./scripts/hook.sh` や `bash scripts/hook.sh` の形にすると、参照先の存在を静的に確認できます。",
        );
    }
    if passes.is_empty() {
        return Outcome::na("ローカルスクリプトを呼ぶ command フックがないため対象外です。");
    }
    Outcome::pass("フックが呼ぶローカルスクリプトはすべて存在します（中身と実行権限は確認していません）。", passes)
}

pub fn grd003(f: &Facts) -> Outcome {
    let obj = match object(f, "`.claude/settings.json` がないため対象外です。", "許可設定を確認できません")
    {
        Ok(obj) => obj,
        Err(outcome) => return outcome,
    };
    match &obj.allow {
        Allow::Absent => Outcome::na("permissions.allow が設定されていないため対象外です。"),
        Allow::Invalid(ev) => Outcome::unknown(
            "permissions.allow を確認できません",
            &[unconfirmed(ev.clone(), Reason::InvalidStructure)],
            "permissions はオブジェクト、permissions.allow は文字列の配列で書いてください。",
        ),
        Allow::List { broad, .. } if !broad.is_empty() => Outcome::fail(
            "permissions.allow に任意のコマンドを許す候補（*、Bash、Bash(*)）があります。実効権限は断定していません。",
            broad.clone(),
            "根拠の広い許可を削除し、`Bash(npm test:*)` や `Bash(cargo test:*)` のように必要なコマンドだけを個別に許可してください。",
        ),
        Allow::List { non_string, .. } if !non_string.is_empty() => Outcome::unknown(
            "permissions.allow に文字列でない要素があります",
            &non_string.iter().map(|ev| unconfirmed(ev.clone(), Reason::UnsupportedValue)).collect::<Vec<_>>(),
            "permissions.allow の要素はすべて文字列にしてください。",
        ),
        Allow::List { .. } => Outcome::pass(
            "permissions.allow に任意のコマンドを許す設定は見当たりません（実効権限は確認していません）。",
            vec![Evidence::field(SETTINGS, "permissions.allow")],
        ),
    }
}

pub fn grd004(f: &Facts) -> Outcome {
    let remediation = ".github/CODEOWNERS を作り、`* @your-org/maintainers` のように「パターン 担当者」の行を書いてください。承認を必須にするには、ブランチ保護で Code Owners のレビューを必須にしてください。";
    match &f.codeowners {
        Codeowners::AllMissing => Outcome::fail(
            "CODEOWNERS が見つかりません（承認の強制や担当者の実在は確認していません）。",
            vec![Evidence::path(".github/CODEOWNERS")],
            remediation,
        ),
        Codeowners::Unreadable { path, reason } => {
            Outcome::unknown("CODEOWNERS を確認できません", &[unconfirmed(Evidence::path(*path), *reason)], "")
        }
        Codeowners::Read { path, rule_line: None } => Outcome::fail(
            "CODEOWNERS に「パターン 担当者」の形の行がありません。",
            vec![Evidence::path(*path)],
            remediation,
        ),
        Codeowners::Read { path, rule_line: Some(line) } => Outcome::pass(
            "CODEOWNERS に担当者の指定があります（承認の強制や担当者の実在は確認していません）。",
            vec![Evidence::line(*path, *line)],
        ),
    }
}
