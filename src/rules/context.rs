//! context: instruction files, Skills and rule files (CTX-001..010).

use super::{unconfirmed, Outcome};
use crate::facts::instructions::{InstructionState, RefTarget, SkillState};
use crate::facts::{Facts, Unconfirmed};
use crate::reason::Reason;
use crate::report::Evidence;
use std::collections::BTreeMap;

fn instruction_unknown(path: &str, state: &InstructionState) -> Option<Unconfirmed> {
    match state {
        InstructionState::Unreadable(r) => Some(unconfirmed(Evidence::path(path), *r)),
        InstructionState::BodyUnknown => Some(unconfirmed(Evidence::line(path, 1), Reason::FrontMatterUnclosed)),
        _ => None,
    }
}

pub fn ctx001(f: &Facts) -> Outcome {
    let mut passes = Vec::new();
    let mut unknowns = Vec::new();
    for doc in &f.instructions {
        match &doc.state {
            InstructionState::Read { non_empty: true, .. } => passes.push(Evidence::path(doc.path)),
            state => unknowns.extend(instruction_unknown(doc.path, state)),
        }
    }
    if !passes.is_empty() {
        return Outcome::pass("指示書に本文があります。", passes);
    }
    if !unknowns.is_empty() {
        return Outcome::unknown("指示書の本文を確認できません", &unknowns, "");
    }
    let all_missing = f.instructions.iter().all(|d| d.state == InstructionState::Missing);
    let (message, evidence) = if all_missing {
        (
            "AIへの指示書（AGENTS.md / CLAUDE.md）がありません。",
            f.instructions.iter().map(|d| Evidence::path(d.path)).collect(),
        )
    } else {
        (
            "指示書の本文が空です。",
            f.instructions
                .iter()
                .filter(|d| d.state != InstructionState::Missing)
                .map(|d| Evidence::path(d.path))
                .collect(),
        )
    };
    Outcome::fail(
        message,
        evidence,
        "ルートに AGENTS.md（Claude Code だけなら CLAUDE.md）を作り、ビルドとテストの実行方法、ディレクトリ構成、守るべき規約を書いてください。",
    )
}

