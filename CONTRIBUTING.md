# Contributing to Harness Doctor

Thank you for your interest in contributing to **harness-doctor**! Whether you are reporting a false positive, proposing a new readiness rule, improving localization, or fixing a bug, your help is welcome.

For architecture invariants and AI-agent development conventions, also see [AGENTS.md](AGENTS.md).

## Development Setup

Requires Rust 1.75+ (MSRV) or stable Rust.

```sh
cargo build --locked
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Run the repository's own self-check before opening a pull request:

```sh
cargo run --locked -- doctor . --verbose --fail-on warning --require-complete
```

Once dependencies are fetched, all build, test, and diagnostic commands run completely offline.

## Core Design Rules

Every pull request must preserve these invariants:

1. **Zero side effects during diagnosis** — No network calls, no subprocesses, no writes. Even tests only invoke the `harness` binary itself.
2. **Pure rule functions** — Rules under `src/rules/` must never touch the filesystem. Extract new inputs in `src/scan.rs` and `src/facts/`.
3. **Zero content leakage** — Never emit file contents, full commands, config values, raw reference strings, absolute paths, or raw parser errors. Evidence is limited to repo-relative paths, line numbers, and structured field positions.
4. **Never treat unreadable inputs as absent** — Always record a `Reason` and surface `unknown`.
5. **Remediation discipline** — Every `fail` and `unknown` must include concrete remediation; `pass` and `na` must set `remediation` to `None`.
6. **Stable contract** — Never reuse a rule ID for a different meaning, and never break the `harness-doctor/v1` JSON schema without a major schema version bump.

## Adding or Updating a Rule

1. Update both [docs/rules.md](docs/rules.md) and [docs/rules.en.md](docs/rules.en.md) first, defining `pass`, `fail`, `na`, and `unknown` semantics.
2. Add any required facts in `src/facts/` (specifying universal "all" vs. existential "any" handling for unreadable files).
3. Implement the rule in `src/rules/<area>.rs` and register new rules in `RULES` (`src/rules/mod.rs`).
4. Add both passing and failing tests in `tests/rules.rs` (and update `specs/acceptance.md` if acceptance criteria change).
5. Keep `examples/ready/` passing **100% of all rules**.
6. Do not add extra files to `tests/fixtures/` beyond what contract tests expect.

## Pull Request Checklist

- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --locked --all-targets -- -D warnings` passes
- [ ] `cargo test --locked` passes
- [ ] `cargo run --locked -- doctor . --fail-on warning --require-complete` exits `0`
- [ ] Rule docs (`docs/rules.md` and `docs/rules.en.md`) and `examples/ready/` are updated if rules changed
