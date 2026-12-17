//! CLI contract: arguments, exit codes, stdout/stderr discipline, privacy and read-only behavior.

mod common;

use common::*;
use std::collections::BTreeMap;
use std::path::Path;

// ---------------------------------------------------------------- AT-10

#[test]
fn at10_usage_errors_exit_2_with_empty_stdout() {
    let repo = Repo::new().file("plain.txt", "x");
    let missing = repo.path().join("does-not-exist");
    let file = repo.path().join("plain.txt");
    for args in [
        vec![],
        vec!["doctor", missing.to_str().unwrap()],
        vec!["doctor", file.to_str().unwrap()],
        vec!["doctor", repo.path().to_str().unwrap(), "--unknown-flag"],
        vec!["doctor", repo.path().to_str().unwrap(), "--format", "xml"],
        vec!["doctor", repo.path().to_str().unwrap(), "--skip", "NOPE-001"],
        vec!["doctor", repo.path().to_str().unwrap(), "--min-score", "101"],
        vec!["doctor", repo.path().to_str().unwrap(), "--baseline", missing.to_str().unwrap()],
        vec!["doctor", repo.path().to_str().unwrap(), "--baseline", file.to_str().unwrap()],
        vec!["explain", "NOPE-001"],
        vec!["doctor", repo.path().to_str().unwrap(), "--only", "loop", "--only", "context"],
        vec!["doctor", repo.path().to_str().unwrap(), "--fail-on", "info"],
        vec!["doctor", repo.path().to_str().unwrap(), "--only", "all"],
    ] {
        let out = run(&args);
        assert_eq!(code(&out), 2, "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?} wrote to stdout");
        assert!(!out.stderr.is_empty(), "{args:?} must explain on stderr");
    }
}

#[test]
fn at10_root_errors_do_not_echo_the_path() {
    let repo = Repo::new();
    let missing = repo.path().join("secret-project-name");
    let out = run(&["doctor", missing.to_str().unwrap()]);
    assert_eq!(code(&out), 2);
    assert!(!stderr(&out).contains("secret-project-name"));
}

#[test]
fn at10_help_and_version_exit_0() {
    for args in [vec!["--help"], vec!["doctor", "--help"], vec!["--version"]] {
        let out = run(&args);
        assert_eq!(code(&out), 0, "{args:?}");
        assert!(!out.stdout.is_empty());
    }
    assert!(stdout(&run(&["--version"])).contains("0.2.0"));
    let help = stdout(&run(&["doctor", "--help"]));
    for flag in ["--format", "--only", "--fail-on", "--require-complete", "--verbose"] {
        assert!(help.contains(flag), "help lacks {flag}");
    }
}

#[test]
fn default_path_is_the_current_directory() {
    let repo = Repo::new().file("AGENTS.md", "# hi\n");
    let out = std::process::Command::new(bin())
        .args(["doctor", "--only", "context", "--format", "json"])
        .current_dir(repo.path())
        .env_clear()
        .output()
        .unwrap();
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("\"CTX-001\""));
}

#[test]
fn does_not_climb_to_a_parent_root() {
    let repo = Repo::new().file("AGENTS.md", "# parent instructions\n").dir("child");
    let report = harness_doctor::diagnose(&repo.path().join("child"), &Default::default()).unwrap();
    assert_eq!(result_of(&report, "CTX-001").status, harness_doctor::Status::Fail);
}

// ---------------------------------------------------------------- AT-09 / AT-14 / exit codes

#[test]
fn at09_fail_on_never_keeps_the_finding_and_exits_0() {
    let path = fixture("ci-continue-on-error");
    let out = cli_in(&path, &["--fail-on", "never", "--format", "json"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("\"critical_failures\": 1"));
    let out = cli_in(&path, &["--only", "loop", "--format", "json"]);
    assert_eq!(code(&out), 0);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["results"].as_array().unwrap().len(), 4);
}

