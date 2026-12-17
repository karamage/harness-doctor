//! Contract tests: the worked examples A-D (specs/acceptance.md) and the JSON v1 guarantees.

mod common;

use common::*;
use harness_doctor::rules::RULES;
use harness_doctor::{Category, Severity, Status};
use serde_json::Value;

fn json(o: &std::process::Output) -> Value {
    serde_json::from_slice(&o.stdout).expect("stdout is one JSON value")
}

// ---------------------------------------------------------------- Example A

#[test]
fn example_a_matches_the_spec_json_exactly() {
    let out = cli_in(&fixture("loop-missing-escalation"), &["--only", "loop", "--format", "json"]);
    assert_eq!(code(&out), 0);
    let expected: Value =
        serde_json::from_str(include_str!("expected/loop-missing-escalation.json")).expect("expected json");
    assert_eq!(json(&out), expected);
}

#[test]
fn example_a_exit_codes() {
    let path = fixture("loop-missing-escalation");
    assert_eq!(code(&cli_in(&path, &["--only", "loop"])), 0);
    assert_eq!(code(&cli_in(&path, &["--only", "loop", "--fail-on", "warning"])), 1);
}

#[test]
fn example_a_with_zero_limit_fails_lop001() {
    let repo = Repo::new().file(
        ".harness/workflows/fix.md",
        "---\nloop_frames:\n  - max_iterations: 0\n    exit_condition: tests pass\n---\n# Fix\n",
    );
    let report = repo.report(&[Category::Loop]);
    assert_eq!(result_of(&report, "LOP-001").status, Status::Fail);
    assert_eq!(report.summary.score, Some(33));
    assert_eq!(code(&repo.cli(&["--only", "loop"])), 1);
}

// ---------------------------------------------------------------- Example B

const WORKFLOW_B: &str = "name: check\n\"on\": [pull_request]\njobs:\n  check:\n    runs-on: ubuntu-latest\n    steps:\n      - name: Test\n        run: npm test\n        continue-on-error: true\n";

fn example_b(workflow: &str) -> Repo {
    Repo::new()
        .file("package.json", r#"{"scripts":{"test":"vitest run"}}"#)
        .file(".github/workflows/check.yml", workflow)
}

#[test]
fn example_b_only_ver004_fails() {
    let repo = example_b(WORKFLOW_B);
    let report = repo.report(&[Category::Verification]);
    for r in &report.results {
        let expected = if r.id == "VER-004" { Status::Fail } else { Status::Pass };
        assert_eq!(r.status, expected, "{}", r.id);
    }
    assert_eq!(report.summary.score, Some(83));
    assert_eq!(report.summary.coverage, Some(100));
    assert_eq!(report.summary.critical_failures, 1);
    assert_eq!(code(&repo.cli(&["--only", "verification"])), 1);
    // Both facts are shown: the test call exists, and its failure is tolerated.
    let text = stdout(&repo.cli(&["--only", "verification", "--verbose"]));
    assert!(text.contains("VER-003") && text.contains("VER-004"));
    assert!(!text.contains("成功しました"), "never claims the tests ran");
}

#[test]
fn example_b_fixed_passes_everything() {
    let repo = example_b(&WORKFLOW_B.replace("continue-on-error: true", "continue-on-error: false"));
    let report = repo.report(&[Category::Verification]);
    assert!(report.results.iter().all(|r| r.status == Status::Pass));
    assert_eq!(report.summary.score, Some(100));
    assert_eq!(code(&repo.cli(&["--only", "verification"])), 0);
}

#[test]
fn example_b_job_level_flag_still_fails() {
    let wf = "name: check\n\"on\": [pull_request]\njobs:\n  check:\n    runs-on: ubuntu-latest\n    continue-on-error: true\n    steps:\n      - name: Test\n        run: npm test\n";
    let repo = example_b(wf);
    assert_eq!(repo.status("VER-004"), Status::Fail);
    assert_eq!(code(&repo.cli(&["--only", "verification"])), 1);
}

#[test]
fn example_b_unquoted_on_gives_the_same_result() {
    let quoted = example_b(WORKFLOW_B).report(&[Category::Verification]);
    let unquoted = example_b(&WORKFLOW_B.replace("\"on\":", "on:")).report(&[Category::Verification]);
    assert_eq!(quoted.results, unquoted.results);
}

// ---------------------------------------------------------------- Example C

#[test]
fn example_c_empty_directory() {
    let repo = Repo::new();
    let report = repo.all();
    assert_eq!(report.results.len(), 43);
    let fails: Vec<&str> = report.results.iter().filter(|r| r.status == Status::Fail).map(|r| r.id).collect();
    let mut sorted = fails.clone();
    sorted.sort();
    assert_eq!(sorted, vec!["CTX-001", "GRD-004", "SPC-001", "VER-002"]);
    let unknown: Vec<&str> = report.results.iter().filter(|r| r.status == Status::Unknown).map(|r| r.id).collect();
    assert_eq!(unknown, vec!["ENV-001"]);
    assert_eq!(report.summary.na, 38);
    assert_eq!((report.summary.score, report.summary.coverage), (Some(0), Some(80)));
    assert_eq!(code(&repo.cli(&[])), 0);
    assert_eq!(code(&repo.cli(&["--require-complete"])), 1);
}

#[test]
fn example_c_loop_only_is_all_na() {
    let repo = Repo::new();
    let report = repo.report(&[Category::Loop]);
    assert_eq!(report.results.len(), 4);
    assert!(report.results.iter().all(|r| r.status == Status::Na));
    assert_eq!((report.summary.score, report.summary.coverage), (None, None));
    let out = repo.cli(&["--only", "loop", "--require-complete", "--format", "json"]);
    assert_eq!(code(&out), 0);
    assert_eq!(json(&out)["summary"]["score"], Value::Null);
    assert!(stdout(&repo.cli(&["--only", "loop"])).contains("対象なし"));
}

// ---------------------------------------------------------------- Example D

#[test]
fn example_d_duplicate_ids_and_missing_binding() {
    let path = fixture("spec-duplicate-ids");
    let report = harness_doctor::diagnose(
        &path,
        &harness_doctor::Options { scope: vec![Category::Specification], ..Default::default() },
    )
    .unwrap();
    let st = |id| result_of(&report, id).status;
    assert_eq!(
        (st("SPC-001"), st("SPC-002"), st("SPC-003"), st("SPC-004")),
        (Status::Pass, Status::Pass, Status::Fail, Status::Fail)
    );
    assert_eq!((report.summary.score, report.summary.coverage), (Some(50), Some(100)));
    let lines = |id| result_of(&report, id).evidence.iter().map(|e| e.line).collect::<Vec<_>>();
    assert_eq!(lines("SPC-003"), vec![Some(2), Some(4)]);
    assert_eq!(lines("SPC-004"), vec![Some(4)]);
}

#[test]
fn fixtures_contain_only_the_listed_files() {
    fn files(dir: &std::path::Path, base: &std::path::Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                files(&p, base, out);
            } else {
                out.push(p.strip_prefix(base).unwrap().to_string_lossy().into_owned());
            }
        }
    }
    for (name, expected) in [
        ("loop-missing-escalation", vec![".harness/workflows/fix.md"]),
        ("ci-continue-on-error", vec![".github/workflows/check.yml", "package.json"]),
        ("spec-duplicate-ids", vec!["specs/export.md"]),
    ] {
        let mut found = Vec::new();
        files(&fixture(name), &fixture(name), &mut found);
        found.sort();
        assert_eq!(found, expected, "{name}");
    }
}

