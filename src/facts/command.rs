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

/// Outcome of scanning the lines of one `run:` script for test invocations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScriptScan {
    /// 0-based line offsets that are definite test invocations.
    pub tests: Vec<usize>,
    /// 0-based line offsets of complex lines that may hide one.
    pub uncertain: Vec<usize>,
}

pub fn scan_script(script: &str) -> ScriptScan {
    let mut scan = ScriptScan::default();
    for (i, line) in script.lines().enumerate() {
        match classify(line) {
            LineClass::Simple(tokens) if is_test_invocation(&tokens) => scan.tests.push(i),
            LineClass::Complex if complex_may_hide_test(line) => scan.uncertain.push(i),
            _ => {}
        }
    }
    scan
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
    fn complex_lines_that_may_hide_tests() {
        assert!(complex_may_hide_test("npm ci && npm test"));
        assert!(complex_may_hide_test("CI=1 npm test"));
        assert!(complex_may_hide_test("${{ matrix.command }}"));
        assert!(complex_may_hide_test("cargo test 2>&1 | tee out"));
        assert!(!complex_may_hide_test("echo \"$GITHUB_SHA\" >> \"$GITHUB_STEP_SUMMARY\""));
        assert!(!complex_may_hide_test("npm ci && npm run build"));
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
