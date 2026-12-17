# Rule Reference (v0.2, 43 Rules)

> **English** · [日本語](rules.md) · [Back to README](../README.md)

Each rule emits exactly one result. Multiple violations for the same rule are grouped into that result's `evidence` array. Rule IDs are stable and never reused for a different meaning in future releases. Rules added in v0.2 are marked † in the tables. Every rule is also available offline with `harness explain <ID>` (Japanese text).

## Shared Evaluation Semantics

- **Universal ("all") rules**: A single confirmed counterexample yields `fail`. If there is no counterexample and any unreadable input remains, the result is `unknown`.
- **Existential ("any") rules**: A single confirmed positive match yields `pass`. If there is no positive match and any unreadable input remains, the result is `unknown`.
- **Unreadable inputs are never treated as absent**: Symlinks, files exceeding 1 MiB, invalid UTF-8, permission errors, or syntax errors are always reported as `unknown` with an explicit reason in `message`.
- **Syntax vs. dependent rules**: Rules that specifically validate file syntax emit `fail` on malformed files; downstream rules that depend on the file's parsed contents emit `unknown`. When no CI workflow exists, `VER-002` is `fail` and `VER-003`–`VER-006` are `na`.

"Non-empty" means at least one character after trimming leading and trailing whitespace. Markdown body checks exclude leading YAML front matter (starting with `---` and closed by a matching `---` line). An unclosed front matter block is treated as invalid syntax.

---

## `context` — Instructions & Agent Skills

| ID | Severity | `pass` Condition | `na` Condition | Typical `unknown` Causes |
|---|---|---|---|---|
| `CTX-001` | `warning` | At least one of `AGENTS.md` or `CLAUDE.md` has a non-empty body | None (missing both is `fail`) | Instruction file unreadable or unclosed front matter |
| `CTX-002` | `critical` | Every `@docs/foo.md` reference in instruction files resolves to a regular file inside the repo root | No references present | Target path traverses a symlink |
| `CTX-003` | `warning` | Every `SKILL.md` front matter has non-empty string `name` and `description` | No skills present | `SKILL.md` unreadable |
| `CTX-004` | `warning` | Skill `name` values (trimmed) are unique across all skills | Fewer than 2 skills | Any skill name unreadable |
| `CTX-005` | `info` | `AGENTS.md` and `CLAUDE.md` are not substantively identical | Either file is missing or has an empty body | Instruction file unreadable |
| `CTX-006`† | `warning` | `CLAUDE.md` imports `@AGENTS.md` outside backticks, or is substantively identical to it | Either file is missing | `CLAUDE.md` unreadable or unclosed front matter |
| `CTX-007`† | `warning` | Every instruction file is at most 32 KiB (32,768 bytes) | No instruction files | Unreadable for a reason other than exceeding 1 MiB |
| `CTX-008`† | `warning` | Every relative Markdown link in instruction files and `SKILL.md` resolves to an existing file or directory | No relative links | Target is a symlink, outside the root, or contains `%` / `\` |
| `CTX-009`† | `warning` | Every path-scoped rule file has closed front matter and a correctly typed scope key | No rule files | Rule file unreadable |
| `CTX-010`† | `warning` | At least one instruction file contains a test or verification command | No instruction files | Instruction files unreadable and no positive match |

- **`CTX-002` token matching**: Outside fenced code blocks, whitespace-delimited tokens matching `^@[A-Za-z0-9_./-]+[.]md$` are checked. Backtick-quoted examples like `` `@docs/foo.md` `` are ignored. Absolute paths and `..` paths escaping the repo root immediately `fail` without inspecting outside paths. References are not expanded recursively. Evidence records only the line number in the instruction file — never the raw reference string.
- **`CTX-005` comparison**: Strips empty lines and trims each remaining line before comparing sequences. Keeping `CLAUDE.md` as `@AGENTS.md` (referencing the canonical file) passes. Semantic contradictions are not evaluated.
- **`CTX-006` Claude Code import**: Claude Code does not load `AGENTS.md` automatically when a `CLAUDE.md` exists, so a repository with both needs a bare `@AGENTS.md` import in `CLAUDE.md`. Tokens are matched as in `CTX-002` (`@./AGENTS.md` counts). An `@AGENTS.md` inside backticks or a code fence is literal text to Claude Code and fails with that line as evidence. A full copy passes here; `CTX-005` reports the duplication.
- **`CTX-007` budget**: 32 KiB is Codex CLI's default `project_doc_max_bytes`; content past it is silently dropped. A file over the 1 MiB read limit is certainly over budget and fails.
- **`CTX-008` links**: Inline links `[text](path)`, images `![alt](path)` and reference definitions `[id]: path` outside code fences and code spans. `#fragment` and `?query` are stripped. URLs with a scheme, pure `#anchors` and `mailto:` are ignored. A leading `/` resolves from the repo root (as GitHub renders it); other paths resolve from the document's directory. Targets are only `lstat`-ed. Evidence is the line number only, never the destination.
- **`CTX-009` rule files**:

| Location | Scope key | Expected type |
|---|---|---|
| `.claude/rules/**/*.md` | `paths` | string or list of strings |
| `.github/instructions/**/*.instructions.md` | `applyTo` | string or list of strings |
| `.cursor/rules/**/*.mdc` | `globs`, `alwaysApply` | `globs` free-form, `alwaysApply` `true` or `false` |

  Front matter in `.claude/rules` and `.github/instructions` is parsed as YAML, so an unquoted `paths: **/*.ts` is a YAML alias error and fails. Cursor `.mdc` files conventionally use unquoted globs, so they are read as `key: value` lines and only `alwaysApply` is checked. A file without front matter is an always-on rule and passes.
- **`CTX-010` verification commands**: Lines in code fences, prose lines and inline code spans whose first tokens are, e.g., `npm|pnpm|yarn|bun test` or `run test*|check*|verify*|ci*`, `cargo test|nextest|check|clippy`, `make|just|task|mise test*|check*|verify*|ci*`, `pytest`, `python -m pytest`, `go test`, `deno test`, `mvn test`, `gradle test`, `dotnet test`, `bundle exec rspec`, `pre-commit run`, linters such as `ruff check`, `eslint`, `tsc --noEmit`, and scripts invoked by a path whose file name contains test/check/verify/lint/validate (`./scripts/verify.sh`, `python tools/lint.py`). npm-style and `make`-style names may also start with `lint`, `validate` or `typecheck`. Without a documented check, an agent has to guess when its change is done.
- **Remediation summary**: Place build/test commands, layout, and constraints in `AGENTS.md` (`CTX-001`); fix or create missing `@path.md` targets (`CTX-002`); add front matter with `name` and a clear usage `description` to every `SKILL.md` (`CTX-003`); deduplicate skill names (`CTX-004`); keep one instruction file canonical and make the other a pointer plus tool-specific deltas (`CTX-005`); start `CLAUDE.md` with a bare `@AGENTS.md` line (`CTX-006`); move details to `docs/` or path-scoped rules and keep an index (`CTX-007`); point links at the moved files (`CTX-008`); quote scope globs or use a list (`CTX-009`); document the test/lint command to run after a change (`CTX-010`).

---

## `environment` — Development Environment

