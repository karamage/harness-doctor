//! Recognising command lines without interpreting a shell.

/// How a single command line is treated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineClass<'a> {
    Blank,
    Comment,
    /// Whitespace-separated tokens of a line with no shell operators.
    Simple(Vec<&'a str>),
    /// Contains a pipe, redirect, `&&`, `||`, `;`, expansion or a leading assignment.
    Complex,
}

/// Node.js package runners.
pub const NODE_RUNNERS: [&str; 4] = ["npm", "pnpm", "yarn", "bun"];

const OPERATOR_CHARS: [char; 7] = ['|', '&', ';', '<', '>', '$', '`'];

fn is_assignment(token: &str) -> bool {
    match token.split_once('=') {
        Some((name, _)) => {
            let mut chars = name.chars();
            chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        }
        None => false,
    }
}

/// Classify one line after trimming it.
pub fn classify(line: &str) -> LineClass<'_> {
    let line = line.trim();
    if line.is_empty() {
        return LineClass::Blank;
    }
    if line.starts_with('#') {
        return LineClass::Comment;
    }
    if line.contains(OPERATOR_CHARS) {
        return LineClass::Complex;
    }
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.first().is_some_and(|t| is_assignment(t)) {
        return LineClass::Complex;
    }
    LineClass::Simple(tokens)
}

/// `npm test`, `pnpm run test`, `cargo test --locked`, ... with any trailing arguments.
pub fn is_test_invocation(tokens: &[&str]) -> bool {
    match tokens {
        [runner, "test", ..] if NODE_RUNNERS.contains(runner) => true,
        [runner, "run", "test", ..] if NODE_RUNNERS.contains(runner) => true,
        ["cargo", "test", ..] => true,
        _ => false,
    }
}

/// Whether a complex line could hide a test invocation: one of its `&&`/`|`/`;` segments
/// starts like a test call, or a segment's command itself is an expansion such as
/// `$CMD` or `${{ matrix.cmd }}`. Lines like `echo "$X" >> out` cannot.
pub fn complex_may_hide_test(line: &str) -> bool {
    line.split(['|', '&', ';', '(', ')', '`'])
        .map(|segment| segment.split_whitespace().skip_while(|t| is_assignment(t)).collect::<Vec<_>>())
        .any(|tokens| match tokens.first() {
            None => false,
            Some(first) => first.starts_with('$') || is_test_invocation(&tokens),
        })
}

/// How a test invocation's failure can be lost on its own line (VER-006).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tail {
    /// `npm test || true`, `|| :`, `|| exit 0`, `|| echo ...`: always succeeds.
    OrTrue,
    /// `npm test | tee log`: the pipeline's status is the last command's unless `pipefail` is set.
    Pipe,
}

/// Whether a simple command after `||` turns any failure into success.
fn is_swallowing(right: &str) -> bool {
    match classify(right) {
        LineClass::Simple(tokens) => {
            matches!(tokens.as_slice(), ["true"] | [":"] | ["exit", "0"]) || matches!(tokens.first(), Some(&"echo"))
        }
        _ => false,
    }
}

fn simple_test(text: &str) -> bool {
    let text = text.trim();
    let text = text.strip_suffix("2>&1").unwrap_or(text);
    matches!(classify(text), LineClass::Simple(tokens) if is_test_invocation(&tokens))
}

/// A test invocation followed by `|| <always succeeds>` or piped into another command.
pub fn test_with_tail(line: &str) -> Option<Tail> {
    let line = line.trim();
    if let Some((left, right)) = line.split_once("||") {
        return (simple_test(left) && is_swallowing(right)).then_some(Tail::OrTrue);
    }
    let (left, right) = line.split_once('|')?;
    let right = right.trim();
    (simple_test(left) && !right.is_empty() && !right.contains(['&', ';'])).then_some(Tail::Pipe)
}

/// Outcome of scanning the lines of one `run:` script for test invocations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScriptScan {
    /// 0-based line offsets that are test invocations, with how their failure may be lost.
    pub tests: Vec<(usize, Option<Tail>)>,
    /// 0-based line offsets of complex lines that may hide one.
    pub uncertain: Vec<usize>,
}

