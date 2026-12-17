<p align="center">
  <img src="assets/banner.svg" alt="harness-doctor — Static, read-only readiness linter for AI-agent repositories" width="100%">
</p>

<p align="center">
  <b>Check your AI coding harness statically — before handing over the keyboard.</b>
</p>

<p align="center">
  <a href="https://github.com/karamage/harness-doctor/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/karamage/harness-doctor/actions/workflows/ci.yml/badge.svg"></a>
  <a href="Cargo.toml"><img alt="Rust 1.75+" src="https://img.shields.io/badge/rust-1.75%2B-orange"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue"></a>
  <a href="docs/rules.en.md"><img alt="43 Rules across 7 Areas" src="https://img.shields.io/badge/rules-43%20across%207%20areas-38bdf8"></a>
  <a href="#security-and-privacy"><img alt="Read-Only · Zero Network" src="https://img.shields.io/badge/mode-read--only%20%C2%B7%20zero%20network-10b981"></a>
  <a href="README.ja.md"><img alt="日本語" src="https://img.shields.io/badge/README-日本語-red"></a>
</p>

<p align="center">
  <a href="https://karamage.github.io/harness-doctor/">Website &amp; Rule Explorer</a> ·
  <a href="#why-harness-doctor">Why</a> ·
  <a href="#how-it-compares">Comparison</a> ·
  <a href="#installation">Install</a> ·
  <a href="#quickstart">Quickstart</a> ·
  <a href="#interactive-ide-cc-harness-studio">IDE</a> ·
  <a href="#the-43-rules-across-7-areas">43 Rules</a> ·
  <a href="#output-formats">SARIF &amp; Fix Prompts</a> ·
  <a href="#github-actions-integration">GitHub Actions</a> ·
  <a href="#cli-options-scoring--exit-codes">CLI &amp; JSON</a> ·
  <a href="#security-and-privacy">Security</a> ·
  <a href="docs/rules.en.md">Rule Reference</a>
</p>

---

# Harness Doctor

**A static, read-only CLI linter for AI-agent-ready repositories — check your harness before handing over the keyboard.**

Think of `harness-doctor` as an **`AGENTS.md` / `CLAUDE.md` / `SKILL.md` validator**, **GitHub Actions CI checker**, and **Claude Code guardrails linter** unified into one offline Rust binary for **harness engineering**. It audits **7 areas** with **43 deterministic rules** — covering instructions, path-scoped rule files, lockfiles and runtime pins, verifiable specs, CI test gates, `.claude/settings.json` hooks and permissions, MCP server definitions, plain-text secrets, `CODEOWNERS`, autonomous loop limits, and CI observability. Every finding includes a repo-relative path, line or field location, a concrete fix, and an explicit list of what could *not* be statically verified.

<div align="center">
<img src="assets/demo-terminal.svg" alt="harness doctor catching VER-004 continue-on-error: true in GitHub Actions" width="90%">
</div>

> **Output language:** CLI flags, rule IDs (`CTX-002`, `VER-004`, ...), statuses (`pass`/`fail`/`unknown`/`na`), categories, severities, evidence paths, and all `harness-doctor/v1` JSON keys are English and locale-independent. Human-readable terminal prose (`message`, `title`, `remediation`) is currently in Japanese — English localization PRs and issues are welcome.

Even when your CI workflow calls `npm test`, if that step (or its parent job) sets `continue-on-error: true` — or pipes it through `| tee test.log` without `pipefail` — `harness-doctor` reports **both facts**: tests are invoked (`VER-003` pass) and failures are silently lost (`VER-004` / `VER-006` critical fail). It never guesses whether tests actually pass, whether branch protection is enabled, or whether an agent should be trusted with autonomy.

Results go wherever you work: a terminal report, deterministic JSON, **SARIF for GitHub code scanning**, **inline PR annotations**, a Markdown job summary, or a **copy-paste fix prompt** you can hand straight to Claude Code or Codex.

---

## Why Harness Doctor?

Teams adopting **Claude Code**, **Codex**, **Cursor**, and autonomous coding workflows run into the same silent harness failures:

- **Instructions the agent never reads**: You keep rules in `AGENTS.md`, but Claude Code skips `AGENTS.md` whenever a `CLAUDE.md` exists — unless `CLAUDE.md` imports it with a bare `@AGENTS.md`, not one wrapped in backticks (`CTX-006`). Codex silently truncates instruction files past 32 KiB (`CTX-007`).
- **Broken context**: `AGENTS.md` or `CLAUDE.md` references `@docs/architecture.md` that was moved weeks ago (`CTX-002`), links to files that no longer exist (`CTX-008`), or tells the agent to run `npm run typecheck` after the script was renamed (`ENV-005`) — or `npm install` in a pnpm repository (`ENV-006`).
- **False-green CI**: Tests exist, but `continue-on-error: true`, `|| true`, or a pipe without `pipefail` lets broken PRs pass (`VER-004`, `VER-006`), or workflows never trigger on `pull_request` (`VER-005`).
- **Unsafe or broken guardrails**: `.claude/settings.json` invokes a hook script that does not exist (`GRD-002`), grants wildcard `Bash(*)` (`GRD-003`), or ships `bypassPermissions` / `danger-full-access` to everyone who clones the repo (`GRD-005`). A GitHub token sits in plain text in `.mcp.json` (`GRD-006`), an MCP server still uses deprecated SSE or an archived reference package (`GRD-007`), and nobody owns the CI files an agent could rewrite to pass its own checks (`GRD-008`).
- **Unbounded autonomous loops**: Workflow frames or worker specs omit `max_iterations` (`LOP-001`), `exit_condition` (`LOP-002`), or `escalation_target` (`LOP-003`).

### How It Compares

| Capability | **harness-doctor** | Markdown-only `AGENTS.md` linters | LLM-based repo scorers |
|---|:---:|:---:|:---:|
| Covers all 7 harness layers (Context, Env, Specs, CI, Guardrails, Loops, Observability) | **Yes (43 rules)** | Context only | Varies |
| Cross-checks docs against reality (scripts, Makefile targets, lockfiles, link targets) | **Yes** | Rarely | Varies |
| SARIF, GitHub annotations, baseline for existing findings | **Yes** | Rarely | No |
| Copy-paste fix prompt for coding agents, built without an LLM | **Yes** | No | Uses an LLM |
| Zero network, zero LLM API calls, zero telemetry | **Yes** | Usually | No |
| Strictly read-only (never executes hooks, builds, or `git`) | **Yes** | Yes | Often runs tools |
| Distinguishes **`unknown`** (unreadable / symlink / complex shell) from **`fail`** | **Yes** | No | No |
| Byte-identical deterministic JSON (`harness-doctor/v1`) for CI diffs | **Yes** | Rarely | No |
| Zero content leakage (never prints file contents, secrets, or absolute paths) | **Yes** | Varies | No |

---

## Core Guarantees

1. **Strictly read-only, zero execution** — Makes zero network requests, zero LLM calls, zero telemetry, zero subprocess invocations (no `git`, no builds, no hooks), and zero file writes or caches. Works without config files and even outside Git repositories.
2. **Never pretends the unknown is missing** — Symlinks, files over 1 MiB, invalid YAML, or complex shell pipelines are reported as `unknown` with an explicit reason — never silently treated as absent.
3. **Built for CI diffing** — Rule IDs are never reused for a different meaning. Identical inputs and flags produce byte-identical JSON with no timestamps and no absolute paths, making pre/post-fix comparisons trivial.
4. **Zero content leakage** — Outputs only repository-relative paths, line numbers, and structured field paths (such as `jobs.test.steps[0].run`). Never prints file bodies, full commands, env values, credentials, or raw parser error text.

---

## Installation

Requires **Rust 1.75+** (verified on Rust 1.75 MSRV and stable).

### Install via Cargo

```sh
cargo install --git https://github.com/karamage/harness-doctor --locked
harness --version
```

### Build from Source

```sh
git clone https://github.com/karamage/harness-doctor.git
cd harness-doctor
cargo build --release --locked
./target/release/harness --version
```

To install from a local clone onto your `PATH`:

```sh
cargo install --path . --locked
```

Once dependencies are fetched, building, diagnosing, and running tests work completely offline.

---

## Quickstart

```sh
# Diagnose the current directory
harness doctor

# Inspect a single area in detail (including pass and na rules)
harness doctor ./my-app --only verification --verbose

# Try it against the bundled 43/43 reference repository
harness doctor examples/ready --verbose

# Hand the findings to your coding agent as a ready-made task
harness doctor . --format prompt | pbcopy

# Read a rule's exact conditions offline
harness explain VER-006

# CI gate: exit 1 on any warning/critical fail or any unknown
harness doctor . --format json --fail-on warning --require-complete > doctor.json

# Report-only mode: keep critical findings in output, always exit 0
harness doctor . --fail-on never

# Adopt on an existing repo: accept today's findings, fail only on new ones
harness doctor . --format json --fail-on never > .harness-baseline.json
harness doctor . --baseline .harness-baseline.json --fail-on warning
```