| ID | Severity | `pass` Condition | `na` Condition | Typical `unknown` Causes |
|---|---|---|---|---|
| `ENV-001` | `warning` | All present root manifests (`package.json` as JSON object, `Cargo.toml` as TOML) parse cleanly | None | Neither manifest exists (ecosystem unsupported in v0.1), or manifest unreadable |
| `ENV-002` | `warning` | Node.js has one of `package-lock.json`, `npm-shrinkwrap.json`, `pnpm-lock.yaml`, `yarn.lock`, `bun.lock`, `bun.lockb`; Rust has `Cargo.lock` | Neither language detected | Lockfile is a symlink |
| `ENV-003` | `warning` | Node.js lockfiles belong to a single package manager family and match `packageManager` if set | No Node.js or no lockfile | `packageManager` specifies a manager other than `npm`, `pnpm`, `yarn`, or `bun` |
| `ENV-004` | `info` | `README.md`, `README.ja.md`, or an instruction file contains a setup command for each detected language | No supported language detected | Docs unreadable |
| `ENV-005`† | `warning` | Every documented `<npm\|pnpm\|yarn\|bun> run <name>` and `make <target>` exists at the root | No such command, or neither root `package.json` nor Makefile | Manifest unreadable, Makefile targets not statically decidable |
| `ENV-006`† | `warning` | Documented install commands use the same package manager as the lockfile | No Node.js, no single package manager, or no install command | Instruction file unreadable |
| `ENV-007`† | `info` | Each detected language pins its runtime version in the repository | No supported language | Version file unreadable |

- Language detection checks only the repository root (`package.json` for Node.js, `Cargo.toml` for Rust). If both exist, both must satisfy the rules. Sub-packages are not scanned.
- Lockfiles are checked only for filename and regular-file status — their contents are never read. `package-lock.json` and `npm-shrinkwrap.json` belong to the same `npm` family.
- **`ENV-004` setup lines**: Matches lines (inside or outside code fences) starting with optional whitespace and optional `$ `, followed by `npm ci`, `npm install`, `pnpm install`, `yarn install`, `bun install`, `cargo build`, or `cargo fetch`.
- Note on `ENV-002`: If your library intentionally omits a lockfile by policy, evaluate that finding against your project policy.
- **`ENV-005` stale commands**: Commands are collected as in `CTX-010`. Checks `npm run build`, `pnpm run lint`, `npm|pnpm|yarn test` (against `scripts.test`) and the first target of `make`. Commands scoped to another package (`--workspace`, `--filter`, `-C`, `--prefix`, ...) and `make -C` / `make -f` are skipped. The first of `GNUmakefile`, `makefile`, `Makefile` is read; with `include`, pattern rules or variable target names, a found target still passes but a missing one is `unknown` instead of `fail`. A renamed script left in the docs makes agents retry a failing command.
- **`ENV-006` package manager drift**: The runner from the lockfile (as in `ENV-003`) or `packageManager` is compared with documented `<npm|pnpm|yarn|bun> install` (no package arguments), `<runner> ci` and bare `yarn`. Global installs (`-g`) and `npx` are ignored. Installing with another manager creates a second lockfile and drifts dependency versions.
- **`ENV-007` runtime pins**:

| Language | Accepted pins |
|---|---|
| Node.js | `.nvmrc`, `.node-version`, `nodejs`/`node` in `.tool-versions`, `node` in `mise.toml`/`.mise.toml`, `engines.node` or `volta.node` in `package.json` |
| Rust | `rust-toolchain`, `rust-toolchain.toml`, `rust` in `.tool-versions`, `rust` in `mise.toml`/`.mise.toml`, `package.rust-version` or `workspace.package.rust-version` in `Cargo.toml` |

---

## `specification` — Verifiable Spec Traceability

| ID | Severity | `pass` Condition | `na` Condition | Typical `unknown` Causes |
|---|---|---|---|---|
| `SPC-001` | `warning` | At least one specification file exists with a non-empty body | None | Spec file unreadable |
| `SPC-002` | `warning` | Every non-empty spec file declares at least one requirement ID | No non-empty spec file | Spec file unreadable |
| `SPC-003` | `warning` | Requirement IDs are unique across the entire repository | No requirement declarations | Spec file unreadable |
| `SPC-004` | `warning` | Every requirement declaration has a verification binding | No requirement declarations | Spec file unreadable |

- **Spec locations**: `spec.md`, `SPEC.md`, `specs/**/*.md`, and `docs/specs/**/*.md`.
- **Declaration syntax**: Outside fenced code blocks, lines matching `^\s*[-*+]\s+\*\*([A-Z][A-Z0-9_]*-[0-9]+)\*\*`. Inline mentions like `**CSV-001**` in prose are not counted as declarations.

