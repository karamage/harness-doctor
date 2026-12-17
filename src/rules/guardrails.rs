//! guardrails: agent settings, secrets, MCP and change ownership (GRD-001..008).

use super::{unconfirmed, Outcome};
use crate::facts::codeowners::owned;
use crate::facts::instructions::InstructionState;
use crate::facts::mcp::Problem;
use crate::facts::settings::{
    Allow, Codeowners, CodexConfig, HookTarget, Hooks, Settings, SettingsObject, CODEX_CONFIG, SETTINGS,
};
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
        Hooks::Parsed { commands, invalid, .. } => (commands, invalid),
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
        Codeowners::Read { path, rule_line: None, .. } => Outcome::fail(
            "CODEOWNERS に「パターン 担当者」の形の行がありません。",
            vec![Evidence::path(*path)],
            remediation,
        ),
        Codeowners::Read { path, rule_line: Some(line), .. } => Outcome::pass(
            "CODEOWNERS に担当者の指定があります（承認の強制や担当者の実在は確認していません）。",
            vec![Evidence::line(*path, *line)],
        ),
    }
}

pub fn grd005(f: &Facts) -> Outcome {
    let mut fails = Vec::new();
    let mut unknowns = Vec::new();
    let mut passes = Vec::new();
    match &f.settings {
        Settings::Missing => {}
        Settings::Object(obj) => {
            fails.extend(obj.bypass.iter().cloned());
            passes.push(Evidence::path(SETTINGS));
        }
        Settings::Unreadable(r) => unknowns.push(unconfirmed(Evidence::path(SETTINGS), *r)),
        Settings::Invalid => unknowns.push(unconfirmed(Evidence::path(SETTINGS), Reason::SyntaxError)),
        Settings::NotObject => unknowns.push(unconfirmed(Evidence::path(SETTINGS), Reason::InvalidStructure)),
    }
    match &f.codex {
        CodexConfig::Missing => {}
        CodexConfig::Table(_) => {
            fails.extend(f.codex.full_access());
            passes.push(Evidence::path(CODEX_CONFIG));
        }
        CodexConfig::Unreadable(r) => unknowns.push(unconfirmed(Evidence::path(CODEX_CONFIG), *r)),
        CodexConfig::Invalid => unknowns.push(unconfirmed(Evidence::path(CODEX_CONFIG), Reason::SyntaxError)),
    }
    if !fails.is_empty() {
        return Outcome::fail(
            "リポジトリの共有設定が、エージェントの権限確認かサンドボックスを無効にしています（permissions.defaultMode: bypassPermissions、--dangerously-skip-permissions、sandbox_mode = \"danger-full-access\" など）。Claude Code は v2.1.257 以降、プロジェクト設定の bypassPermissions を無視しますが、古い版と他のツールでは効きます。",
            fails,
            "共有設定からは外し、必要な人だけが使い捨ての環境で個人設定やコマンドラインから指定してください。代わりに permissions.allow と deny で、通常の作業に要るコマンドだけを許可してください。",
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown("エージェントの権限設定を確認できません", &unknowns, "");
    }
    if passes.is_empty() {
        return Outcome::na(
            "エージェントの共有設定（.claude/settings.json、.codex/config.toml）がないため対象外です。",
        );
    }
    Outcome::pass("共有設定は権限確認とサンドボックスを無効にしていません。", passes)
}

pub fn grd006(f: &Facts) -> Outcome {
    let s = &f.secrets;
    if !s.findings.is_empty() {
        return Outcome::fail(
            "ハーネスの設定・指示書・CI に、APIキーやトークン、秘密鍵と思われる値が平文で書かれています（値は表示しません）。",
            s.findings.clone(),
            "その値をすぐに失効・再発行し、ファイルからは削除してください。設定では `${API_KEY}` のような環境変数の参照に、CI では `${{ secrets.NAME }}` に置き換えます。Git の履歴に残った値も漏えいしたものとして扱ってください。",
        );
    }
    if !s.unconfirmed.is_empty() {
        return Outcome::unknown("平文のシークレットがないことを確認できません", &s.unconfirmed, "");
    }
    if s.scanned == 0 {
        return Outcome::na("検査するハーネスの入力（指示書・設定・Skills・CI）がないため対象外です。");
    }
    Outcome::pass(
        "ハーネスの入力に、既知の形式のシークレットは見つかりません（すべての秘密を検出できるわけではありません）。",
        Vec::new(),
    )
}

pub fn grd007(f: &Facts) -> Outcome {
    let m = &f.mcp;
    if !m.problems.is_empty() {
        let mut kinds: Vec<Problem> = m.problems.iter().map(|(p, _)| *p).collect();
        kinds.sort();
        kinds.dedup();
        let list = kinds.iter().map(|k| k.describe()).collect::<Vec<_>>().join("、");
        return Outcome::fail(
            format!("MCP サーバーの定義に問題があります: {list}。"),
            m.problems.iter().map(|(_, e)| e.clone()).collect(),
            "各サーバーに command（stdio）か https の url を書き、SSE は Streamable HTTP（\"type\": \"http\"）に、アーカイブ済みの参照サーバーは保守されている後継に置き換えてください。Claude Code のプロジェクト用設定はルートの .mcp.json に置きます。",
        );
    }
    if !m.unconfirmed.is_empty() {
        return Outcome::unknown("MCP サーバーの定義を確認できません", &m.unconfirmed, "");
    }
    if m.files.is_empty() {
        return Outcome::na("MCP の設定（.mcp.json、.cursor/mcp.json、.vscode/mcp.json、.codex/config.toml の mcp_servers）がないため対象外です。");
    }
    Outcome::pass(
        format!("MCP サーバー {} 件の定義に問題は見つかりません（サーバーは起動していません）。", m.servers),
        m.files.iter().map(|p| Evidence::path(*p)).collect(),
    )
}

/// Files that steer or grade the agent: CI workflows, instruction files and agent settings.
fn protected_paths(f: &Facts) -> Vec<String> {
    let mut out: Vec<String> = f.ci.workflows.iter().map(|w| w.path.clone()).collect();
    for doc in &f.instructions {
        if doc.state != InstructionState::Missing {
            out.push(doc.path.to_string());
        }
    }
    if f.settings != Settings::Missing {
        out.push(SETTINGS.to_string());
    }
    out
}

pub fn grd008(f: &Facts) -> Outcome {
    let (path, rules) = match &f.codeowners {
        Codeowners::AllMissing => return Outcome::na("CODEOWNERS がないため対象外です（GRD-004 で指摘します）。"),
        Codeowners::Unreadable { path, reason } => {
            return Outcome::unknown(
                "CODEOWNERS の対象範囲を確認できません",
                &[unconfirmed(Evidence::path(*path), *reason)],
                "",
            )
        }
        Codeowners::Read { path, rules, .. } => (*path, rules),
    };
    let targets = protected_paths(f);
    if targets.is_empty() {
        return Outcome::na("守る対象の CI・指示書・エージェント設定がないため対象外です。");
    }
    let unowned: Vec<Evidence> = targets.iter().filter(|p| !owned(rules, p)).map(Evidence::path).collect();
    if !unowned.is_empty() {
        let mut evidence = unowned;
        evidence.push(Evidence::path(path));
        return Outcome::fail(
            "CODEOWNERS が、エージェントの検証基準になる CI ワークフロー・指示書・エージェント設定の一部をカバーしていません。エージェントが自分の合格基準を書き換えても、担当者のレビューが求められません。",
            evidence,
            "CODEOWNERS に `/.github/ @owner`、`/AGENTS.md @owner`、`/CLAUDE.md @owner`、`/.claude/ @owner` のような行を足し、ブランチ保護で Code Owner のレビューを必須にしてください。",
        );
    }
    Outcome::pass(
        "CI ワークフロー・指示書・エージェント設定はすべて CODEOWNERS の担当者がいます（レビューの強制は確認していません）。",
        targets.iter().map(Evidence::path).collect(),
    )
}
