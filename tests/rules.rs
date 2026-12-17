//! Every rule has at least one passing and one failing case (AT-01), plus the edge cases of the
//! remaining acceptance tests (AT-02, 03, 04, 07, 11, 12, 13, 15).

mod common;

use common::*;
use harness_doctor::Status::{self, Fail, Na, Pass, Unknown};

fn check(repo: &Repo, id: &str, expected: Status) {
    let r = repo.result(id);
    assert_eq!(r.status, expected, "{id}: {} {:?}", r.message, r.evidence);
}

fn wf(steps: &str) -> String {
    format!("{WORKFLOW_HEAD}{steps}")
}

const SETTINGS: &str = ".claude/settings.json";

fn hooks(command: &str) -> String {
    format!(
        r#"{{"hooks":{{"PostToolUse":[{{"matcher":"Edit","hooks":[{{"type":"command","command":"{command}"}}]}}]}}}}"#
    )
}

// ================================================================ context

#[test]
fn ctx001() {
    check(&Repo::new().file("CLAUDE.md", "# Rules\nrun tests\n"), "CTX-001", Pass);
    check(&Repo::new(), "CTX-001", Fail);
    check(&Repo::new().file("AGENTS.md", "  \n\n"), "CTX-001", Fail);
    check(&Repo::new().file("AGENTS.md", "---\ntitle: x\n---\n\n"), "CTX-001", Fail);
    check(&Repo::new().file("AGENTS.md", "---\ntitle: x\n"), "CTX-001", Unknown);
}

#[test]
fn ctx002_and_at02() {
    let repo = Repo::new().file("AGENTS.md", "# A\nSee @docs/missing.md\n```\n@docs/in-fence.md\n```\n");
    let r = repo.result("CTX-002");
    assert_eq!(r.status, Fail);
    assert_eq!(r.evidence.len(), 1, "fenced references are not evidence");
    assert_eq!(r.evidence[0].line, Some(2));
    repo.write("docs/missing.md", "now here");
    check(&repo, "CTX-002", Pass);
    check(&Repo::new().file("AGENTS.md", "# no refs, `@docs/x.md` in code\n"), "CTX-002", Na);
    check(&Repo::new().file("AGENTS.md", "@docs\n").dir("docs"), "CTX-002", Na);
    check(&Repo::new().file("AGENTS.md", "@docs.md\n").dir("docs.md"), "CTX-002", Fail);
}

#[cfg(unix)]
#[test]
fn at03_outside_and_linked_references() {
    let outside = tempdir();
    std::fs::write(outside.path().join("secret.md"), "OUTSIDE-CONTENT").unwrap();

    let climbing = Repo::new().file("AGENTS.md", "@../secret.md\n");
    let r = climbing.result("CTX-002");
    assert_eq!(r.status, Fail);
    let absolute = Repo::new().file("AGENTS.md", "@/etc/passwd.md\n");
    assert_eq!(absolute.status("CTX-002"), Fail);

    let linked = Repo::new().file("AGENTS.md", "@shared/secret.md\n").symlink("shared", outside.path());
    assert_eq!(linked.status("CTX-002"), Unknown);
    let linked_file =
        Repo::new().file("AGENTS.md", "@notes.md\n").symlink("notes.md", outside.path().join("secret.md"));
    assert_eq!(linked_file.status("CTX-002"), Unknown);

    for repo in [&climbing, &linked] {
        for args in [vec!["--verbose"], vec!["--format", "json"]] {
            let text = stdout(&repo.cli(&args));
            assert!(!text.contains("OUTSIDE-CONTENT"));
            assert!(!text.contains(&*outside.path().to_string_lossy()));
            assert!(!text.contains("secret.md"), "reference strings are not echoed");
        }
    }
}