/// `set -o pipefail`, `set -euo pipefail` and the like: later pipes keep the first failure.
fn enables_pipefail(tokens: &[&str]) -> bool {
    tokens.first() == Some(&"set")
        && tokens.windows(2).any(|w| w[0].starts_with('-') && w[0].contains('o') && w[1] == "pipefail")
}

pub fn scan_script(script: &str) -> ScriptScan {
    let mut scan = ScriptScan::default();
    let mut pipefail = false;
    for (i, line) in script.lines().enumerate() {
        match classify(line) {
            LineClass::Simple(tokens) if is_test_invocation(&tokens) => scan.tests.push((i, None)),
            LineClass::Simple(tokens) if enables_pipefail(&tokens) => pipefail = true,
            // `2>&1` alone does not change the exit status.
            LineClass::Complex if simple_test(line) => scan.tests.push((i, None)),
            LineClass::Complex => match test_with_tail(line) {
                Some(Tail::Pipe) if pipefail => scan.tests.push((i, None)),
                Some(tail) => scan.tests.push((i, Some(tail))),
                None if complex_may_hide_test(line) => scan.uncertain.push(i),
                None => {}
            },
            _ => {}
        }
    }
    scan
}

/// A command found in documentation, with its 1-based line number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocCommand {
    pub line: usize,
    pub tokens: Vec<String>,
    /// The command is the whole line (in a code fence, a prose line, or the only code span
    /// of its line) rather than a code span inside a sentence, where it may be quoted as
    /// something not to do.
    pub standalone: bool,
}

/// Strip indentation, a list marker (`-`, `*`, `+`, `1.`) and a `$ ` or `> ` prompt.
fn strip_doc_prefix(line: &str) -> &str {
    let mut s = line.trim_start();
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = s.strip_prefix(marker) {
            s = rest.trim_start();
            break;
        }
    }
    if let Some((num, rest)) = s.split_once(". ") {
        if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
            s = rest.trim_start();
        }
    }
    for prompt in ["$ ", "> ", "% "] {
        if let Some(rest) = s.strip_prefix(prompt) {
            return rest.trim_start();
        }
    }
    s
}

fn push_simple(out: &mut Vec<DocCommand>, line: usize, text: &str, standalone: bool) {
    if let LineClass::Simple(tokens) = classify(text) {
        out.push(DocCommand { line, tokens: tokens.iter().map(|t| t.to_string()).collect(), standalone });
    }
}

