//! environment: manifests, locks, package manager, setup and documented commands (ENV-001..007).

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

use crate::facts::environment::{Makefile, Pin};
use crate::facts::instructions::InstructionState;

const SCOPE_FLAGS: [&str; 12] = [
    "-w",
    "--workspace",
    "--workspaces",
    "--filter",
    "-F",
    "-C",
    "--prefix",
    "--dir",
    "-r",
    "--recursive",
    "--cwd",
    "--if-present",
];

fn scoped(tokens: &[&str]) -> bool {
    tokens.iter().any(|t| {
        SCOPE_FLAGS.contains(t)
            || ["--workspace=", "--filter=", "--prefix=", "--dir=", "--cwd="].iter().any(|p| t.starts_with(p))
    })
}

fn is_name(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('-') && s.chars().all(|c| c.is_ascii_alphanumeric() || ":._-/".contains(c))
}

/// `npm run build`, `pnpm run lint`, `yarn test`: a script the root package.json must define.
fn script_reference<'a>(t: &[&'a str]) -> Option<&'a str> {
    if scoped(t) {
        return None;
    }
    match t {
        [pm, "run" | "run-script", name, ..] if NODE_RUNNERS.contains(pm) && is_name(name) => Some(name),
        [pm, "test", ..] if matches!(*pm, "npm" | "pnpm" | "yarn") => Some("test"),
        _ => None,
    }
}

/// `make test`: a target the root Makefile must define. `make -C dir x` and `make -f x` are skipped.
fn make_reference<'a>(t: &[&'a str]) -> Option<&'a str> {
    let ["make", rest @ ..] = t else { return None };
    if rest.iter().any(|a| {
        matches!(*a, "-C" | "-f" | "--directory" | "--file" | "--makefile")
            || a.starts_with("--directory=")
            || a.starts_with("--file=")
    }) {
        return None;
    }
    rest.iter().copied().find(|a| !a.starts_with('-') && !a.contains('=')).filter(|a| is_name(a))
}

fn manifest_reason(m: &JsonManifest) -> Option<Reason> {
    match m {
        JsonManifest::Invalid => Some(Reason::SyntaxError),
        JsonManifest::NotObject => Some(Reason::InvalidStructure),
        JsonManifest::Unreadable(r) => Some(*r),
        JsonManifest::Missing | JsonManifest::Object(_) => None,
    }
}

fn instruction_unreadable(f: &Facts) -> Vec<Unconfirmed> {
    f.instructions
        .iter()
        .filter_map(|d| match d.state {
            InstructionState::Unreadable(r) => Some(unconfirmed(Evidence::path(d.path), r)),
            InstructionState::BodyUnknown => Some(unconfirmed(Evidence::line(d.path, 1), Reason::FrontMatterUnclosed)),
            _ => None,
        })
        .collect()
}

/// Commands of every readable instruction file, as (path, line, tokens). With
/// `standalone_only`, code spans quoted inside a sentence are left out.
fn instruction_commands(f: &Facts, standalone_only: bool) -> Vec<(&'static str, usize, Vec<&str>)> {
    f.instructions
        .iter()
        .flat_map(|d| match &d.state {
            InstructionState::Read { commands, .. } => commands
                .iter()
                .filter(|c| c.standalone || !standalone_only)
                .map(|c| (d.path, c.line, c.tokens.iter().map(String::as_str).collect()))
                .collect(),
            _ => Vec::new(),
        })
        .collect()
}