#[test]
fn ctx003() {
    let ok = "---\nname: review\ndescription: Review a diff\n---\n# Review\n";
    check(&Repo::new().file(".claude/skills/review/SKILL.md", ok), "CTX-003", Pass);
    check(&Repo::new().file(".agents/skills/x/SKILL.md", "---\nname: x\n---\n"), "CTX-003", Fail);
    check(&Repo::new().file(".claude/skills/x/SKILL.md", "# no front matter\n"), "CTX-003", Fail);
    check(&Repo::new().file(".claude/skills/x/SKILL.md", "---\nname: [x\n---\n"), "CTX-003", Fail);
    check(&Repo::new().file(".claude/skills/x/SKILL.md", "---\nname: 3\ndescription: d\n---\n"), "CTX-003", Fail);
    check(&Repo::new(), "CTX-003", Na);
    check(&Repo::new().file(".claude/skills/README.md", "not a skill"), "CTX-003", Na);
}

#[test]
fn ctx004() {
    let skill = |n: &str| format!("---\nname: \"{n}\"\ndescription: d\n---\n");
    check(
        &Repo::new().file(".claude/skills/a/SKILL.md", skill("a")).file(".agents/skills/b/SKILL.md", skill("b")),
        "CTX-004",
        Pass,
    );
    let dup =
        Repo::new().file(".claude/skills/a/SKILL.md", skill("same")).file(".claude/skills/b/SKILL.md", skill(" same "));
    let r = dup.result("CTX-004");
    assert_eq!(r.status, Fail);
    assert_eq!(r.evidence.len(), 2);
    check(&Repo::new().file(".claude/skills/a/SKILL.md", skill("a")), "CTX-004", Na);
    check(
        &Repo::new().file(".claude/skills/a/SKILL.md", skill("a")).file(".claude/skills/b/SKILL.md", "# none"),
        "CTX-004",
        Unknown,
    );
}

#[test]
fn ctx005() {
    check(&Repo::new().file("AGENTS.md", "# A\nrules\n").file("CLAUDE.md", "@AGENTS.md\n"), "CTX-005", Pass);
    check(
        &Repo::new().file("AGENTS.md", "# A\n\n  rules\n").file("CLAUDE.md", "# A\r\nrules  \r\n\r\n"),
        "CTX-005",
        Fail,
    );
    check(&Repo::new().file("AGENTS.md", "# A\n"), "CTX-005", Na);
    check(&Repo::new().file("AGENTS.md", "# A\n").file("CLAUDE.md", " \n"), "CTX-005", Na);
}

// ================================================================ environment

#[test]
fn env001() {
    check(&Repo::new().file("package.json", "{}"), "ENV-001", Pass);
    check(&Repo::new().file("Cargo.toml", "[package]\nname = \"x\"\n"), "ENV-001", Pass);
    check(&Repo::new().file("package.json", "{").file("Cargo.toml", "[package]\n"), "ENV-001", Fail);
    check(&Repo::new().file("package.json", "[1]"), "ENV-001", Fail);
    check(&Repo::new().file("Cargo.toml", "= broken"), "ENV-001", Fail);
    check(&Repo::new(), "ENV-001", Unknown);
}

#[test]
fn env002_and_at11() {
    check(&Repo::new().file("package.json", "{}").file("pnpm-lock.yaml", ""), "ENV-002", Pass);
    check(&Repo::new().file("package.json", "{}"), "ENV-002", Fail);
    check(&Repo::new(), "ENV-002", Na);
    check(&Repo::new().file("Cargo.toml", "[package]\n").dir("Cargo.lock"), "ENV-002", Fail);

    // AT-11: Node and Rust together, Cargo.lock missing
    let repo = Repo::new()
        .file("package.json", "{}")
        .file("package-lock.json", "{}")
        .file("Cargo.toml", "[package]\nname = \"x\"\n");
    let report = repo.all();
    assert_eq!(result_of(&report, "ENV-002").status, Fail);
    assert_eq!(report.results.iter().filter(|r| r.id == "ENV-002").count(), 1);
    repo.write("yarn.lock", "");
    let report = repo.all();
    assert_eq!(result_of(&report, "ENV-002").status, Fail);
    assert_eq!(result_of(&report, "ENV-003").status, Fail);
    assert_eq!(report.results.iter().filter(|r| r.id == "ENV-003").count(), 1);
}