/// Commands written in a Markdown body: lines inside code fences, lines that begin with a
/// command (after a list marker or prompt), and inline code spans. Only simple commands
/// (no pipes, `&&`, redirects or expansions) are returned; nothing is interpreted.
pub fn doc_commands(body: &[super::markdown::Line<'_>]) -> Vec<DocCommand> {
    use super::markdown::{code_spans, mask_code_spans, outside_fences};
    let prose: std::collections::BTreeSet<usize> = outside_fences(body).iter().map(|l| l.number).collect();
    let mut out = Vec::new();
    for line in body {
        if prose.contains(&line.number) {
            let masked = mask_code_spans(line.text);
            let spans = code_spans(line.text);
            let alone = spans.len() == 1 && strip_doc_prefix(&masked).trim().is_empty();
            for span in spans {
                push_simple(&mut out, line.number, strip_doc_prefix(span), alone);
            }
            push_simple(&mut out, line.number, strip_doc_prefix(&masked), true);
        } else {
            push_simple(&mut out, line.number, strip_doc_prefix(line.text), true);
        }
    }
    out
}

/// Commands, in any ecosystem, that run a test suite or the project's check gate (CTX-010).
pub fn is_doc_verification(tokens: &[String]) -> bool {
    let t: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let prefixed = |name: &str| {
        ["test", "check", "verify", "ci", "lint", "validate", "typecheck"].iter().any(|p| name.starts_with(p))
    };
    // A script whose file name says what it does: `./scripts/verify.sh`, `python tools/lint.py`.
    let checking_script = |path: &str| {
        let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
        path.contains('/') && ["test", "check", "verify", "lint", "validate"].iter().any(|w| name.contains(w))
    };
    if is_test_invocation(&t) {
        return true;
    }
    if t.first().is_some_and(|c| checking_script(c)) {
        return true;
    }
    match t.as_slice() {
        ["sh" | "bash" | "node" | "python" | "python3" | "ruby" | "pwsh", script, ..] if checking_script(script) => {
            true
        }
        ["pre-commit", "run", ..] | ["lefthook", "run", ..] => true,
        ["ruff", "check", ..] | ["biome", "check" | "ci" | "lint", ..] | ["golangci-lint", "run", ..] => true,
        ["eslint" | "mypy" | "shellcheck" | "markdownlint" | "markdownlint-cli2" | "actionlint", ..] => true,
        ["tsc", rest @ ..] => rest.contains(&"--noEmit"),
        [runner, "run", name, ..] if NODE_RUNNERS.contains(runner) => prefixed(name),
        ["cargo", "nextest", ..] | ["cargo", "check" | "clippy", ..] => true,
        ["make" | "just" | "task" | "mise", target, ..] => prefixed(target),
        ["npx" | "pnpx" | "bunx", tool, ..] => matches!(*tool, "vitest" | "jest" | "mocha" | "playwright" | "ava"),
        ["pytest" | "tox" | "nox" | "rspec" | "phpunit" | "ctest", ..] => true,
        ["python" | "python3", "-m", "pytest" | "unittest", ..] => true,
        ["uv" | "poetry" | "pipenv" | "hatch" | "pdm", "run", tool, ..] => matches!(*tool, "pytest" | "tox" | "test"),
        ["go" | "deno" | "swift" | "mix" | "dotnet" | "zig", "test", ..] => true,
        ["mvn" | "./mvnw" | "gradle" | "./gradlew", rest @ ..] => {
            rest.iter().any(|a| matches!(*a, "test" | "check" | "verify"))
        }
        ["bundle", "exec", "rspec" | "rake", ..] | ["rake", "test" | "spec", ..] => true,
        ["composer", "test", ..] => true,
        _ => false,
    }
}

/// Strip leading whitespace and an optional `$ ` prompt, then split into tokens.
pub fn doc_tokens(line: &str) -> Vec<&str> {
    let line = line.trim_start();
    let line = line.strip_prefix("$ ").unwrap_or(line);
    line.split_whitespace().collect()
}

/// A Node.js setup line in documentation: `<runner> install` or `npm ci`.
pub fn is_node_setup(tokens: &[&str]) -> bool {
    matches!(tokens, [runner, "install", ..] if NODE_RUNNERS.contains(runner)) || matches!(tokens, ["npm", "ci", ..])
}

/// A Rust setup line in documentation: `cargo build` or `cargo fetch`.
pub fn is_rust_setup(tokens: &[&str]) -> bool {
    matches!(tokens, ["cargo", "build" | "fetch", ..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simple_test(line: &str) -> bool {
        matches!(classify(line), LineClass::Simple(t) if is_test_invocation(&t))
    }

    #[test]
    fn test_invocations() {
        for ok in ["npm test", "  pnpm run test -- --watch=false", "yarn test", "bun test", "cargo test --locked"] {
            assert!(simple_test(ok), "{ok}");
        }
        for ng in ["echo npm test", "npm test:unit", "npm run test:ci", "npx vitest", "cargo testx", "# npm test"] {
            assert!(!simple_test(ng), "{ng}");
        }
    }

    #[test]
    fn complex_lines() {
        for line in [
            "npm ci && npm test",
            "npm test | tee log",
            "CI=1 npm test",
            "npm test > out",
            "cargo test; true",
            "npm test -- $ARGS",
        ] {
            assert_eq!(classify(line), LineClass::Complex, "{line}");
        }
    }

    #[test]
    fn pipefail_set_earlier_in_the_script() {
        let scan = scan_script("set -euo pipefail\nnpm test | tee log\n");
        assert_eq!(scan.tests, vec![(1, None)]);
        let scan = scan_script("npm test | tee log\nset -o pipefail\n");
        assert_eq!(scan.tests, vec![(0, Some(Tail::Pipe))], "only later lines are covered");
        let scan = scan_script("set +o pipefail\nnpm test | tee log\n");
        assert_eq!(scan.tests, vec![(1, Some(Tail::Pipe))]);
        let scan = scan_script("set -o pipefail\nnpm test || true\n");
        assert_eq!(scan.tests, vec![(1, Some(Tail::OrTrue))], "pipefail does not rescue || true");
        assert_eq!(scan_script("cargo test --locked 2>&1\n").tests, vec![(0, None)]);
    }

    #[test]
    fn complex_lines_that_may_hide_tests() {
        assert!(complex_may_hide_test("npm ci && npm test"));
        assert!(complex_may_hide_test("CI=1 npm test"));
        assert!(complex_may_hide_test("${{ matrix.command }}"));
        assert!(complex_may_hide_test("cargo test 2>&1 | tee out"));
        assert!(!complex_may_hide_test("echo \"$GITHUB_SHA\" >> \"$GITHUB_STEP_SUMMARY\""));
        assert!(!complex_may_hide_test("npm ci && npm run build"));
    }

    #[test]
    fn tails_that_lose_failures() {
        assert_eq!(test_with_tail("npm test || true"), Some(Tail::OrTrue));
        assert_eq!(test_with_tail("cargo test --locked || :"), Some(Tail::OrTrue));
        assert_eq!(test_with_tail("npm test || echo \"tests failed\""), Some(Tail::OrTrue));
        assert_eq!(test_with_tail("pnpm test || exit 0"), Some(Tail::OrTrue));
        assert_eq!(test_with_tail("npm test || exit 1"), None);
        assert_eq!(test_with_tail("npm test || (echo x; exit 1)"), None);
        assert_eq!(test_with_tail("npm test 2>&1 | tee test.log"), Some(Tail::Pipe));
        assert_eq!(test_with_tail("cargo test | grep -v warning"), Some(Tail::Pipe));
        assert_eq!(test_with_tail("npm run build | tee x"), None);
        let scan = scan_script("npm ci\nnpm test || true\nnpm ci && npm test\n");
        assert_eq!(scan.tests, vec![(1, Some(Tail::OrTrue))]);
        assert_eq!(scan.uncertain, vec![2]);
    }

    #[test]
    fn commands_in_documents() {
        use crate::facts::markdown::lines;
        let text = "# Build\n- `npm run lint` before pushing\n```sh\n$ make test\ncd app && npm run x\n```\n1. pnpm install\nRun npm test now.\n";
        let cmds = doc_commands(&lines(text));
        let got: Vec<(usize, String, bool)> = cmds.iter().map(|c| (c.line, c.tokens.join(" "), c.standalone)).collect();
        assert_eq!(
            got,
            vec![
                (2, "npm run lint".to_string(), false),
                (2, "before pushing".to_string(), true),
                (4, "make test".to_string(), true),
                (7, "pnpm install".to_string(), true),
                (8, "Run npm test now.".to_string(), true),
            ]
        );
        let alone = doc_commands(&lines("- `pnpm install`\n"));
        assert!(alone[0].standalone, "a list item that is only a code span is a command line");
        let v = |s: &str| is_doc_verification(&s.split(' ').map(String::from).collect::<Vec<_>>());
        for ok in [
            "npm test",
            "pnpm run test:unit",
            "make check",
            "pytest -q",
            "go test ./...",
            "./gradlew test",
            "cargo nextest run",
            "pnpm run lint",
            "python harness/tools/lint.py --strict",
            "./scripts/verify-harness.sh",
            "pre-commit run --all-files",
            "ruff check .",
            "tsc --noEmit",
        ] {
            assert!(v(ok), "{ok}");
        }
        for ng in
            ["npm run build", "make", "go build", "echo test", "Run npm test now.", "tsc", "python tools/build.py"]
        {
            assert!(!v(ng), "{ng}");
        }
    }

    #[test]
    fn setup_lines() {
        assert!(is_node_setup(&doc_tokens("$ npm install")));
        assert!(is_node_setup(&doc_tokens("   pnpm install --frozen-lockfile")));
        assert!(is_node_setup(&doc_tokens("npm ci")));
        assert!(!is_node_setup(&doc_tokens("npx install")));
        assert!(is_rust_setup(&doc_tokens("cargo build --release")));
        assert!(is_rust_setup(&doc_tokens("$ cargo fetch")));
        assert!(!is_rust_setup(&doc_tokens("cargo run")));
    }
}