// ---------------------------------------------------------------- JSON v1 guarantees

#[test]
fn json_has_every_required_field_with_the_right_types() {
    let out = cli_in(&fixture("ci-continue-on-error"), &["--format", "json"]);
    let v = json(&out);
    for key in ["schema", "version", "mode", "scope", "autonomy_level", "summary", "categories", "results"] {
        assert!(v.get(key).is_some(), "missing {key}");
    }
    assert_eq!(v["schema"], "harness-doctor/v1");
    assert_eq!(v["mode"], "static");
    assert_eq!(v["autonomy_level"], Value::Null);
    let scope: Vec<&str> = v["scope"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()).collect();
    assert_eq!(
        scope,
        ["context", "environment", "specification", "verification", "guardrails", "loop", "observability"]
    );
    // Category keys appear in the canonical category order (checked on the raw text).
    let text = stdout(&out);
    let categories = &text[text.find("\"categories\"").unwrap()..text.find("\"results\"").unwrap()];
    let positions: Vec<usize> = scope.iter().map(|c| categories.find(&format!("\"{c}\": {{")).unwrap()).collect();
    assert!(positions.windows(2).all(|w| w[0] < w[1]), "{positions:?}");
    for r in v["results"].as_array().unwrap() {
        for key in ["id", "category", "severity", "status", "title", "message", "evidence", "remediation"] {
            assert!(r.get(key).is_some(), "result missing {key}");
        }
        let status = r["status"].as_str().unwrap();
        match status {
            "fail" | "unknown" => assert!(r["remediation"].is_string(), "{} needs remediation", r["id"]),
            "pass" | "na" => assert!(r["remediation"].is_null(), "{} must not have remediation", r["id"]),
            other => panic!("bad status {other}"),
        }
        for ev in r["evidence"].as_array().unwrap() {
            assert!(ev["path"].is_string());
            assert!(ev["line"].is_null() || ev["line"].as_u64().is_some_and(|n| n >= 1));
            assert!(ev["field"].is_null() || ev["field"].is_string());
            assert!(!ev["path"].as_str().unwrap().starts_with('/'), "paths are root-relative");
        }
    }
}

#[test]
fn results_are_ordered_by_status_severity_and_id() {
    let report = Repo::new().file("package.json", "{").all();
    let keys: Vec<_> = report.results.iter().map(|r| (r.status, r.severity, r.id)).collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
}