pub fn env005(f: &Facts) -> Outcome {
    let env = &f.environment;
    let scripts = env.scripts();
    let mut fails = Vec::new();
    let mut unknowns = instruction_unreadable(f);
    let mut passes = Vec::new();
    for (path, line, tokens) in instruction_commands(f, false) {
        let ev = Evidence::line(path, line);
        if let Some(name) = script_reference(&tokens).filter(|_| env.has_node()) {
            match (&scripts, manifest_reason(&env.package_json)) {
                (Some(set), _) if set.contains(name) => passes.push(ev.clone()),
                (Some(_), _) => fails.push(ev.clone()),
                (None, Some(reason)) => unknowns.push(unconfirmed(ev.clone(), reason)),
                (None, None) => {}
            }
        }
        if let Some(target) = make_reference(&tokens) {
            match &env.makefile {
                Makefile::Missing => {}
                Makefile::Unreadable { reason, .. } => unknowns.push(unconfirmed(ev, *reason)),
                Makefile::Read { targets, .. } if targets.contains(target) => passes.push(ev),
                Makefile::Read { complete: true, .. } => fails.push(ev),
                Makefile::Read { complete: false, .. } => unknowns.push(unconfirmed(ev, Reason::MakefileIncomplete)),
            }
        }
    }
    if !fails.is_empty() {
        return Outcome::fail(
            "指示書が、ルートの package.json の scripts や Makefile に存在しないスクリプト・ターゲットを実行するよう書いています。",
            fails,
            "根拠の行のコマンドを実在するスクリプト名・ターゲット名に直すか、package.json の scripts / Makefile に追加してください。古いコマンドが残っていると、エージェントは失敗するコマンドを繰り返します。",
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown("指示書のコマンドの参照先を確認できません", &unknowns, "");
    }
    if passes.is_empty() {
        return Outcome::na("指示書に `npm run <script>` や `make <target>` の形のコマンドがないため対象外です。");
    }
    Outcome::pass("指示書のスクリプト・ターゲット参照はすべてルートに定義されています。", passes)
}

/// The package manager a documented install command uses, if it is one.
fn install_runner<'a>(t: &[&'a str]) -> Option<&'a str> {
    if t.iter().any(|a| matches!(*a, "-g" | "--global")) || scoped(t) {
        return None;
    }
    match t {
        ["yarn"] => Some("yarn"),
        [pm, "install" | "i", rest @ ..] if NODE_RUNNERS.contains(pm) && rest.iter().all(|a| a.starts_with('-')) => {
            Some(pm)
        }
        [pm, "ci", ..] if NODE_RUNNERS.contains(pm) => Some(pm),
        _ => None,
    }
}

pub fn env006(f: &Facts) -> Outcome {
    let env = &f.environment;
    if !env.has_node() {
        return Outcome::na("Node.js のルートマニフェストがないため対象外です。");
    }
    let Some((lock, expected)) = env.lock_runner() else {
        return Outcome::na(
            "ロックファイルからパッケージマネージャを1つに特定できないため対象外です（併存は ENV-003 で指摘します）。",
        );
    };
    let mut fails = Vec::new();
    let mut passes = Vec::new();
    // A command quoted inside a sentence is often what not to do ("`npm install` will fail").
    for (path, line, tokens) in instruction_commands(f, true) {
        if let Some(pm) = install_runner(&tokens) {
            let ev = Evidence::line(path, line);
            if pm == expected {
                passes.push(ev);
            } else {
                fails.push(ev);
            }
        }
    }
    if !fails.is_empty() {
        fails.push(Evidence::path(lock));
        return Outcome::fail(
            format!("指示書のインストール手順が、ロックファイル（{expected}）と違うパッケージマネージャを使っています。エージェントがそのまま実行すると、別のロックファイルが生まれて依存がずれます。"),
            fails,
            format!("根拠の行のインストールコマンドを `{expected}` のものに直してください（例: `{expected} install`）。"),
        );
    }
    let unknowns = instruction_unreadable(f);
    if !unknowns.is_empty() {
        return Outcome::unknown("指示書のインストール手順を確認できません", &unknowns, "");
    }
    if passes.is_empty() {
        return Outcome::na("指示書に依存のインストールコマンドがないため対象外です。");
    }
    passes.push(Evidence::path(lock));
    Outcome::pass("指示書のインストール手順はロックファイルと同じパッケージマネージャを使っています。", passes)
}

pub fn env007(f: &Facts) -> Outcome {
    let env = &f.environment;
    let mut langs = Vec::new();
    if env.has_node() {
        langs.push(("Node.js", "package.json", &env.node_pin));
    }
    if env.has_rust() {
        langs.push(("Rust", "Cargo.toml", &env.rust_pin));
    }
    if langs.is_empty() {
        return Outcome::na("対応する言語（Node.js / Rust）を検出しなかったため対象外です。");
    }
    let mut passes = Vec::new();
    let mut unknowns = Vec::new();
    let mut missing = Vec::new();
    let mut fails = Vec::new();
    for (lang, manifest, pin) in langs {
        match pin {
            Pin::Found(ev) => passes.extend(ev.iter().cloned()),
            Pin::Unconfirmed(u) => unknowns.extend(u.iter().cloned()),
            Pin::Missing => {
                missing.push(lang);
                fails.push(Evidence::path(manifest));
            }
        }
    }
    if !missing.is_empty() {
        return Outcome::fail(
            format!("{} の実行環境の版がリポジトリで固定されていません。", missing.join(" と ")),
            fails,
            "Node.js は .nvmrc か .node-version、または package.json の engines.node を、Rust は rust-toolchain.toml か Cargo.toml の rust-version を置いてください。エージェントの環境と CI の版が食い違う原因を減らせます。",
        );
    }
    if !unknowns.is_empty() {
        return Outcome::unknown("実行環境の版の固定を確認できません", &unknowns, "");
    }
    Outcome::pass("検出した言語の実行環境の版が固定されています。", passes)
}