#[test]
fn at14_require_complete_beats_fail_on_never() {
    let repo = Repo::new();
    assert_eq!(code(&repo.cli(&["--fail-on", "never", "--require-complete"])), 1);
    assert_eq!(code(&repo.cli(&["--only", "loop", "--fail-on", "never", "--require-complete"])), 0);
}

#[test]
fn fail_on_warning_includes_critical() {
    let path = fixture("ci-continue-on-error");
    assert_eq!(code(&cli_in(&path, &["--only", "verification", "--fail-on", "warning"])), 1);
    // info failures never trigger exit 1, even with --fail-on warning
    let repo = Repo::new()
        .file("AGENTS.md", "# A\nnpm test\n")
        .file("CLAUDE.md", "# A\nnpm test\n")
        .file("package.json", "{\"scripts\":{\"test\":\"jest\"}}")
        .file("package-lock.json", "{}")
        .file("README.md", "npm ci\n");
    let report = repo.report(&[harness_doctor::Category::Context]);
    assert_eq!(result_of(&report, "CTX-005").status, harness_doctor::Status::Fail);
    assert_eq!(code(&repo.cli(&["--only", "context", "--fail-on", "warning"])), 0);
}

// ---------------------------------------------------------------- v0.2 formats and flags

fn failing_repo() -> Repo {
    Repo::new().file("AGENTS.md", "# A\n").file(
        ".github/workflows/ci.yml",
        "on: [pull_request]\njobs:\n  t:\n    runs-on: ubuntu-latest\n    steps:\n      - run: npm test || true\n",
    )
}

#[test]
fn sarif_lists_rules_and_fingerprints_findings() {
    let out = failing_repo().cli(&["--format", "sarif"]);
    assert_eq!(code(&out), 1, "VER-006 is critical");
    let v: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("valid JSON");
    assert_eq!(v["version"], "2.1.0");
    let run = &v["runs"][0];
    assert_eq!(run["tool"]["driver"]["rules"].as_array().unwrap().len(), harness_doctor::rules::RULES.len());
    let results = run["results"].as_array().unwrap();
    let ver006 = results.iter().find(|r| r["ruleId"] == "VER-006").expect("VER-006 reported");
    assert_eq!(ver006["level"], "error");
    assert_eq!(ver006["locations"][0]["physicalLocation"]["artifactLocation"]["uri"], ".github/workflows/ci.yml");
    assert_eq!(ver006["locations"][0]["physicalLocation"]["region"]["startLine"], 6);
    assert_eq!(ver006["partialFingerprints"]["harnessDoctor/v1"].as_str().unwrap().len(), 16);
    assert!(results.iter().all(|r| r["ruleId"] != "CTX-001"), "pass results are not alerts");
}

#[test]
fn github_annotations_and_markdown_and_prompt() {
    let repo = failing_repo();
    let gh = stdout(&repo.cli(&["--format", "github"]));
    assert!(gh.lines().any(|l| l.starts_with("::error file=.github/workflows/ci.yml,line=6,title=VER-006 ")), "{gh}");
    assert!(gh.lines().all(|l| l.starts_with("::")), "one command per line");
    let md = stdout(&repo.cli(&["--format", "markdown"]));
    assert!(md.starts_with("## 🔴 Harness Doctor"));
    assert!(md.contains("| 領域 | 充足率 |") && md.contains("**VER-006 [critical]**"));
    let prompt = stdout(&repo.cli(&["--format", "prompt"]));
    assert!(prompt.contains("### 1. [critical] VER-006"), "critical first:\n{prompt}");
    assert!(prompt.contains("`harness explain VER-006`"));
    let ready = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/ready");
    assert!(stdout(&cli_in(&ready, &["--format", "prompt"])).contains("作業は不要です"));
    assert!(stdout(&cli_in(&ready, &["--format", "github"])).is_empty());
}

