//! context: instruction files and Skills (CTX-001..005).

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