pub fn ctx002(f: &Facts) -> Outcome {
    let mut fails = Vec::new();
    let mut escapes = false;
    let mut unknowns = Vec::new();
    let mut passes = Vec::new();
    for doc in &f.instructions {
        match &doc.state {
            InstructionState::Read { references, .. } => {
                for r in references {
                    let ev = Evidence::at(doc.path, Some(r.line), Some("reference".into()));
                    match r.target {
                        RefTarget::Regular => passes.push(ev),
                        RefTarget::Missing | RefTarget::NotRegular => fails.push(ev),
                        RefTarget::Escapes => {
                            escapes = true;
                            fails.push(ev);
                        }
                        RefTarget::Unconfirmed(reason) => unknowns.push(unconfirmed(ev, reason)),
                    }
                }
            }
            state => unknowns.extend(instruction_unknown(doc.path, state)),
        }
    }
    if !fails.is_empty() {
        let message = if escapes {
            "指示書の @参照 に、存在しないファイルか、ルート外・絶対パスを指すものがあります。"
        } else {
            "指示書の @参照 先に、存在しないファイル（または通常ファイルでないもの）があります。"
        };
        return Outcome::fail(
            message,
            fails,
            "根拠の行の @参照 を、リポジトリ内に実在するファイルへの相対パス（例: @docs/architecture.md）に直すか、参照先のファイルを作成してください。ルート外や絶対パスは参照しないでください。",
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown("指示書の @参照 先を確認できません", &unknowns, "");
    }
    if passes.is_empty() {
        return Outcome::na("指示書に @参照 がないため対象外です。");
    }
    Outcome::pass("指示書の @参照 先はすべて通常ファイルとして存在します。", passes)
}

pub fn ctx003(f: &Facts) -> Outcome {
    let mut fails = Vec::new();
    let mut unknowns = f.skills.unconfirmed.clone();
    let mut passes = Vec::new();
    for skill in &f.skills.skills {
        match &skill.state {
            SkillState::Unreadable(r) => unknowns.push(unconfirmed(Evidence::path(&skill.path), *r)),
            SkillState::Checked { problems, name_line, .. } => {
                if problems.is_empty() {
                    passes.push(Evidence::at(&skill.path, *name_line, Some("name".into())));
                } else {
                    fails.extend(problems.iter().cloned());
                }
            }
        }
    }
    if !fails.is_empty() {
        return Outcome::fail(
            "YAML front matter に空でない name と description がない SKILL.md があります。",
            fails,
            "各 SKILL.md の先頭を `---` で囲んだYAML front matterにし、空でない文字列の name と、いつ使うSkillかが分かる description を書いてください。",
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown("Skillsの定義を確認できません", &unknowns, "");
    }
    if passes.is_empty() {
        return Outcome::na("Skills（.claude/skills/*/SKILL.md、.agents/skills/*/SKILL.md）がないため対象外です。");
    }
    Outcome::pass("すべての SKILL.md に name と description があります。", passes)
}

pub fn ctx004(f: &Facts) -> Outcome {
    let skills = &f.skills.skills;
    if skills.len() + f.skills.unconfirmed.len() < 2 {
        return Outcome::na("Skillが2件未満のため対象外です。");
    }
    let mut by_name: BTreeMap<&str, Vec<Evidence>> = BTreeMap::new();
    let mut unknowns = f.skills.unconfirmed.clone();
    for skill in skills {
        match &skill.state {
            SkillState::Checked { name: Some(name), name_line, .. } => by_name
                .entry(name.as_str())
                .or_default()
                .push(Evidence::at(&skill.path, *name_line, Some("name".into()))),
            SkillState::Checked { name: None, .. } => {
                unknowns.push(unconfirmed(Evidence::field(&skill.path, "name"), Reason::UnknownName))
            }
            SkillState::Unreadable(r) => unknowns.push(unconfirmed(Evidence::path(&skill.path), *r)),
        }
    }
    let duplicates: Vec<Evidence> = by_name.values().filter(|v| v.len() > 1).flatten().cloned().collect();
    if !duplicates.is_empty() {
        return Outcome::fail(
            "同じ name のSkillが複数あります。",
            duplicates,
            "重複している SKILL.md のどちらかの name を、役割が分かる一意な名前に変えてください。同名だとどちらが呼ばれるか分かりません。",
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown("Skill名の重複を判断できません", &unknowns, "");
    }
    let evidence = by_name.into_values().flatten().collect();
    Outcome::pass("Skillの name に重複はありません。", evidence)
}

pub fn ctx005(f: &Facts) -> Outcome {
    let mut bodies = Vec::new();
    let mut unknowns = Vec::new();
    for doc in &f.instructions {
        match &doc.state {
            InstructionState::Missing | InstructionState::Read { non_empty: false, .. } => {
                return Outcome::na("指示書が片方だけか、本文が空のため対象外です。");
            }
            InstructionState::Alias(target) => {
                return Outcome::pass(
                    format!("{} は {target} へのシンボリックリンクで、内容を二重に管理していません。", doc.path),
                    vec![Evidence::path(doc.path), Evidence::path(*target)],
                );
            }
            InstructionState::Read { normalized, .. } => bodies.push((doc.path, normalized)),
            state => unknowns.extend(instruction_unknown(doc.path, state)),
        }
    }
    if !unknowns.is_empty() {
        return Outcome::unknown("指示書どうしを比較できません", &unknowns, "");
    }
    let evidence = bodies.iter().map(|(p, _)| Evidence::path(*p)).collect();
    if bodies.windows(2).all(|w| w[0].1 == w[1].1) {
        return Outcome::fail(
            "AGENTS.md と CLAUDE.md が実質的に同じ内容です。",
            evidence,
            "どちらかを正本にし、もう片方は `@AGENTS.md` のような参照と固有の差分だけにして、二重管理による食い違いを防いでください。",
        );
    }
    Outcome::pass("AGENTS.md と CLAUDE.md は同一の複製ではありません（意味の矛盾は判定していません）。", evidence)
}

/// Instruction files that exist, with their read state.
fn present(f: &Facts) -> impl Iterator<Item = &crate::facts::instructions::Instruction> {
    f.instructions.iter().filter(|d| d.state != InstructionState::Missing)
}

pub fn ctx006(f: &Facts) -> Outcome {
    let find = |p: &str| f.instructions.iter().find(|d| d.path == p);
    let (Some(agents), Some(claude)) = (find("AGENTS.md"), find("CLAUDE.md")) else {
        return Outcome::na("AGENTS.md と CLAUDE.md が両方あるときだけの検査です。");
    };
    if agents.state == InstructionState::Missing || claude.state == InstructionState::Missing {
        return Outcome::na(
            "AGENTS.md と CLAUDE.md の片方しかないため対象外です（CLAUDE.md がなければ Claude Code は AGENTS.md を直接読みます）。",
        );
    }
    for (doc, other) in [(claude, agents), (agents, claude)] {
        if let InstructionState::Alias(_) = doc.state {
            return Outcome::pass(
                format!(
                    "{} は {} へのシンボリックリンクで、Claude Code にも同じ指示が届きます。",
                    doc.path, other.path
                ),
                vec![Evidence::path(doc.path)],
            );
        }
    }
    if let Some(u) = instruction_unknown(claude.path, &claude.state) {
        return Outcome::unknown("CLAUDE.md が AGENTS.md を読み込んでいるかを確認できません", &[u], "");
    }
    let InstructionState::Read { inert_agents_imports, normalized, references, .. } = &claude.state else {
        return Outcome::unknown("CLAUDE.md を確認できません", &[], "");
    };
    if claude.imports_agents() {
        let lines = references
            .iter()
            .filter(|r| r.normalized.as_deref() == Some("AGENTS.md"))
            .map(|r| Evidence::line("CLAUDE.md", r.line));
        return Outcome::pass("CLAUDE.md が @AGENTS.md で AGENTS.md を読み込んでいます。", lines.collect());
    }
    if let InstructionState::Read { normalized: agents_lines, .. } = &agents.state {
        if agents_lines == normalized {
            return Outcome::pass(
                "CLAUDE.md は AGENTS.md と同じ内容のため、Claude Code にも同じ指示が届きます（二重管理は CTX-005 で指摘します）。",
                vec![Evidence::path("CLAUDE.md")],
            );
        }
    }
    let remediation = "CLAUDE.md の先頭に、バッククォートやコードフェンスで囲まない `@AGENTS.md` だけの行を置き、Claude Code 固有の指示はその下に書いてください。";
    if !inert_agents_imports.is_empty() {
        return Outcome::fail(
            "CLAUDE.md の @AGENTS.md がバッククォートかコードフェンスの中にあるため、読み込まれません。CLAUDE.md があると Claude Code は AGENTS.md を自動では読まないので、AGENTS.md の指示は Claude Code に届いていません。",
            inert_agents_imports.iter().map(|l| Evidence::line("CLAUDE.md", *l)).collect(),
            remediation,
        );
    }
    Outcome::fail(
        "CLAUDE.md が AGENTS.md を読み込んでいません。CLAUDE.md があると Claude Code は AGENTS.md を自動では読まないため、AGENTS.md だけにある指示は Claude Code に届きません。",
        vec![Evidence::path("AGENTS.md"), Evidence::path("CLAUDE.md")],
        remediation,
    )
}

/// Codex CLI's default `project_doc_max_bytes`: project instructions beyond it are truncated.
pub const INSTRUCTION_BUDGET: usize = 32 * 1024;

pub fn ctx007(f: &Facts) -> Outcome {
    let mut fails = Vec::new();
    let mut unknowns = Vec::new();
    let mut passes = Vec::new();
    for doc in present(f) {
        match (&doc.state, doc.bytes) {
            (_, Some(bytes)) if bytes > INSTRUCTION_BUDGET => fails.push(Evidence::path(doc.path)),
            (_, Some(_)) => passes.push(Evidence::path(doc.path)),
            (InstructionState::Alias(_), _) => {}
            (InstructionState::Unreadable(Reason::TooLarge), None) => fails.push(Evidence::path(doc.path)),
            (InstructionState::Unreadable(r), None) => unknowns.push(unconfirmed(Evidence::path(doc.path), *r)),
            (_, None) => unknowns.push(unconfirmed(Evidence::path(doc.path), Reason::Io)),
        }
    }
    if !fails.is_empty() {
        return Outcome::fail(
            "32 KiB を超える指示書があります。Codex CLI は既定でこれを超えた部分を読み捨て、ほかのエージェントでも毎ターンのコンテキストを圧迫します。",
            fails,
            "指示書は索引に絞り（目安は200行以内）、詳しい手順は docs/ や Skills、パス別のルールファイル（.claude/rules/ など）に分けて @参照 してください。",
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown("指示書のサイズを確認できません", &unknowns, "");
    }
    if passes.is_empty() {
        return Outcome::na("指示書がないため対象外です。");
    }
    Outcome::pass("指示書はすべて 32 KiB 以内です。", passes)
}

pub fn ctx008(f: &Facts) -> Outcome {
    use crate::facts::links::LinkTarget;
    let links = &f.links;
    let mut fails = Vec::new();
    let mut unknowns = links.unreadable.clone();
    let mut passes = Vec::new();
    for link in &links.links {
        match link.target {
            LinkTarget::Present => passes.push(link.evidence.clone()),
            LinkTarget::Missing => fails.push(link.evidence.clone()),
            LinkTarget::Unconfirmed(reason) => unknowns.push(unconfirmed(link.evidence.clone(), reason)),
        }
    }
    if !fails.is_empty() {
        return Outcome::fail(
            "指示書か SKILL.md の相対リンクに、存在しないファイルを指すものがあります。",
            fails,
            "根拠の行のリンク先を実在するパスに直すか、リンク先のファイルを作成してください。移動したファイルへのリンクが残っていると、エージェントは古い前提で作業します。",
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown("指示書のリンク先を確認できません", &unknowns, "");
    }
    if passes.is_empty() {
        return Outcome::na("指示書と SKILL.md にリポジトリ内への相対リンクがないため対象外です。");
    }
    Outcome::pass("指示書と SKILL.md の相対リンク先はすべて存在します。", passes)
}

pub fn ctx009(f: &Facts) -> Outcome {
    let rf = &f.rule_files;
    if !rf.problems.is_empty() {
        return Outcome::fail(
            "front matter が閉じていないか、YAML として読めないか、スコープ指定（paths・applyTo・alwaysApply）の型が違うルールファイルがあります。ツールはこのルールを読み飛ばすか、常時適用してしまいます。",
            rf.problems.clone(),
            "front matter を `---` だけの行で閉じ、.claude/rules の paths と .github/instructions の applyTo は引用符で囲んだグロブ文字列（またはその配列）に、.cursor/rules の alwaysApply は true か false にしてください。`*` で始まるグロブは引用符で囲まないとYAMLのエイリアスと解釈されます。",
        );
    }
    if !rf.unconfirmed.is_empty() {
        return Outcome::unknown("ルールファイルを確認できません", &rf.unconfirmed, "");
    }
    if rf.checked.is_empty() {
        return Outcome::na(
            "パス別のルールファイル（.claude/rules、.cursor/rules、.github/instructions）がないため対象外です。",
        );
    }
    Outcome::pass(
        "ルールファイルの front matter はすべて読めて、スコープ指定の型も正しいです。",
        rf.checked.iter().map(Evidence::path).collect(),
    )
}

pub fn ctx010(f: &Facts) -> Outcome {
    use crate::facts::command::is_doc_verification;
    let mut passes = Vec::new();
    let mut unknowns = Vec::new();
    let mut read = Vec::new();
    for doc in present(f) {
        match &doc.state {
            InstructionState::Read { commands, .. } => {
                read.push(Evidence::path(doc.path));
                passes.extend(
                    commands
                        .iter()
                        .filter(|c| is_doc_verification(&c.tokens))
                        .map(|c| Evidence::line(doc.path, c.line)),
                );
            }
            state => unknowns.extend(instruction_unknown(doc.path, state)),
        }
    }
    if !passes.is_empty() {
        return Outcome::pass(
            "指示書にテストか検証のコマンドが書かれています（実行して成功するかは確認していません）。",
            passes,
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown("指示書の検証コマンドを確認できません", &unknowns, "");
    }
    if read.is_empty() {
        return Outcome::na("指示書がないため対象外です（CTX-001 で指摘します）。");
    }
    Outcome::fail(
        "指示書にテストや検証のコマンドが見つかりません。エージェントは自分の変更を確かめる方法を推測するしかありません。",
        read,
        "AGENTS.md に、変更後に必ず通すコマンドを1行ずつコードで書いてください（例: `npm test`、`cargo test --locked`、`make check`、`pytest`）。行頭に書くか、バッククォートで囲めば認識します。",
    )
}