#[test]
fn baseline_accepts_known_findings_but_not_new_ones() {
    let repo = failing_repo();
    let base = tempdir();
    let path = base.path().join("baseline.json");
    std::fs::write(&path, repo.cli(&["--format", "json"]).stdout).unwrap();
    let b = path.to_str().unwrap();
    assert_eq!(code(&repo.cli(&["--baseline", b])), 0, "nothing new");
    assert_eq!(code(&repo.cli(&["--baseline", b, "--fail-on", "warning", "--require-complete"])), 0);
    // The report itself is unchanged.
    assert_eq!(repo.cli(&["--format", "json", "--baseline", b]).stdout, repo.cli(&["--format", "json"]).stdout);
    // Moving a finding to another line keeps it known.
    repo.write(".github/workflows/ci.yml", "# moved\non: [pull_request]\njobs:\n  t:\n    runs-on: ubuntu-latest\n    steps:\n      - run: npm test || true\n");
    assert_eq!(code(&repo.cli(&["--baseline", b])), 0, "line numbers are not compared");
    // New evidence for a known rule is new.
    repo.write(
        ".github/workflows/b.yml",
        "on: [pull_request]\njobs:\n  t:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo test || true\n",
    );
    assert_eq!(code(&repo.cli(&["--baseline", b])), 1);
    let sarif: serde_json::Value =
        serde_json::from_slice(&repo.cli(&["--format", "sarif", "--baseline", b]).stdout).unwrap();
    let states: Vec<&str> =
        sarif["runs"][0]["results"].as_array().unwrap().iter().map(|r| r["baselineState"].as_str().unwrap()).collect();
    assert!(states.contains(&"new") && states.contains(&"unchanged"), "{states:?}");
    // A file that is not a v1 report is a usage error that does not echo the path.
    std::fs::write(&path, r#"{"schema":"other"}"#).unwrap();
    let out = repo.cli(&["--baseline", b]);
    assert_eq!(code(&out), 2);
    assert!(!stderr(&out).contains(b));
}

#[test]
fn skip_and_min_score() {
    let repo = failing_repo();
    let out = repo.cli(&["--skip", "ver-006,CTX-010", "--skip", "VER-004", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    let ids: Vec<&str> = v["results"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), harness_doctor::rules::RULES.len() - 3);
    assert!(!ids.contains(&"VER-006") && !ids.contains(&"CTX-010"));
    assert_eq!(code(&out), 0, "the only critical failure was skipped");
    let ready = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/ready");
    assert_eq!(code(&cli_in(&ready, &["--min-score", "100"])), 0);
    assert_eq!(code(&repo.cli(&["--skip", "VER-006", "--fail-on", "never", "--min-score", "90"])), 1);
}

#[test]
fn rules_and_explain_subcommands() {
    let out = run(&["rules"]);
    assert_eq!(code(&out), 0);
    assert_eq!(stdout(&out).lines().count(), harness_doctor::rules::RULES.len());
    let json: serde_json::Value = serde_json::from_slice(&run(&["rules", "--format", "json"]).stdout).unwrap();
    assert_eq!(json[0]["id"], "CTX-001");
    let out = run(&["explain", "grd-006"]);
    assert_eq!(code(&out), 0);
    let text = stdout(&out);
    assert!(text.starts_with("GRD-006") && text.contains("pass の条件") && text.contains("プレースホルダー"), "{text}");
}

// ---------------------------------------------------------------- human output

#[test]
fn human_output_has_the_five_parts_in_order() {
    let out = cli_in(&fixture("ci-continue-on-error"), &[]);
    let text = stdout(&out);
    let at = |needle: &str| text.find(needle).unwrap_or_else(|| panic!("missing {needle:?} in\n{text}"));
    let order = [
        at("静的診断"),
        at("重大な指摘 1件"),
        at("全体"),
        at("verification"),
        at("[critical] VER-004"),
        at("改善案"),
        at("--format prompt"),
        at("自律レベル未判定"),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}\n{text}");
    assert!(!text.contains('\u{1b}'), "no color when not a terminal");
}

#[test]
fn human_preview_shows_three_evidence_items_then_the_rest_count() {
    let mut repo = Repo::new();
    let mut body = String::from("# A\n");
    for i in 0..5 {
        body.push_str(&format!("@missing{i}.md\n"));
    }
    repo = repo.file("AGENTS.md", body);
    let normal = stdout(&repo.cli(&["--only", "context"]));
    assert_eq!(normal.matches("AGENTS.md:").count(), 3, "{normal}");
    assert!(normal.contains("ほか2件"));
    let verbose = stdout(&repo.cli(&["--only", "context", "--verbose"]));
    assert_eq!(verbose.matches("AGENTS.md:").count(), 5, "verbose shows every reference");
}

#[test]
fn verbose_lists_pass_and_na() {
    let text = stdout(&cli_in(&fixture("loop-missing-escalation"), &["--only", "loop", "--verbose"]));
    for needle in ["充足 (pass)", "対象外 (na)", "LOP-001", "LOP-004", "loop_frames[0].max_iterations"] {
        assert!(text.contains(needle), "missing {needle}\n{text}");
    }
}

#[test]
fn control_characters_in_paths_are_escaped() {
    let repo = Repo::new().file("specs/evil\u{1b}[31m.md", "- **A-1** x\n");
    let text = stdout(&repo.cli(&["--only", "specification", "--verbose"]));
    assert!(!text.contains('\u{1b}'));
    assert!(text.contains("\\u{001b}"));
}

// ---------------------------------------------------------------- AT-05: nothing is executed or written

fn snapshot_tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
            if p.is_dir() {
                out.insert(format!("{rel}/"), Vec::new());
                walk(&p, root, out);
            } else {
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

#[test]
fn at05_hook_scripts_are_checked_but_never_run() {
    let marker_script = "#!/bin/sh\ntouch ran-hook\n";
    let repo = Repo::new()
        .file("scripts/hook.sh", marker_script)
        .file("package.json", "{\"scripts\":{\"test\":\"touch ran-test\"},\"postinstall\":\"touch ran-install\"}")
        .file(".github/workflows/ci.yml", format!("{WORKFLOW_HEAD}      - run: npm test\n"))
        .file(
            ".claude/settings.json",
            r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"sh scripts/hook.sh"},{"type":"command","command":"./scripts/hook.sh"}]}]}}"#,
        );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(repo.path().join("scripts/hook.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let before = snapshot_tree(repo.path());
    assert_eq!(repo.status("GRD-002"), harness_doctor::Status::Pass);
    for args in [vec![], vec!["--verbose"], vec!["--format", "json"]] {
        repo.cli(&args);
    }
    let after = snapshot_tree(repo.path());
    assert_eq!(before, after, "the tree must be untouched");
    assert!(!repo.path().join("ran-hook").exists());
}

// ---------------------------------------------------------------- AT-06: privacy

const CANARY: &str = "CANARY-9f3b2c-SECRET";

fn assert_no_leak(repo: &Repo) {
    let root = repo.path().to_string_lossy().into_owned();
    let formats = ["json", "markdown", "sarif", "github", "prompt"];
    let args_list =
        [vec![], vec!["--verbose"]].into_iter().chain(formats.iter().map(|f| vec!["--format", f])).collect::<Vec<_>>();
    for args in args_list {
        let out = repo.cli(&args);
        for (name, text) in [("stdout", stdout(&out)), ("stderr", stderr(&out))] {
            assert!(!text.contains(CANARY), "{args:?} {name} leaked the canary\n{text}");
            assert!(!text.contains(&root), "{args:?} {name} leaked the absolute path");
        }
    }
}

#[test]
fn at06_values_never_reach_any_output() {
    let settings = format!(
        r#"{{"env":{{"API_TOKEN":"{CANARY}"}},"permissions":{{"allow":["Bash(echo {CANARY})","Bash"]}},"hooks":{{"Stop":[{{"hooks":[{{"type":"command","command":"./{CANARY}.sh"}},{{"type":"command","command":"bash -c 'echo {CANARY}'"}}]}}]}}}}"#
    );
    let repo = Repo::new()
        .file(".claude/settings.json", settings)
        .file("AGENTS.md", format!("# {CANARY}\n@docs/{CANARY}.md\n@../{CANARY}.md\n"))
        .file("package.json", format!(r#"{{"packageManager":"{CANARY}@1","scripts":{{"test":"{CANARY}"}}}}"#))
        .file(
            ".github/workflows/ci.yml",
            format!("{WORKFLOW_HEAD}      - name: {CANARY}\n        run: npm test -- {CANARY}\n"),
        )
        .file("specs/a.md", format!("- **A-1** {CANARY}\n"))
        .file(".harness/workflows/w.md", format!("---\nloop_frames:\n  - max_iterations: \"{CANARY}\"\n---\n"))
        .file("CLAUDE.md", format!("`@AGENTS.md` [{CANARY}]({CANARY}.md) `npm run {CANARY}` `make {CANARY}`\n"))
        .file("Makefile", format!("{CANARY}x:\n\techo {CANARY}\n"))
        .file(".claude/rules/r.md", format!("---\npaths: {CANARY}: x\n---\n"))
        .file(".cursor/rules/r.mdc", format!("---\nalwaysApply: {CANARY}\n---\n"))
        .file(
            ".mcp.json",
            format!(r#"{{"mcpServers":{{"x {CANARY}":{{"type":"sse","url":"http://{CANARY}.example/sse"}}}}}}"#),
        )
        .file(
            ".codex/config.toml",
            format!("sandbox_mode = \"danger-full-access\"\n[mcp_servers.\"{CANARY}/x\"]\nurl = \"{CANARY}\"\n"),
        )
        .file(".github/CODEOWNERS", format!("/src/{CANARY}/ @{CANARY}\n"));
    assert_no_leak(&repo);
}

#[test]
fn secrets_are_reported_without_their_value() {
    let tail = "Zq81Lm42Xc90Vb37Nw65Tr18Yu73Pk29Hs04";
    let repo = Repo::new().file("AGENTS.md", format!("# A\ntoken: ghp_{tail}\n"));
    assert_eq!(repo.status("GRD-006"), harness_doctor::Status::Fail);
    for format in ["human", "json", "markdown", "sarif", "github", "prompt"] {
        let text = stdout(&repo.cli(&["--verbose", "--format", format]));
        assert!(text.contains("GRD-006"), "{format}");
        assert!(!text.contains(tail), "{format} leaked the secret");
    }
}

#[test]
fn at06_broken_inputs_do_not_leak_parser_errors_or_content() {
    let repo = Repo::new()
        .file(".claude/settings.json", format!("{{\"env\": {{\"X\": \"{CANARY}\" ,,, }}"))
        .file("package.json", format!("{{\"{CANARY}\""))
        .file("Cargo.toml", format!("[package\nname = \"{CANARY}\""))
        .file(".github/workflows/ci.yml", format!("jobs: [{CANARY}\n"))
        .file(".claude/skills/s/SKILL.md", format!("---\nname: [{CANARY}\n---\n"))
        .file(".harness/workflows/w.md", format!("---\nloop_frames: {{{CANARY}\n"));
    assert_no_leak(&repo);
    let text = stdout(&repo.cli(&["--verbose"]));
    for parser_words in ["expected", "line 1 column", "EOF while parsing", "did not find"] {
        assert!(!text.contains(parser_words), "raw parser error leaked: {parser_words}");
    }
}

#[test]
fn secret_named_files_are_never_opened() {
    // A spec named like a secret must not be read, and must not read as absent either.
    let repo = Repo::new().file("specs/prod.local.md", format!("- **A-1** {CANARY}\n"));
    let r = repo.result("SPC-001");
    assert_eq!(r.status, harness_doctor::Status::Unknown);
    assert!(r.message.contains("機密"));
    assert_no_leak(&repo);
}