#[test]
fn summaries_add_up() {
    let report = Repo::new().file("package.json", "{\"scripts\":{}}").all();
    let s = report.summary;
    assert_eq!(s.pass + s.fail + s.unknown + s.na, RULES.len());
    let sum = |f: fn(&harness_doctor::Summary) -> usize| report.categories.0.iter().map(|(_, c)| f(c)).sum::<usize>();
    assert_eq!(sum(|c| c.pass), s.pass);
    assert_eq!(sum(|c| c.fail), s.fail);
    assert_eq!(sum(|c| c.unknown), s.unknown);
    assert_eq!(sum(|c| c.na), s.na);
    assert_eq!(sum(|c| c.critical_failures), s.critical_failures);
}

#[test]
fn verbose_does_not_change_json() {
    let path = fixture("ci-continue-on-error");
    let a = cli_in(&path, &["--format", "json"]);
    let b = cli_in(&path, &["--format", "json", "--verbose"]);
    assert_eq!(a.stdout, b.stdout);
    assert!(a.stdout.ends_with(b"}\n") && !a.stdout.ends_with(b"\n\n"));
}

#[test]
fn only_excludes_other_categories_from_everything() {
    let out = cli_in(&fixture("ci-continue-on-error"), &["--only", "loop", "--format", "json"]);
    let v = json(&out);
    assert_eq!(v["results"].as_array().unwrap().len(), 4);
    assert!(v["results"].as_array().unwrap().iter().all(|r| r["category"] == "loop"));
    assert_eq!(v["categories"].as_object().unwrap().len(), 1);
    assert_eq!(code(&out), 0, "VER-004 must not affect the exit code");
}

// ---------------------------------------------------------------- AT-01

#[test]
fn at01_registry() {
    let mut ids: Vec<&str> = RULES.iter().map(|r| r.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 43);
    let counts: Vec<usize> = Category::ALL.iter().map(|c| RULES.iter().filter(|r| r.category == *c).count()).collect();
    assert_eq!(counts, [10, 7, 4, 6, 8, 4, 4]);
    let criticals: Vec<&str> = RULES.iter().filter(|r| r.severity == Severity::Critical).map(|r| r.id).collect();
    assert_eq!(criticals, ["CTX-002", "VER-004", "VER-006", "GRD-002", "GRD-006", "LOP-001"]);
}

// ---------------------------------------------------------------- AT-08

#[test]
fn at08_byte_identical_json_across_paths_and_creation_order() {
    let files = [
        ("AGENTS.md", "# Agents\n@docs/a.md\n"),
        ("docs/a.md", "a"),
        ("package.json", r#"{"scripts":{"test":"vitest run"}}"#),
        ("specs/b.md", "- **B-1** b\n"),
        ("specs/a.md", "- **A-1** a\n  - Verify: x\n"),
        (".github/workflows/z.yml", "on: push\njobs:\n  t:\n    steps:\n      - run: npm test\n"),
        (".github/workflows/a.yml", "on: [pull_request]\njobs:\n  t:\n    steps:\n      - run: cargo test\n"),
    ];
    let forward = Repo::new();
    for (p, c) in files {
        forward.write(p, c);
    }
    let backward = Repo::new();
    for (p, c) in files.iter().rev() {
        backward.write(p, c);
    }
    let a = forward.cli(&["--format", "json"]);
    let b = backward.cli(&["--format", "json"]);
    assert_eq!(a.stdout, b.stdout);
    assert!(a.stderr.is_empty(), "no logs or progress");
    let text = stdout(&a);
    assert!(!text.contains(&*forward.path().to_string_lossy()));
    assert!(!text.contains('\u{1b}'), "no decoration");
}

// ---------------------------------------------------------------- the bundled example

#[test]
fn bundled_ready_example_passes_every_rule() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/ready");
    let report = harness_doctor::diagnose(&path, &Default::default()).unwrap();
    let not_pass: Vec<_> =
        report.results.iter().filter(|r| r.status != Status::Pass).map(|r| (r.id, r.status)).collect();
    assert!(not_pass.is_empty(), "{not_pass:?}");
    assert_eq!(report.summary.score, Some(100));
}

#[test]
fn every_fail_and_unknown_explains_how_to_fix() {
    let repos = [
        Repo::new(),
        Repo::new().file("package.json", "{").file("Cargo.toml", "[workspace]\n"),
        Repo::new().file(".github/workflows/a.yml", ": : :").file(".claude/settings.json", "[]"),
        Repo::new().file("AGENTS.md", "---\n").file(".harness/workflows/w.md", "---\nloop_frames: 3\n---\n"),
        Repo::new().file("specs/a.md", "- **A-1** x\n- **A-1** y\n").file(".claude/skills/a/SKILL.md", "x"),
    ];
    for repo in &repos {
        for r in repo.all().results {
            match r.status {
                Status::Fail | Status::Unknown => {
                    let fix = r.remediation.as_deref().unwrap_or("");
                    assert!(fix.chars().count() > 10, "{} lacks a remediation", r.id);
                    assert!(!r.message.is_empty());
                }
                Status::Pass | Status::Na => assert!(r.remediation.is_none()),
            }
        }
    }
}