```markdown
- **CSV-001** Export up to 1,000 rows synchronously.
  - Verify: `npm test -- --test-name-pattern=sync`
- **CSV-002** Queue exports with 1,001 or more rows.
  - Trace: test/queue.test.js
```

- **Verification bindings**: Indented list items before the next declaration, Markdown heading, or EOF starting with `Verify:`, `Bind:`, `Trace:`, `検証:`, `照合:`, or `追跡:` (half-width or full-width colon) with a non-empty value on the same line. `harness-doctor` does not verify whether the referenced test exists or passes and never executes it.

---

## `verification` — Tests & GitHub Actions CI

| ID | Severity | `pass` Condition | `na` Condition | Typical `unknown` Causes |
|---|---|---|---|---|
| `VER-001` | `warning` | Node.js `scripts.test` points to a real test command; Rust `Cargo.toml` defines `[package]` | No supported language | Virtual workspace only, manifest unreadable |
| `VER-002` | `warning` | At least one `.github/workflows/*.yml` or `*.yaml` exists, and all have a top-level mapping with a non-empty `jobs` mapping | None (absence fails as no GitHub Actions detected) | Workflow unreadable |
| `VER-003` | `warning` | At least one workflow `run` step invokes a recognized test command | No CI workflows | Complex shell line, `${{ }}` expression, reusable workflow only, syntax error |
| `VER-004` | `critical` | Every detected test step and its parent job have `continue-on-error` unset or `false` | No test invocation detected | `continue-on-error` is an expression or string |
| `VER-005` | `warning` | At least one workflow containing a test invocation triggers on `pull_request` | No test invocation detected | Test invocation detection itself uncertain |
| `VER-006`† | `critical` | No test line is followed by something that discards its failure | No test invocation detected | Shell that decides the pipe's exit status cannot be determined |

- **`VER-001`**: Fails for Node.js if `scripts.test` is empty, contains npm's default `Error: no test specified`, or trims to `true` or `exit 0`.
- **Test invocation matching**: Inspects `run` line-by-line (ignoring `#` comments), splitting on whitespace. Recognizes `npm|pnpm|yarn|bun` followed by `test` or `run test`, and `cargo test` (additional arguments such as `cargo test --locked` or `npm test -- --coverage` match). Does not match `echo npm test`, `npm test:unit`, or `npm run test:ci`.
- **Complex shell lines**: Lines with pipes, redirects, `&&`, `||`, `;`, variable expansions, or leading env assignments (`CI=1 npm test`) are not shell-parsed. They become `unknown` evidence only when they may hide a test command (e.g., command is `$CMD` or `${{ matrix.cmd }}`, or contains test-like tokens). Exceptions: a test invocation followed only by `2>&1`, or by the `|| true` / pipe tails that `VER-006` judges, still counts as a test invocation.
- **`VER-006` swallowed failures**: Fails when a test invocation is followed by `|| true`, `|| :`, `|| exit 0`, `|| echo ...`, or is piped (`npm test | tee test.log`) under a shell without `pipefail`. GitHub Actions runs steps without `shell` as `bash -e {0}` on Linux/macOS, so a pipe exits with the last command's status; `shell: bash` runs `bash --noprofile --norc -eo pipefail {0}`. The first `shell` of step → job `defaults.run.shell` → workflow `defaults.run.shell` is used: `bash` or anything containing `pipefail` is safe, `sh` or `bash {0}` is not. Without `shell`, a non-Windows `runs-on` is unsafe; Windows (PowerShell by default) or an undecidable expression is `unknown`. A `set -o pipefail` (or `set -euo pipefail`, ...) on an earlier line of the same `run` makes later pipes safe. A trailing `2>&1` alone does not change the exit status, so `cargo test 2>&1` counts as a plain test invocation. `runs-on: ${{ matrix.os }}` is expanded only for plain matrix lists without `include`. Such lines still count as test invocations for `VER-003`, so both facts are reported.
- YAML is parsed under YAML 1.2 Core Schema, so unquoted `on:` is handled as a string key. `on` matches `pull_request` as a scalar, sequence item, or mapping key. Reusable workflows (`jobs.*.uses`) are not followed.

