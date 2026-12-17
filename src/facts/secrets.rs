//! Credentials written in plain text into harness inputs (GRD-006).
//!
//! Only well-known, prefix-identified token formats are recognised, so that ordinary text and
//! documented placeholders do not match. The matched value is never stored or reported: a
//! finding is a path and a line number.

use super::instructions::{alias_of, INSTRUCTION_FILES};
use super::markdown::lines;
use super::mcp::MCP_JSON;
use super::settings::{CODEX_CONFIG, SETTINGS};
use super::Unconfirmed;
use crate::report::Evidence;
use crate::scan::{ReadOutcome, Snapshot};

/// Token prefix, the characters allowed after it, and the minimum number of them.
const PREFIXES: [(&str, Charset, usize); 22] = [
    ("sk-ant-", Charset::UrlSafe, 32),
    ("sk-proj-", Charset::UrlSafe, 32),
    ("sk-svcacct-", Charset::UrlSafe, 32),
    ("ghp_", Charset::Alnum, 36),
    ("gho_", Charset::Alnum, 36),
    ("ghu_", Charset::Alnum, 36),
    ("ghs_", Charset::Alnum, 36),
    ("ghr_", Charset::Alnum, 36),
    ("github_pat_", Charset::Word, 50),
    ("glpat-", Charset::UrlSafe, 20),
    ("xoxb-", Charset::Dashed, 20),
    ("xoxp-", Charset::Dashed, 20),
    ("xoxa-", Charset::Dashed, 20),
    ("xapp-", Charset::Dashed, 20),
    ("AKIA", Charset::Upper, 16),
    ("ASIA", Charset::Upper, 16),
    ("AIza", Charset::UrlSafe, 35),
    ("npm_", Charset::Alnum, 36),
    ("hf_", Charset::Alnum, 30),
    ("sk_live_", Charset::Alnum, 24),
    ("rk_live_", Charset::Alnum, 24),
    ("pypi-", Charset::UrlSafe, 50),
];

#[derive(Debug, Clone, Copy)]
enum Charset {
    Alnum,
    Word,
    UrlSafe,
    Dashed,
    Upper,
}

impl Charset {
    fn allows(self, c: char) -> bool {
        match self {
            Charset::Alnum => c.is_ascii_alphanumeric(),
            Charset::Word => c.is_ascii_alphanumeric() || c == '_',
            Charset::UrlSafe => c.is_ascii_alphanumeric() || c == '_' || c == '-',
            Charset::Dashed => c.is_ascii_alphanumeric() || c == '-',
            Charset::Upper => c.is_ascii_uppercase() || c.is_ascii_digit(),
        }
    }
}

/// Documentation placeholders such as `ghp_xxxx...`, `sk-ant-your-key-here` or `AKIAEXAMPLE`.
fn is_placeholder(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    if ["xxxx", "your", "example", "placeholder", "dummy", "redacted", "changeme", "replace", "sample"]
        .iter()
        .any(|w| lower.contains(w))
    {
        return true;
    }
    let mut distinct: Vec<char> = token.chars().collect();
    distinct.sort_unstable();
    distinct.dedup();
    distinct.len() < 8
}

fn token_at(line: &str, start: usize, prefix: &str, charset: Charset, min: usize) -> bool {
    if line[..start].chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
        return false;
    }
    let rest = &line[start + prefix.len()..];
    let body: String = rest.chars().take_while(|c| charset.allows(*c)).collect();
    body.len() >= min && !is_placeholder(&body)
}

fn bearer_literal(line: &str) -> bool {
    if !line.to_ascii_lowercase().contains("authorization") {
        return false;
    }
    line.match_indices("Bearer ").any(|(i, m)| {
        let token: String =
            line[i + m.len()..].chars().take_while(|c| c.is_ascii_alphanumeric() || "-._~+/=".contains(*c)).collect();
        token.len() >= 20 && !is_placeholder(&token)
    })
}

/// Whether a line contains something that looks like a real credential.
pub fn has_secret(line: &str) -> bool {
    if line.contains("-----BEGIN") && line.contains("PRIVATE KEY-----") {
        return true;
    }
    PREFIXES.iter().any(|(prefix, charset, min)| {
        line.match_indices(prefix).any(|(i, _)| token_at(line, i, prefix, *charset, *min))
    }) || bearer_literal(line)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Secrets {
    /// Inputs that were read and scanned.
    pub scanned: usize,
    pub findings: Vec<Evidence>,
    pub unconfirmed: Vec<Unconfirmed>,
}

/// The harness inputs scanned for credentials: instructions, agent and MCP settings, Skills,
/// rule files and CI workflows.
fn inputs(snapshot: &Snapshot) -> Vec<String> {
    let mut paths: Vec<String> =
        INSTRUCTION_FILES.iter().filter(|p| alias_of(snapshot, p).is_none()).map(|p| p.to_string()).collect();
    paths.push(SETTINGS.to_string());
    paths.push(CODEX_CONFIG.to_string());
    paths.extend(MCP_JSON.iter().map(|(p, _)| p.to_string()));
    for listing in [&snapshot.skills, &snapshot.rule_files, &snapshot.ci_workflows] {
        paths.extend(listing.files.iter().cloned());
    }
    paths
}

pub fn secrets(snapshot: &Snapshot) -> Secrets {
    let mut out = Secrets::default();
    for path in inputs(snapshot) {
        match snapshot.read(&path) {
            ReadOutcome::Missing => {}
            ReadOutcome::Unreadable(reason) => out.unconfirmed.push(Unconfirmed::new(Evidence::path(&path), *reason)),
            ReadOutcome::Text(text) => {
                out.scanned += 1;
                for line in lines(text) {
                    if has_secret(line.text) {
                        out.findings.push(Evidence::line(&path, line.number));
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_real_looking_tokens() {
        let gh = format!("token: ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
        assert!(has_secret(&gh));
        assert!(has_secret(&format!(
            "\"ANTHROPIC_API_KEY\": \"sk-ant-api03-{}\"",
            "Zx9Yw8Vu7Ts6Rq5Po4Nm3Lk2Ji1Hg0FeDcBa"
        )));
        assert!(has_secret("aws = AKIAZ7Q3M5N2P8R4T6V1"));
        assert!(has_secret("\"Authorization\": \"Bearer eyJhbGciOiJIUzI1NiJ9.e30.ZRrHA1JJJW8\""));
        assert!(has_secret("-----BEGIN OPENSSH PRIVATE KEY-----"));
    }

    #[test]
    fn ignores_placeholders_and_variables() {
        for line in [
            "export GITHUB_TOKEN=ghp_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
            "\"Authorization\": \"Bearer ${API_TOKEN}\"",
            "key: sk-ant-your-api-key-goes-here-and-it-is-long",
            "AKIAIOSFODNN7EXAMPLE",
            "Bearer token is read from the environment",
            "mask-ant-0123456789abcdef0123456789abcdef",
            "use ghp_ prefix for classic tokens",
        ] {
            assert!(!has_secret(line), "{line}");
        }
    }
}
