//! environment: manifests, locks, package manager, setup instructions (ENV-001..004).

use super::{unconfirmed, Outcome};
use crate::facts::command::NODE_RUNNERS;
use crate::facts::environment::{JsonManifest, SetupState, TomlManifest};
use crate::facts::{Facts, Unconfirmed};
use crate::reason::Reason;
use crate::report::Evidence;
use crate::scan::Entry;

pub fn env001(f: &Facts) -> Outcome {
    let env = &f.environment;
    if !env.has_node() && !env.has_rust() {
        let mut out = Outcome::unknown(
            "対応するルートマニフェスト（package.json / Cargo.toml）が見つかりません。初版が未対応の技術を使っている可能性があります",
            &[],
            "Node.js なら package.json、Rust なら Cargo.toml をルートに置いてください。ほかの言語のリポジトリでは、この結果は初版の対応範囲外を示すだけです。",
        );
        out.evidence = vec![Evidence::path("Cargo.toml"), Evidence::path("package.json")];
        return out;
    }
    let mut fails = Vec::new();
    let mut unknowns = Vec::new();
    let mut passes = Vec::new();
    match &env.package_json {
        JsonManifest::Missing => {}
        JsonManifest::Object(_) => passes.push(Evidence::path("package.json")),
        JsonManifest::Invalid | JsonManifest::NotObject => fails.push(Evidence::path("package.json")),
        JsonManifest::Unreadable(r) => unknowns.push(unconfirmed(Evidence::path("package.json"), *r)),
    }
    match &env.cargo_toml {
        TomlManifest::Missing => {}
        TomlManifest::Table(_) => passes.push(Evidence::path("Cargo.toml")),
        TomlManifest::Invalid => fails.push(Evidence::path("Cargo.toml")),
        TomlManifest::Unreadable(r) => unknowns.push(unconfirmed(Evidence::path("Cargo.toml"), *r)),
    }
    if !fails.is_empty() {
        return Outcome::fail(
            "ルートマニフェストの構文が不正か、トップレベルがオブジェクト／テーブルではありません。",
            fails,
            "根拠のマニフェストを正しいJSON（トップレベルはオブジェクト）またはTOMLに直してください。`npm pkg get name` や `cargo metadata --no-deps` が通れば読めています。",
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown("ルートマニフェストを確認できません", &unknowns, "");
    }
    Outcome::pass("ルートマニフェストの構文は正しく読めます。", passes)
}

pub fn env002(f: &Facts) -> Outcome {
    let env = &f.environment;
    if !env.has_node() && !env.has_rust() {
        return Outcome::na("Node.js / Rust のルートマニフェストがないため対象外です。");
    }
    let mut fails = Vec::new();
    let mut unknowns = Vec::new();
    let mut passes = Vec::new();
    let mut missing_langs = Vec::new();
    if env.has_node() {
        let found: Vec<&str> =
            env.node_locks.iter().filter(|(_, _, e)| *e == Entry::File).map(|(n, _, _)| *n).collect();
        if !found.is_empty() {
            passes.extend(found.iter().map(|n| Evidence::path(*n)));
        } else {
            let unsure: Vec<Unconfirmed> = env
                .node_locks
                .iter()
                .filter_map(|(n, _, e)| match e {
                    Entry::Unconfirmed(r) => Some(unconfirmed(Evidence::path(*n), *r)),
                    _ => None,
                })
                .collect();
            if unsure.is_empty() {
                fails.push(Evidence::path("package.json"));
                missing_langs.push("Node.js");
            } else {
                unknowns.extend(unsure);
            }
        }
    }
    if env.has_rust() {
        match env.cargo_lock {
            Entry::File => passes.push(Evidence::path("Cargo.lock")),
            Entry::Unconfirmed(r) => unknowns.push(unconfirmed(Evidence::path("Cargo.lock"), r)),
            Entry::Missing | Entry::Dir | Entry::Other => {
                fails.push(Evidence::path("Cargo.lock"));
                missing_langs.push("Rust");
            }
        }
    }
    if !fails.is_empty() {
        return Outcome::fail(
            format!("{} のロックファイルがありません。", missing_langs.join(" と ")),
            fails,
            "依存の版を固定するロックファイルを生成してコミットしてください（Node.js は `npm install` などで package-lock.json / pnpm-lock.yaml / yarn.lock / bun.lock、Rust は `cargo generate-lockfile` で Cargo.lock）。ロックファイルを配布しない方針のライブラリでは、その方針と照らして判断してください。",
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown("ロックファイルを確認できません", &unknowns, "");
    }
    Outcome::pass("検出した言語のロックファイルがあります。", passes)
}

pub fn env003(f: &Facts) -> Outcome {
    let env = &f.environment;
    if !env.has_node() {
        return Outcome::na("Node.js のルートマニフェストがないため対象外です。");
    }
    let present: Vec<(&str, &str)> =
        env.node_locks.iter().filter(|(_, _, e)| *e == Entry::File).map(|(n, r, _)| (*n, *r)).collect();
    let mut unknowns: Vec<Unconfirmed> = env
        .node_locks
        .iter()
        .filter_map(|(n, _, e)| match e {
            Entry::Unconfirmed(r) => Some(unconfirmed(Evidence::path(*n), *r)),
            _ => None,
        })
        .collect();
    if present.is_empty() && unknowns.is_empty() {
        return Outcome::na("Node.js のロックファイルがないため対象外です。");
    }
    let mut runners: Vec<&str> = present.iter().map(|(_, r)| *r).collect();
    runners.dedup();
    let lock_evidence: Vec<Evidence> = present.iter().map(|(n, _)| Evidence::path(*n)).collect();
    let remediation = "使うパッケージマネージャを1つに決めてほかのロックファイルを削除し、package.json の packageManager（例: \"pnpm@9.12.0\"）をそれに合わせてください。";
    if runners.len() > 1 {
        return Outcome::fail(
            "異なるパッケージマネージャのロックファイルが併存しています。",
            lock_evidence,
            remediation,
        );
    }

    // The declared manager, if any.
    let declared: Result<Option<&str>, Unconfirmed> = match &env.package_json {
        JsonManifest::Object(map) => match map.get("packageManager") {
            None => Ok(None),
            Some(serde_json::Value::String(s)) => {
                let name = s.split('@').next().unwrap_or("").trim();
                match NODE_RUNNERS.iter().find(|r| **r == name) {
                    Some(r) => Ok(Some(*r)),
                    None => {
                        Err(unconfirmed(Evidence::field("package.json", "packageManager"), Reason::UnsupportedValue))
                    }
                }
            }
            Some(_) => Err(unconfirmed(Evidence::field("package.json", "packageManager"), Reason::UnsupportedValue)),
        },
        JsonManifest::Invalid => Err(unconfirmed(Evidence::path("package.json"), Reason::SyntaxError)),
        JsonManifest::NotObject => Err(unconfirmed(Evidence::path("package.json"), Reason::InvalidStructure)),
        JsonManifest::Unreadable(r) => Err(unconfirmed(Evidence::path("package.json"), *r)),
        JsonManifest::Missing => Ok(None),
    };
    let has_declaration = matches!(declared, Ok(Some(_)));
    match declared {
        Ok(Some(name)) if runners.first().is_some_and(|r| *r != name) => {
            let mut evidence = lock_evidence;
            evidence.push(Evidence::field("package.json", "packageManager"));
            return Outcome::fail(
                "package.json の packageManager とロックファイルの種類が一致しません。",
                evidence,
                remediation,
            );
        }
        Ok(_) => {}
        Err(u) => unknowns.push(u),
    }
    if !unknowns.is_empty() {
        return Outcome::unknown(
            "パッケージマネージャの一貫性を確認できません",
            &unknowns,
            "packageManager は \"npm@10.0.0\" のように npm / pnpm / yarn / bun の名前と版で書き、ロックファイルは通常ファイルとして置いてください。",
        );
    }
    let mut evidence = lock_evidence;
    if has_declaration {
        evidence.push(Evidence::field("package.json", "packageManager"));
    }
    Outcome::pass("ロックファイルは1種類のパッケージマネージャにそろっています。", evidence)
}

pub fn env004(f: &Facts) -> Outcome {
    let env = &f.environment;
    let mut langs: Vec<(&str, bool)> = Vec::new();
    if env.has_node() {
        langs.push(("Node.js", true));
    }
    if env.has_rust() {
        langs.push(("Rust", false));
    }
    if langs.is_empty() {
        return Outcome::na("対応する言語（Node.js / Rust）を検出しなかったため対象外です。");
    }
    let unreadable: Vec<Unconfirmed> = env
        .setup_docs
        .iter()
        .filter_map(|d| match d.state {
            SetupState::Unreadable(r) => Some(unconfirmed(Evidence::path(d.path), r)),
            _ => None,
        })
        .collect();
    let mut passes = Vec::new();
    let mut missing = Vec::new();
    for (lang, is_node) in &langs {
        let found: Vec<Evidence> = env
            .setup_docs
            .iter()
            .flat_map(|d| match &d.state {
                SetupState::Read { node_lines, rust_lines } => {
                    let lines = if *is_node { node_lines } else { rust_lines };
                    lines.iter().map(|l| Evidence::line(d.path, *l)).collect::<Vec<_>>()
                }
                _ => Vec::new(),
            })
            .collect();
        if found.is_empty() {
            missing.push(*lang);
        } else {
            passes.extend(found);
        }
    }
    if missing.is_empty() {
        return Outcome::pass("検出した言語のセットアップ手順が README または指示書にあります。", passes);
    }
    if !unreadable.is_empty() {
        return Outcome::unknown(
            &format!("{} のセットアップ手順を確認できません", missing.join(" と ")),
            &unreadable,
            "",
        );
    }
    Outcome::fail(
        format!(
            "README と指示書に {} のセットアップ手順が見つかりません。認識するのは行頭の `npm ci`・`<npm|pnpm|yarn|bun> install`・`cargo build`・`cargo fetch` です。",
            missing.join(" と ")
        ),
        vec![Evidence::path("README.md")],
        "README.md か AGENTS.md に、行頭から書いたセットアップコマンド（Node.js は `npm ci` や `pnpm install`、Rust は `cargo build`）を追記してください。AIが最初に環境を再現する手掛かりになります。",
    )
}