---

## `guardrails` — Claude Settings & Ownership

| ID | Severity | `pass` Condition | `na` Condition | Typical `unknown` Causes |
|---|---|---|---|---|
| `GRD-001` | `warning` | `.claude/settings.json` is a JSON object, and `hooks` / `permissions` (when present) are objects | Settings file absent | Settings file unreadable |
| `GRD-002` | `critical` | Every local script statically referenced by `hooks.<event>[].hooks[]` (`type: "command"`) exists as a regular file inside the repo root | No settings, no hooks, or no local script hooks | Path contains variables/quotes/absolute path, escapes root, malformed array structure |
| `GRD-003` | `warning` | `permissions.allow` contains no trimmed element equal to `*`, `Bash`, or `Bash(*)` | `permissions.allow` absent | `allow` is not an array |
| `GRD-004` | `info` | First matching `CODEOWNERS` has at least one non-comment line with 2+ tokens | None (absence fails) | `CODEOWNERS` unreadable |
| `GRD-005`† | `warning` | Shared settings do not disable permission prompts or the sandbox | Neither `.claude/settings.json` nor `.codex/config.toml` exists | Settings unreadable or invalid |
| `GRD-006`† | `critical` | No credential in a known format appears in plain text in harness inputs | No harness inputs | Input unreadable |
| `GRD-007`† | `warning` | Every MCP server definition has a transport and no insecure or deprecated setting | No MCP configuration | Configuration unreadable |
| `GRD-008`† | `info` | The first `CODEOWNERS` assigns owners to every CI workflow, instruction file and `.claude/settings.json` | No `CODEOWNERS`, or nothing to protect | `CODEOWNERS` unreadable |

- **`GRD-002`**: Checks direct `./path/to/hook.sh` invocations and relative paths immediately following `sh`, `bash`, `node`, or `python3` (simple trailing arguments are allowed). Normal CLI tools like `npx prettier --write .` are ignored. Paths containing variables such as `"$CLAUDE_PROJECT_DIR"/.claude/hooks/x.sh` are reported as `unknown`; use `./.claude/hooks/x.sh` for static verification. Scripts are never read or executed.
- **`GRD-003`**: Reports candidate overly broad permissions in config without claiming effective runtime enforcement.
- **`GRD-004`**: Checks `.github/CODEOWNERS`, `CODEOWNERS`, and `docs/CODEOWNERS` in GitHub's precedence order (first match only). Does not verify branch protection enforcement or user existence.
- **`GRD-005` bypass settings**: `permissions.defaultMode: "bypassPermissions"` in `.claude/settings.json` (ignored from project settings since Claude Code v2.1.257, honored by older versions), hook commands containing `--dangerously-skip-permissions` or `--dangerously-bypass-approvals-and-sandbox`, and `sandbox_mode = "danger-full-access"` at the top level or in `profiles.*` of `.codex/config.toml`. These apply to everyone who clones the repository.
- **`GRD-006` plain-text secrets**: Scans instruction files, `.claude/settings.json`, `.codex/config.toml`, MCP configs, `SKILL.md`, rule files and CI workflows line by line, for low-false-positive formats only: GitHub tokens (`ghp_`, `github_pat_`, ...), `sk-ant-`, `sk-proj-`, AWS access keys (`AKIA`), Slack tokens (`xox[bpas]-`), Google API keys (`AIza`), `glpat-`, `npm_`, `sk_live_` and similar fixed prefixes with minimum lengths, `-----BEGIN ... PRIVATE KEY-----`, and `Authorization: Bearer` followed by a literal. Placeholders such as `xxxx`, `your-token`, `<TOKEN>` or `${VAR}` are skipped. Values are never stored or printed; evidence is file and line only. Secret files such as `.env` are still never opened.
- **`GRD-007` MCP servers** (`mcpServers` in `.mcp.json` / `.cursor/mcp.json`, `servers` in `.vscode/mcp.json`, `[mcp_servers.*]` in `.codex/config.toml`; servers are never started):