---

## Interactive IDE: CC Harness Studio

Prefer to fix findings visually? **[CC Harness Studio](https://github.com/karamage/cc-harness-studio#10-harness-doctor-ide--7-area-43-rule-static-readiness-check)** embeds harness-doctor `v0.2.0` as its **Doctor** view. It runs the same 43 rules — still static, read-only, and offline — and adds an editing workflow on top of the report:

- **Live score and 7-area scorecard** that updates as you edit files or switch repositories
- **Evidence inspector**: click `AGENTS.md:22` or a field like `mcpServers.postgres.args[1]` to jump to the highlighted line in an embedded editor
- **Quick Fixes and Fix All** for fixable rules (`CTX-001/003/005/006/010`, `SPC-001/002/004`, `GRD-003/005`, `LOP-001/002/003`, `OBS-001`), applied only after a diff review and with a snapshot to roll back
- **Baseline diff** that marks each finding as new, known, or resolved
- **Exports**: fix prompts (whole report or one rule), `harness-doctor/v1` JSON, SARIF, Markdown, GitHub annotations, and a GitHub Actions YAML that matches your scope and skip settings

<p align="center">
  <a href="https://github.com/karamage/cc-harness-studio#10-harness-doctor-ide--7-area-43-rule-static-readiness-check"><img src="site/assets/studio-doctor.jpg" alt="CC Harness Studio Doctor view: 7-area scorecard, finding list, and CTX-002 evidence highlighted on line 22 of AGENTS.md" width="880"></a>
</p>

The same checks are also available headlessly as `cc-harness-studio doctor <PATH>`. Use the `harness` binary from this repository when all you need is CI or a terminal.

---

## The 43 Rules Across 7 Areas

See the full specification — pass/fail/`na`/`unknown` conditions and remediation guidance for every rule — in **[docs/rules.en.md](docs/rules.en.md)** ([日本語版](docs/rules.md)).

| Area | Rules | What Is Checked |
|---|---|---|
| **context** | `CTX-001`–`010` | Non-empty `AGENTS.md` / `CLAUDE.md`, valid `@docs/foo.md` references, `SKILL.md` front matter (`name` & `description`), unique skill names, duplicate instruction detection, Claude Code actually loading `AGENTS.md`, 32 KiB instruction budget, broken relative links, `.claude/rules` / `.cursor/rules` / `.github/instructions` front matter, a documented verification command |
| **environment** | `ENV-001`–`007` | Root `package.json` & `Cargo.toml` syntax, lockfiles (`package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`, `bun.lock*`, `Cargo.lock`), single package manager consistency, README/instruction setup commands, documented `npm run` / `make` targets that really exist, install commands matching the lockfile, pinned Node.js / Rust versions |
| **specification** | `SPC-001`–`004` | Non-empty spec files, `- **ABC-001**` requirement ID declarations, duplicate ID detection, verification bindings (`Verify:`, `Bind:`, `Trace:`, etc.) |
| **verification** | `VER-001`–`006` | Standard test entrypoints, valid GitHub Actions workflows, CI test invocations, `continue-on-error` detection on test steps/jobs, `pull_request` trigger, test failures swallowed by `\|\| true` or a pipe without `pipefail` |
| **guardrails** | `GRD-001`–`008` | `.claude/settings.json` structure, local hook command script existence, overly broad `permissions.allow` (`*`, `Bash`, `Bash(*)`), `CODEOWNERS` presence, `bypassPermissions` / `--dangerously-skip-permissions` / Codex `danger-full-access`, plain-text credentials, MCP server hygiene (transport, plain HTTP, SSE, archived servers, misplaced config), `CODEOWNERS` covering CI and agent instructions |
| **loop** | `LOP-001`–`004` | Positive integer `max_iterations`, non-empty `exit_condition`, `escalation_target`, and bounded `stuck_threshold` (`<= max_iterations`) |
| **observability** | `OBS-001`–`004` | Loop `progress_file`, CI artifact upload (`actions/upload-artifact@*`), `$GITHUB_STEP_SUMMARY` usage, named/identified test steps |

### The 6 `critical` Blockers

| Rule | Why It Is Critical |
|---|---|
| **`CTX-002`** | Broken `@path.md` reference in `AGENTS.md` / `CLAUDE.md` — agents start from missing or wrong context |
| **`VER-004`** | `continue-on-error: true` on a test step or parent job — broken tests silently look green in CI |
| **`VER-006`** | `npm test \|\| true` or `cargo test \| tee log` without `pipefail` — the step succeeds even when tests fail |
| **`GRD-002`** | Claude Code hook points to a missing local script — safety hook fails silently or breaks execution |
| **`GRD-006`** | A token or private key in plain text in agent config, MCP config, Skills, or CI — every clone and every agent context gets it (the value is never printed) |
| **`LOP-001`** | Autonomous loop frame or worker omits a positive integer `max_iterations` — no declared iteration cap |

Browse **[examples/ready](examples/ready)** for a minimal repository that passes all 43 rules out of the box. Run `harness rules` for the full list and `harness explain <ID>` for any rule's exact conditions.

---

## GitHub Actions Integration

### With the bundled action

Annotates the PR, writes a Markdown report to the job summary, uploads SARIF to code scanning, and fails on `critical` findings. The release binary is verified against `SHA256SUMS.txt`; other platforms fall back to `cargo install`.

```yaml
name: harness-doctor

on: [pull_request]

permissions:
  contents: read
  security-events: write # only for sarif: true

jobs:
  doctor:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: karamage/harness-doctor@v0.2.0
        with:
          fail-on: warning          # critical (default) | warning | never
          sarif: true               # GitHub code scanning alerts
          args: --require-complete  # any extra `harness doctor` flags, except --format
```

Outputs: `score`, `critical-failures`, `report` (JSON path) and `sarif-file`.

### With cargo

Fail PRs on `critical` findings while archiving the deterministic `harness-doctor/v1` JSON report as an artifact:

```yaml
name: harness-doctor

on: [pull_request]

permissions:
  contents: read

jobs:
  doctor:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - name: Install harness-doctor
        run: cargo install --git https://github.com/karamage/harness-doctor --locked
      - name: Diagnose repository
        run: harness doctor . --format json --fail-on critical > doctor.json
      - name: Annotate and summarize
        if: always()
        run: |
          harness doctor . --format github --fail-on never
          harness doctor . --format markdown --fail-on never >> "$GITHUB_STEP_SUMMARY"
      - uses: actions/upload-artifact@v4
        if: always()
        with:
          name: harness-doctor-report
          path: doctor.json
```

Downstream automation should branch on `id` and `status` rather than `message` prose. Tool/invocation errors return exit code `2`, cleanly separated from diagnostic findings (exit code `1`).

---

## Output Formats

| `--format` | For | Notes |
|---|---|---|
| `human` | Terminal (default) | Grouped by status; `--verbose` adds `pass` / `na` and all evidence |
| `json` | Automation, diffs | `harness-doctor/v1`, byte-identical for identical inputs |
| `sarif` | GitHub code scanning, IDEs | SARIF 2.1.0; `fail` → error / warning / note by severity, `unknown` → note; stable `partialFingerprints`; `baselineState` with `--baseline` |
| `github` | GitHub Actions logs and PR diffs | One `::error` / `::warning` / `::notice` per finding |
| `markdown` | PR comments, `$GITHUB_STEP_SUMMARY` | Summary table, findings with evidence and fixes, collapsible passes |
| `prompt` | Claude Code, Codex, Cursor | A ready-to-paste task: ground rules, then each finding with evidence, fix and `harness explain` pointer. Built from the report alone — no LLM involved |

Every format carries the same evidence and nothing more: no file contents, values, or absolute paths.

## CLI Options, Scoring & Exit Codes

### Commands

| Command | Description |
|---|---|
| `harness doctor [PATH]` | Diagnose a repository |
| `harness rules [--format json]` | List all rules with category and severity |
| `harness explain <RULE_ID>` | Print a rule's pass / `na` / `unknown` conditions and how to fix it, offline |

### Options

| Option | Description |
|---|---|
| `PATH` | Directory to diagnose (defaults to `.`; never climbs to a parent Git root) |
| `--format <FORMAT>` | `human` (default), `json`, `sarif`, `github`, `markdown`, or `prompt` |
| `--only <AREA>` | Restrict to one area: `context`, `environment`, `specification`, `verification`, `guardrails`, `loop`, or `observability` |
| `--fail-on critical\|warning\|never` | Minimum failing severity that triggers exit code `1` (default: `critical`; `warning` includes `critical`) |
| `--require-complete` | Exit `1` if any selected rule is `unknown` (takes precedence over `--fail-on never`) |
| `--min-score <N>` | Exit `1` if `score` is below `N` (0–100) |
| `--skip <ID>` | Leave rules out of the report entirely (repeatable or comma-separated; unknown IDs exit `2`) |
| `--baseline <FILE>` | A previous `--format json` report: `fail` / `unknown` results already in it — same rule, status and evidence paths and fields (line numbers are ignored) — do not affect the exit code, annotations, or prompt. The report itself is unchanged |
| `--verbose` | Show `pass` and `na` rules plus all evidence in human output (JSON always includes everything) |

Color is enabled only when writing to a TTY and disabled when `NO_COLOR` is set.

### Statuses & Scoring

Each rule yields one status: `pass`, `fail`, `unknown` (target present, insufficient static information, always accompanied by a reason), or `na` (mechanism not used / out of scope).

```text
applicable = pass + fail + unknown
score      = floor(100 * pass / applicable)            # static check satisfaction
coverage   = floor(100 * (pass + fail) / applicable)   # statically decidable share
```

- `na` is excluded from the denominator. When `applicable == 0`, both `score` and `coverage` are `null`.
- Unweighted rule counts; multiple findings within one rule count as 1 rule.
- `score` measures static harness satisfaction — **not** test pass rate, code quality, or permission for autonomous execution. `autonomy_level` is intentionally `null` in v0.1.

### Exit Codes

Evaluated top-to-bottom (first match wins):

| Condition | Exit Code | Output |
|---|---:|---|
| Valid `--help` or `--version` | `0` | Help or version on stdout |
| Usage error, missing/non-directory/unreadable root, or internal error | `2` | Empty stdout; concise reason on stderr |
| `--require-complete` set and any rule is `unknown` (not in `--baseline`) | `1` | Complete report |
| Any `fail` matches `--fail-on` severity (not in `--baseline`) | `1` | Complete report |
| `--min-score` set and `score` is below it | `1` | Complete report |
| Otherwise | `0` | Complete report |

Individual broken or unreadable files inside the repository never cause exit code `2` — they become structured `fail` or `unknown` results inside the report.

<details>
<summary><strong>JSON v1 Schema (<code>harness-doctor/v1</code>) example</strong></summary>

Schema ID: `harness-doctor/v1`. Key names, types, enum values, ordering, and aggregation rules are fixed contractually; breaking changes bump the major schema version.

```json
{
  "schema": "harness-doctor/v1",
  "version": "0.2.0",
  "mode": "static",
  "scope": ["loop"],
  "autonomy_level": null,
  "summary": { "pass": 2, "fail": 1, "unknown": 0, "na": 1, "critical_failures": 0, "score": 66, "coverage": 100 },
  "categories": { "loop": { "pass": 2, "fail": 1, "unknown": 0, "na": 1, "critical_failures": 0, "score": 66, "coverage": 100 } },
  "results": [
    {
      "id": "LOP-003", "category": "loop", "severity": "warning", "status": "fail",
      "title": "人への引き継ぎ先", "message": "人への引き継ぎ先が未記載です。",
      "evidence": [{ "path": ".harness/workflows/fix.md", "line": null, "field": "loop_frames[0].escalation_target" }],
      "remediation": "上限到達時に誰へ何を渡すかを記述してください。"
    }
  ]
}
```

- `results` are sorted by status (`fail`, `unknown`, `pass`, `na`), then severity, then rule `id`.
- `evidence` is sorted by `path`, `line`, `field` ascending (`null` last).
- `remediation` is always a string for `fail`/`unknown`, and always `null` for `pass`/`na`.

</details>

<details>
<summary><strong>Supported Ecosystem &amp; File Surfaces (v0.2)</strong></summary>

| Surface | Files Inspected in v0.2 |
|---|---|
| Instructions | Root `AGENTS.md`, `CLAUDE.md` (a `CLAUDE.md -> AGENTS.md` symlink is recognized from its link text, never followed) |
| Path-scoped rules | `.claude/rules/**/*.md`, `.cursor/rules/**/*.mdc`, `.github/instructions/**/*.instructions.md` |
| Skills | `.claude/skills/*/SKILL.md`, `.agents/skills/*/SKILL.md` |
| Languages | Root `package.json` (`npm`, `pnpm`, `yarn`, `bun`) and `Cargo.toml`; root `Makefile` targets |
| Runtime pins | `.nvmrc`, `.node-version`, `.tool-versions`, `mise.toml`, `rust-toolchain(.toml)`, `engines`, `volta`, `rust-version` |
| Specifications | `spec.md`, `SPEC.md`, `specs/**/*.md`, `docs/specs/**/*.md` |
| CI | GitHub Actions `.github/workflows/*.yml`, `*.yaml` |
| Guardrails | `.claude/settings.json`, `.codex/config.toml`, `CODEOWNERS` (`.github/`, root, `docs/` — first match) |
| MCP | `.mcp.json`, `.cursor/mcp.json`, `.vscode/mcp.json`, `[mcp_servers]` in `.codex/config.toml` |
| Loops | `.harness/workflows/*.md` (`loop_frames`), spec front matter (`worker`) |

Tested in CI on Linux (`ubuntu-latest`) and macOS (`macos-latest`).

</details>

---

## Security and Privacy

- **100% local, zero telemetry**: No outbound connections, no analytics, no external binaries.
- **Strict scan allowlist & exclusions**: Never traverses `.git`, `node_modules`, `target`, `dist`, `vendor`, `.next`, or `.venv`.
- **Secret files never opened**: `.env`, `.env.*`, `*.pem`, `*.key`, and `*.local.*` are never opened even if referenced. Lockfiles, `@` reference targets, and hook scripts are only `lstat`-checked as regular files inside the root — never read or executed.
- **Symlink & boundary safety**: Only the root argument is canonicalized; symlinks below the root are never followed. For a root `CLAUDE.md` / `AGENTS.md` symlink, only the link text is read to recognize the `CLAUDE.md -> AGENTS.md` pattern. Nothing outside the root or in user home/global Git config is read.
- **Terminal & output safety**: Control characters and bidirectional text overrides (bidi) in paths are escaped. Output never contains file contents, commands, env vars, credentials, absolute paths, or raw parser errors.
- **Bounded resource limits**: 1 MiB per file, 32 MiB total read, 2,000 candidate files, depth 12. Anything exceeding limits is surfaced as `unknown` with a reason.

See [SECURITY.md](SECURITY.md) for our threat model and vulnerability reporting process.

## Honest Limitations

Static analysis has clear boundaries. v0.2 explicitly does **not** evaluate:

- Whether tests actually pass, are meaningful, or how fast/expensive they are.
- Semantic contradictions in natural language (`CTX-005` only detects near-identical duplication between `AGENTS.md` and `CLAUDE.md`).
- Every possible secret: `GRD-006` recognizes well-known token formats with low false-positive rates, not arbitrary passwords. It is a tripwire, not a replacement for a dedicated secret scanner.
- Whether an MCP server is trustworthy, or what a hook script does: servers are never started and scripts are never read.
- Live GitHub settings such as branch protection, required checks, CODEOWNERS enforcement, or effective runtime permissions.
- Non-Node/Rust ecosystems (beyond documented test commands and Makefile targets), non-GitHub Actions CI, per-package monorepo checks, or user-global configs.
- Shell interpretation: CI `run` lines are matched token-by-token without executing or parsing shells. Compound lines (`npm ci && npm test`, pipes, redirects, variable expansion) are marked complex and surfaced as `unknown` if needed. Place test commands on standalone lines (`run: npm test` or `run: cargo test --locked`) for reliable detection.

---

## Use as a Rust Library

The diagnostic engine is exposed as the `harness_doctor` crate with a pure unidirectional pipeline (`scan → facts → rules → report → render`):

```rust
use harness_doctor::{diagnose, exit_code, render, Category, FailOn, Options};

let options = Options { scope: vec![Category::Verification], ..Options::default() };
let report = diagnose("./my-app".as_ref(), &options)?;
for result in &report.results {
    println!("{} {:?}", result.id, result.status);
}
print!("{}", render::json(&report));
let code = exit_code(&report, FailOn::Critical, false);
```

---

## Contributing & Development

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
./target/release/harness doctor . --verbose --fail-on warning --require-complete
```

Read [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md) for architecture details and how to propose or implement new rules. Acceptance test mappings live in [specs/acceptance.md](specs/acceptance.md). This repository runs `harness doctor` on itself in CI on every push and PR.

## License

[MIT](LICENSE)