#[test]
fn env003() {
    check(
        &Repo::new().file("package.json", r#"{"packageManager":"pnpm@9.1.0"}"#).file("pnpm-lock.yaml", ""),
        "ENV-003",
        Pass,
    );
    check(
        &Repo::new().file("package.json", "{}").file("package-lock.json", "").file("npm-shrinkwrap.json", ""),
        "ENV-003",
        Pass,
    );
    check(
        &Repo::new().file("package.json", r#"{"packageManager":"yarn@4"}"#).file("pnpm-lock.yaml", ""),
        "ENV-003",
        Fail,
    );
    check(&Repo::new().file("package.json", "{}").file("bun.lockb", "").file("yarn.lock", ""), "ENV-003", Fail);
    check(
        &Repo::new().file("package.json", r#"{"packageManager":"deno@2"}"#).file("yarn.lock", ""),
        "ENV-003",
        Unknown,
    );
    check(&Repo::new().file("package.json", "{}"), "ENV-003", Na);
    check(&Repo::new().file("Cargo.toml", "[package]\n"), "ENV-003", Na);
}

#[test]
fn env004() {
    check(&Repo::new().file("package.json", "{}").file("README.md", "```sh\n$ npm ci\n```\n"), "ENV-004", Pass);
    check(
        &Repo::new().file("Cargo.toml", "[package]\n").file("AGENTS.md", "  cargo build --release\n"),
        "ENV-004",
        Pass,
    );
    check(&Repo::new().file("package.json", "{}").file("README.md", "Run `npm install` first.\n"), "ENV-004", Fail);
    check(
        &Repo::new()
            .file("package.json", "{}")
            .file("Cargo.toml", "[package]\n")
            .file("README.ja.md", "pnpm install\n"),
        "ENV-004",
        Fail,
    );
    check(&Repo::new().file("README.md", "npm ci\n"), "ENV-004", Na);
}

// ================================================================ specification

#[test]
fn spc001() {
    check(&Repo::new().file("SPEC.md", "# Spec\n"), "SPC-001", Pass);
    check(&Repo::new().file("docs/specs/a/b/c.md", "text"), "SPC-001", Pass);
    check(&Repo::new().file("specs/empty.md", "---\ntitle: x\n---\n\n"), "SPC-001", Fail);
    check(&Repo::new().file("spec.txt", "not md"), "SPC-001", Fail);
    check(&Repo::new().file("specs/node_modules/x.md", "excluded"), "SPC-001", Fail);
}

#[test]
fn spc002() {
    check(&Repo::new().file("spec.md", "- **PAY-001** pay\n"), "SPC-002", Pass);
    check(&Repo::new().file("spec.md", "- **PAY-001** pay\n").file("specs/b.md", "prose only\n"), "SPC-002", Fail);
    check(&Repo::new().file("specs/empty.md", ""), "SPC-002", Na);
}

#[test]
fn spc003() {
    check(
        &Repo::new().file("specs/a.md", "- **A-1** x\n").file("specs/b.md", "- **A-2** y\nSee **A-1**.\n"),
        "SPC-003",
        Pass,
    );
    let r = Repo::new().file("specs/a.md", "- **A-1** x\n").file("specs/b.md", "* **A-1** y\n").result("SPC-003");
    assert_eq!(r.status, Fail);
    assert_eq!(r.evidence.iter().map(|e| e.path.as_str()).collect::<Vec<_>>(), ["specs/a.md", "specs/b.md"]);
    check(&Repo::new().file("specs/a.md", "text"), "SPC-003", Na);
}

#[test]
fn spc004() {
    check(
        &Repo::new().file("spec.md", "- **A-1** x\n  - Verify: `npm test`\n- **A-2** y\n    + 追跡：tests/a.rs\n"),
        "SPC-004",
        Pass,
    );
    check(&Repo::new().file("spec.md", "- **A-1** x\n## Next\n  - Verify: too late\n"), "SPC-004", Fail);
    check(&Repo::new().file("spec.md", "- **A-1** x\n  - Verify:\n"), "SPC-004", Fail);
    check(&Repo::new().file("spec.md", "nothing declared\n"), "SPC-004", Na);
}

// ================================================================ verification

#[test]
fn ver001() {
    check(&Repo::new().file("package.json", r#"{"scripts":{"test":"vitest run"}}"#), "VER-001", Pass);
    check(&Repo::new().file("Cargo.toml", "[package]\nname = \"x\"\n"), "VER-001", Pass);
    for test in [r#""echo \"Error: no test specified\" && exit 1""#, r#"" true ""#, r#""exit 0""#, r#""""#, "3"] {
        check(&Repo::new().file("package.json", format!(r#"{{"scripts":{{"test":{test}}}}}"#)), "VER-001", Fail);
    }
    check(&Repo::new().file("package.json", "{}"), "VER-001", Fail);
    check(&Repo::new().file("Cargo.toml", "[workspace]\nmembers = [\"a\"]\n"), "VER-001", Unknown);
    check(&Repo::new().file("package.json", "{"), "VER-001", Unknown);
    check(&Repo::new(), "VER-001", Na);
    // both languages must satisfy the rule
    check(
        &Repo::new().file("package.json", r#"{"scripts":{"test":"jest"}}"#).file("Cargo.toml", "[workspace]\n"),
        "VER-001",
        Unknown,
    );
}

#[test]
fn ver002_and_at04() {
    check(&Repo::new().file(".github/workflows/ci.yaml", wf("      - run: make\n")), "VER-002", Pass);
    check(&Repo::new(), "VER-002", Fail);
    check(&Repo::new().file(".github/workflows/ci.yml", "name: no jobs\n"), "VER-002", Fail);
    check(&Repo::new().file(".github/workflows/ci.yml", "jobs: []\n"), "VER-002", Fail);
    check(&Repo::new().file(".github/workflows/ci.json", "{}"), "VER-002", Fail);

    // AT-04: a broken workflow only
    let repo = Repo::new().file(".github/workflows/ci.yml", "jobs:\n  t: [unclosed\n");
    let report = repo.all();
    assert_eq!(result_of(&report, "VER-002").status, Fail);
    for id in ["VER-003", "VER-004", "VER-005", "OBS-002", "OBS-003", "OBS-004"] {
        assert_eq!(result_of(&report, id).status, Unknown, "{id}");
    }
    assert_eq!(code(&repo.cli(&["--require-complete", "--fail-on", "never"])), 1);
}

#[test]
fn ver003_and_at12() {
    let repo = Repo::new().file(".github/workflows/ci.yml", wf("      - run: echo npm test\n"));
    check(&repo, "VER-003", Fail);
    repo.write(
        ".github/workflows/ci.yml",
        "on: [pull_request]\njobs:\n  call:\n    uses: ./.github/workflows/reusable.yml\n",
    );
    check(&repo, "VER-003", Unknown);
    repo.write(".github/workflows/ci.yml", wf("      - run: cargo test --locked\n"));
    check(&repo, "VER-003", Pass);

    check(&Repo::new(), "VER-003", Na);
    check(&Repo::new().file(".github/workflows/ci.yml", wf("      - run: npm ci && npm test\n")), "VER-003", Unknown);
    check(&Repo::new().file(".github/workflows/ci.yml", wf("      - run: ${{ matrix.cmd }}\n")), "VER-003", Unknown);
    check(
        &Repo::new()
            .file(".github/workflows/ci.yml", wf("      - run: |\n          # npm test\n          npm run build\n")),
        "VER-003",
        Fail,
    );
    check(&Repo::new().file(".github/workflows/ci.yml", wf("      - uses: actions/checkout@v4\n      - run: |\n          npm ci\n          pnpm run test -- --coverage\n")), "VER-003", Pass);
}

#[test]
fn ver004() {
    check(&Repo::new().file(".github/workflows/ci.yml", wf("      - run: npm test\n")), "VER-004", Pass);
    check(
        &Repo::new().file(".github/workflows/ci.yml", wf("      - run: npm test\n        continue-on-error: true\n")),
        "VER-004",
        Fail,
    );
    check(
        &Repo::new().file(
            ".github/workflows/ci.yml",
            wf("      - run: npm test\n        continue-on-error: ${{ matrix.experimental }}\n"),
        ),
        "VER-004",
        Unknown,
    );
    check(
        &Repo::new()
            .file(".github/workflows/ci.yml", wf("      - run: npm test\n        continue-on-error: \"true\"\n")),
        "VER-004",
        Unknown,
    );
    check(&Repo::new().file(".github/workflows/ci.yml", wf("      - run: make\n")), "VER-004", Na);
    check(&Repo::new(), "VER-004", Na);
}

#[test]
fn ver005() {
    check(&Repo::new().file(".github/workflows/ci.yml", wf("      - run: npm test\n")), "VER-005", Pass);
    let push_only = "on:\n  push:\n    branches: [main]\njobs:\n  t:\n    steps:\n      - run: npm test\n";
    check(&Repo::new().file(".github/workflows/ci.yml", push_only), "VER-005", Fail);
    let map_on = "on:\n  pull_request:\n    paths: ['src/**']\njobs:\n  t:\n    steps:\n      - run: npm test\n";
    check(&Repo::new().file(".github/workflows/ci.yml", map_on), "VER-005", Pass);
    check(
        &Repo::new()
            .file(".github/workflows/ci.yml", "on: pull_request\njobs:\n  t:\n    steps:\n      - run: npm test\n"),
        "VER-005",
        Pass,
    );
    // a PR workflow without tests does not count
    let repo = Repo::new()
        .file(".github/workflows/lint.yml", wf("      - run: npm run lint\n"))
        .file(".github/workflows/test.yml", push_only);
    check(&repo, "VER-005", Fail);
    check(&Repo::new().file(".github/workflows/ci.yml", wf("      - run: make\n")), "VER-005", Na);
}

// ================================================================ guardrails

#[test]
fn grd001() {
    check(&Repo::new().file(SETTINGS, r#"{"permissions":{"allow":[]},"hooks":{}}"#), "GRD-001", Pass);
    check(&Repo::new().file(SETTINGS, "{ nope"), "GRD-001", Fail);
    check(&Repo::new().file(SETTINGS, "[]"), "GRD-001", Fail);
    check(&Repo::new().file(SETTINGS, r#"{"hooks":[]}"#), "GRD-001", Fail);
    check(&Repo::new().file(SETTINGS, r#"{"permissions":"all"}"#), "GRD-001", Fail);
    check(&Repo::new(), "GRD-001", Na);
}

#[test]
fn grd002() {
    let base = || Repo::new().file("scripts/fmt.sh", "#!/bin/sh\n").file("hooks/check.py", "");
    check(&base().file(SETTINGS, hooks("./scripts/fmt.sh --fix")), "GRD-002", Pass);
    check(&base().file(SETTINGS, hooks("python3 hooks/check.py")), "GRD-002", Pass);
    check(&base().file(SETTINGS, hooks("bash scripts/missing.sh")), "GRD-002", Fail);
    check(&base().file(SETTINGS, hooks("./scripts")), "GRD-002", Fail);
    check(&base().file(SETTINGS, hooks("\\\"$CLAUDE_PROJECT_DIR\\\"/scripts/fmt.sh")), "GRD-002", Unknown);
    check(&base().file(SETTINGS, hooks("/usr/local/bin/fmt.sh")), "GRD-002", Unknown);
    check(&base().file(SETTINGS, hooks("node ../outside.js")), "GRD-002", Unknown);
    check(&base().file(SETTINGS, hooks("npx prettier --write .")), "GRD-002", Na);
    check(&base().file(SETTINGS, r#"{"hooks":{"Stop":{"hooks":[]}}}"#), "GRD-002", Unknown);
    check(&base().file(SETTINGS, r#"{"permissions":{}}"#), "GRD-002", Na);
    check(&base(), "GRD-002", Na);
    check(&base().file(SETTINGS, "{"), "GRD-002", Unknown);
}

#[test]
fn grd003() {
    check(&Repo::new().file(SETTINGS, r#"{"permissions":{"allow":["Bash(npm test:*)","Read"]}}"#), "GRD-003", Pass);
    for broad in ["*", "Bash", " Bash(*) "] {
        let r = Repo::new()
            .file(SETTINGS, format!(r#"{{"permissions":{{"allow":["Read","{broad}"]}}}}"#))
            .result("GRD-003");
        assert_eq!(r.status, Fail, "{broad}");
        assert_eq!(r.evidence[0].field.as_deref(), Some("permissions.allow[1]"));
    }
    check(&Repo::new().file(SETTINGS, r#"{"permissions":{"allow":"Bash"}}"#), "GRD-003", Unknown);
    check(&Repo::new().file(SETTINGS, r#"{"permissions":{"deny":["Bash"]}}"#), "GRD-003", Na);
    check(&Repo::new(), "GRD-003", Na);
}

#[test]
fn grd004() {
    check(&Repo::new().file(".github/CODEOWNERS", "# owners\n\n* @org/team\n"), "GRD-004", Pass);
    check(&Repo::new().file("docs/CODEOWNERS", "/src/ @alice @bob\n"), "GRD-004", Pass);
    check(&Repo::new().file("CODEOWNERS", "# only comments\n*\n"), "GRD-004", Fail);
    // only the first present file is read
    check(&Repo::new().file(".github/CODEOWNERS", "\n").file("CODEOWNERS", "* @org\n"), "GRD-004", Fail);
    check(&Repo::new(), "GRD-004", Fail);
}

// ================================================================ loop

fn frames(body: &str) -> Repo {
    Repo::new().file(".harness/workflows/w.md", format!("---\nloop_frames:\n{body}---\n# W\n"))
}

const FULL_FRAME: &str = "  - max_iterations: 5\n    exit_condition: tests pass\n    escalation_target: tech lead\n    progress_file: .harness/progress.md\n";

fn worker(fm: &str) -> Repo {
    Repo::new().file("specs/w.md", format!("---\nworker: sh scripts/worker.sh\n{fm}---\n# W\n"))
}

#[test]
fn lop001_and_at13() {
    check(&frames(FULL_FRAME), "LOP-001", Pass);
    check(&worker("max_iterations: 5\nstuck_threshold: 2\n"), "LOP-001", Pass);
    for bad in ["0", "-1", "\"3\"", "2.5", "true", "~"] {
        check(&frames(&format!("  - max_iterations: {bad}\n")), "LOP-001", Fail);
    }
    check(&frames("  - exit_condition: x\n"), "LOP-001", Fail);
    check(&frames("  - just a string\n"), "LOP-001", Fail);
    check(&worker("stuck_threshold: 2\n"), "LOP-001", Fail);
    check(&Repo::new().file(".harness/workflows/w.md", "# no front matter\n"), "LOP-001", Na);
    check(&Repo::new().file(".harness/workflows/w.md", "---\nname: w\n---\n"), "LOP-001", Na);
    check(&Repo::new().file("specs/w.md", "---\nworker: \"\"\nmax_iterations: 0\n---\n"), "LOP-001", Na);
    // AT-13
    check(&frames("  - max_iterations: \"3\"\n    exit_condition: tests pass\n"), "LOP-001", Fail);
    check(
        &Repo::new().file(".harness/workflows/fix.md", "---\nloop_frames:\n  - max_iterations: 3\n# Fix\n"),
        "LOP-001",
        Unknown,
    );
    check(&Repo::new().file(".harness/workflows/fix.md", "---\nloop_frames: {max: 3}\n---\n"), "LOP-001", Unknown);
}

#[test]
fn lop002() {
    check(&frames(FULL_FRAME), "LOP-002", Pass);
    check(&frames("  - max_iterations: 5\n    exit_condition: \"  \"\n"), "LOP-002", Fail);
    check(&worker("max_iterations: 5\n"), "LOP-002", Na);
    check(&Repo::new(), "LOP-002", Na);
}

#[test]
fn lop003() {
    check(&frames(FULL_FRAME), "LOP-003", Pass);
    let r = frames(&format!("{FULL_FRAME}  - max_iterations: 2\n")).result("LOP-003");
    assert_eq!(r.status, Fail);
    assert_eq!(r.evidence[0].field.as_deref(), Some("loop_frames[1].escalation_target"));
    check(&worker("max_iterations: 5\n"), "LOP-003", Na);
}

#[test]
fn lop004() {
    check(&worker("max_iterations: 5\nstuck_threshold: 5\n"), "LOP-004", Pass);
    check(&worker("max_iterations: 5\nstuck_threshold: 6\n"), "LOP-004", Fail);
    check(&worker("max_iterations: 5\n"), "LOP-004", Fail);
    check(&worker("max_iterations: 5\nstuck_threshold: 0\n"), "LOP-004", Fail);
    check(&worker("stuck_threshold: 2\n"), "LOP-004", Unknown);
    check(&frames(FULL_FRAME), "LOP-004", Na);
}

// ================================================================ observability

#[test]
fn obs001() {
    check(&frames(FULL_FRAME), "OBS-001", Pass);
    check(&frames("  - max_iterations: 5\n"), "OBS-001", Fail);
    check(&worker("max_iterations: 5\n"), "OBS-001", Na);
}

#[test]
fn obs002() {
    let upload =
        "      - uses: actions/upload-artifact@v4\n        if: always()\n        with:\n          path: coverage/\n";
    check(
        &Repo::new().file(".github/workflows/ci.yml", wf(&format!("      - run: npm test\n{upload}"))),
        "OBS-002",
        Pass,
    );
    check(
        &Repo::new()
            .file(".github/workflows/ci.yml", wf("      - run: npm test\n      - uses: actions/upload-artifact@v4\n")),
        "OBS-002",
        Fail,
    );
    // an upload in a workflow without tests does not count
    let repo = Repo::new()
        .file(".github/workflows/ci.yml", wf("      - run: npm test\n"))
        .file(".github/workflows/docs.yml", wf(&format!("      - run: make docs\n{upload}")));
    check(&repo, "OBS-002", Fail);
    check(&Repo::new(), "OBS-002", Na);
}

#[test]
fn obs003() {
    check(
        &Repo::new().file(
            ".github/workflows/ci.yml",
            wf("      - run: npm test\n      - run: echo \"## ok\" >> \"${GITHUB_STEP_SUMMARY}\"\n"),
        ),
        "OBS-003",
        Pass,
    );
    check(&Repo::new().file(".github/workflows/ci.yml", wf("      - run: npm test\n")), "OBS-003", Fail);
    check(&Repo::new().file(".github/workflows/ci.yml", wf("      - run: make\n")), "OBS-003", Na);
}

#[test]
fn obs004() {
    check(
        &Repo::new().file(".github/workflows/ci.yml", wf("      - id: unit\n        run: cargo test\n")),
        "OBS-004",
        Pass,
    );
    check(
        &Repo::new().file(
            ".github/workflows/ci.yml",
            wf("      - name: Unit\n        run: cargo test\n      - run: npm test\n"),
        ),
        "OBS-004",
        Fail,
    );
    check(&Repo::new(), "OBS-004", Na);
}

// ================================================================ reading limits and links

#[test]
fn at07_one_mebibyte_boundary() {
    let mut exact = vec![b'a'; 1024 * 1024];
    exact[0] = b'#';
    check(&Repo::new().file("AGENTS.md", &exact), "CTX-001", Pass);
    let mut over = exact.clone();
    over.push(b'a');
    let r = Repo::new().file("AGENTS.md", &over).result("CTX-001");
    assert_eq!(r.status, Unknown);
    assert!(r.message.contains("1 MiB"), "{}", r.message);
    assert_eq!(r.evidence[0].path, "AGENTS.md");
    // another readable instruction file still satisfies the "any" rule
    check(&Repo::new().file("AGENTS.md", &over).file("CLAUDE.md", "# ok\n"), "CTX-001", Pass);
}

#[test]
fn at15_counterexample_and_positive_survive_unreadable_files() {
    let big = vec![b'x'; 1024 * 1024 + 1];
    // "all" rule: a confirmed counterexample keeps fail despite an unreadable sibling
    let repo = Repo::new().file("specs/big.md", &big).file("specs/a.md", "- **A-1** x\n");
    check(&repo, "SPC-004", Fail);
    check(&repo, "SPC-002", Unknown);
    // "any" rule: a positive keeps pass despite an unreadable sibling
    check(&repo, "SPC-001", Pass);
    // and without the counterexample, the unread file makes the "all" rule unknown
    let repo = Repo::new().file("specs/big.md", &big).file("specs/a.md", "- **A-1** x\n  - Verify: y\n");
    check(&repo, "SPC-004", Unknown);
}

#[test]
fn non_utf8_and_bom_and_crlf() {
    check(&Repo::new().file("AGENTS.md", [0xff, 0xfe, 0x00]), "CTX-001", Unknown);
    let r = Repo::new().file("AGENTS.md", [0xff, 0xfe, 0x00]).result("CTX-001");
    assert!(r.message.contains("UTF-8"));
    check(&Repo::new().file("package.json", "\u{feff}{\"scripts\":{\"test\":\"jest\"}}"), "VER-001", Pass);
    check(
        &Repo::new().file(".harness/workflows/w.md", "---\r\nloop_frames:\r\n  - max_iterations: 2\r\n---\r\n"),
        "LOP-001",
        Pass,
    );
}

#[cfg(unix)]
#[test]
fn symlinked_inputs_are_unknown_not_missing() {
    let outside = tempdir();
    std::fs::write(outside.path().join("a.md"), "# real\n").unwrap();
    std::fs::create_dir_all(outside.path().join("wf")).unwrap();
    std::fs::write(outside.path().join("wf/ci.yml"), wf("      - run: npm test\n")).unwrap();

    check(&Repo::new().symlink("AGENTS.md", outside.path().join("a.md")), "CTX-001", Unknown);
    let linked_dir = Repo::new().dir(".github").symlink(".github/workflows", outside.path().join("wf"));
    check(&linked_dir, "VER-002", Unknown);
    check(&linked_dir, "VER-003", Unknown);
    check(&Repo::new().symlink("specs", outside.path()), "SPC-001", Unknown);
    check(&Repo::new().symlink(".claude/skills/x", outside.path()), "CTX-003", Unknown);
    check(
        &Repo::new().file("package.json", "{}").symlink("package-lock.json", outside.path().join("a.md")),
        "ENV-002",
        Unknown,
    );
    check(
        &Repo::new().file(SETTINGS, hooks("./hook.sh")).symlink("hook.sh", outside.path().join("a.md")),
        "GRD-002",
        Unknown,
    );
}

#[cfg(unix)]
#[test]
fn unreadable_files_are_unknown() {
    use std::os::unix::fs::PermissionsExt;
    let repo = Repo::new().file("AGENTS.md", "# x\n");
    let p = repo.path().join("AGENTS.md");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&p).is_ok() {
        return; // running as root: permissions are not enforced
    }
    let r = repo.result("CTX-001");
    assert_eq!(r.status, Unknown);
    assert!(r.message.contains("権限"));
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
}

#[test]
fn case_sensitive_names() {
    // `agents.md` is not `AGENTS.md`, even on case-insensitive file systems.
    check(&Repo::new().file("agents.md", "# lower\n"), "CTX-001", Fail);
    let r = Repo::new().file("spec.md", "- **A-1** x\n").result("SPC-003");
    assert_eq!(r.status, Pass, "spec.md must not be read twice via SPEC.md");
}

#[test]
fn depth_limit_is_reported() {
    let deep = format!("specs/{}x.md", "d/".repeat(12));
    let r = Repo::new().file(&deep, "text").result("SPC-001");
    assert_eq!(r.status, Unknown);
    assert!(r.message.contains("12階層"));
}

#[test]
fn candidate_limit_is_reported() {
    let repo = Repo::new();
    for i in 0..2_001 {
        repo.write(&format!("specs/s{i:04}.md"), "");
    }
    let r = repo.result("SPC-001");
    assert_eq!(r.status, Unknown);
    assert!(r.message.contains("2,000件"), "{}", r.message);
}

#[test]
fn pathological_inputs_do_not_crash() {
    let n = 200_000;
    let nested = format!("{}{}", "[".repeat(n), "]".repeat(n));
    let repo = Repo::new()
        .file(".github/workflows/deep.yml", format!("jobs:\n  t: {nested}\n"))
        .file(".github/workflows/open.yml", "[".repeat(n))
        .file(".harness/workflows/w.md", format!("---\nloop_frames: {nested}\n---\n"))
        .file("package.json", &nested)
        .file("Cargo.toml", format!("a = {nested}"))
        .file("specs/a.md", "```".repeat(n))
        .file("AGENTS.md", "@a.md ".repeat(n / 2));
    let report = repo.all();
    assert_eq!(report.results.len(), 30);
    assert_eq!(result_of(&report, "VER-002").status, Fail);
}