| Problem | Condition |
|---|---|
| Structure | Config is not valid JSON, or the server list is not an object |
| No transport | Neither `command` nor `url` |
| Plain HTTP | `url` uses `http://` to a host other than `localhost`, `127.0.0.1`, `::1` |
| SSE | `type: "sse"` or a URL path ending in `/sse` (deprecated; use Streamable HTTP) |
| Archived | Launches an archived reference server such as `@modelcontextprotocol/server-github`, `-postgres`, `-slack` |
| Misplaced | `.claude/mcp.json` exists, which Claude Code does not read (project servers belong in root `.mcp.json`) |

- **`GRD-008` oracle protection**: Checks whether an agent could rewrite its own acceptance criteria unreviewed. Existing CI workflows, instruction files and `.claude/settings.json` must have owners on their last matching `CODEOWNERS` line, using GitHub's rules (later lines win, leading `/` anchors to the root, `**` matches any depth). A file whose last match has no owners counts as unowned. Whether branch protection requires Code Owner review cannot be checked statically.

---

## `loop` — Iteration Limits & Escalation

Inspects `loop_frames` arrays in front matter of `.harness/workflows/*.md` (one frame per element) and specs whose front matter specifies a non-empty `worker` (checking `max_iterations` and `stuck_threshold` in that front matter).

```yaml
loop_frames:
  - max_iterations: 3
    exit_condition: npm test passes
    escalation_target: Hand off failure log and diff to tech lead
    progress_file: .harness/progress/fix.md
```

Only explicitly declared keys are evaluated — no defaults are inferred and Mermaid diagrams are not parsed. If files exist with no loop declarations, rules return `na`; if front matter is malformed, rules return `unknown`.

| ID | Severity | `pass` Condition | `na` Condition |
|---|---|---|---|
| `LOP-001` | `critical` | Every frame and worker explicitly declares a positive integer `max_iterations` | No frames or workers declared |
| `LOP-002` | `warning` | Every frame declares a non-empty `exit_condition` | No frames declared (including worker-only repos) |
| `LOP-003` | `warning` | Every frame declares a non-empty `escalation_target` | No frames declared (including worker-only repos) |
| `LOP-004` | `warning` | Every worker's `stuck_threshold` is a positive integer `<= max_iterations` | No workers declared |

- For `LOP-001`, omitted values, `0`, negative numbers, floats, and strings like `"3"` all `fail`.
- For `LOP-004`, if `max_iterations` is not a positive integer and cannot be compared, the result is `unknown`.

---

## `observability` — Audit Trails & CI Visibility

| ID | Severity | `pass` Condition | `na` Condition | Typical `unknown` Causes |
|---|---|---|---|---|
| `OBS-001` | `info` | Every loop frame declares a non-empty `progress_file` | No frames declared | Front matter unreadable |
| `OBS-002` | `info` | At least one test-invoking workflow has a step with `uses` starting with `actions/upload-artifact@` and non-empty `with.path` | No test invocation detected | Test invocation detection uncertain |
| `OBS-003` | `info` | At least one test-invoking workflow writes to `$GITHUB_STEP_SUMMARY` or `${GITHUB_STEP_SUMMARY}` in a `run` step | No test invocation detected | Test invocation detection uncertain |
| `OBS-004` | `info` | Every test-invoking step has a non-empty `name` or `id` | No test invocation detected | Test invocation detection uncertain |

`OBS-002`–`OBS-004` reuse the exact test invocation detection from `VER-003`. These rules check that recording mechanisms are configured — they do not inspect log contents or runtime upload success.
