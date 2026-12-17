//! MCP server definitions committed to the repository (GRD-007).
//!
//! Claude Code and Cursor read `mcpServers`, VS Code reads `servers`, Codex CLI reads
//! `[mcp_servers.*]`. Values are inspected, never printed, and no server is started.

use super::settings::{CodexConfig, CODEX_CONFIG};
use super::Unconfirmed;
use crate::reason::Reason;
use crate::report::Evidence;
use crate::scan::{Entry, ReadOutcome, Snapshot};
use serde_json::Value;

/// JSON MCP configurations and the key that holds their servers.
pub const MCP_JSON: [(&str, &str); 3] =
    [(".mcp.json", "mcpServers"), (".cursor/mcp.json", "mcpServers"), (".vscode/mcp.json", "servers")];
/// Where Claude Code does not look for project servers.
pub const MISPLACED: &str = ".claude/mcp.json";

/// Reference servers that the MCP project moved to its archive and no longer maintains.
pub const ARCHIVED: [&str; 13] = [
    "@modelcontextprotocol/server-aws-kb-retrieval",
    "@modelcontextprotocol/server-brave-search",
    "@modelcontextprotocol/server-everart",
    "@modelcontextprotocol/server-gdrive",
    "@modelcontextprotocol/server-github",
    "@modelcontextprotocol/server-gitlab",
    "@modelcontextprotocol/server-google-maps",
    "@modelcontextprotocol/server-postgres",
    "@modelcontextprotocol/server-puppeteer",
    "@modelcontextprotocol/server-redis",
    "@modelcontextprotocol/server-sentry",
    "@modelcontextprotocol/server-slack",
    "@modelcontextprotocol/server-sqlite",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Problem {
    /// Not valid JSON/TOML, or the servers container or a server is not an object.
    Structure,
    /// Neither `command` nor `url`.
    NoTransport,
    /// `http://` to a host other than the local machine.
    Insecure,
    /// The deprecated SSE transport.
    Sse,
    /// An archived reference server.
    Archived,
    /// `.claude/mcp.json`, which Claude Code does not read.
    Misplaced,
}

impl Problem {
    pub fn describe(self) -> &'static str {
        match self {
            Problem::Structure => "構文または構造が不正",
            Problem::NoTransport => "command も url もないサーバー",
            Problem::Insecure => "ローカル以外への暗号化されない http:// 接続",
            Problem::Sse => "非推奨の SSE トランスポート",
            Problem::Archived => "保守が終了したアーカイブ済みの参照サーバー",
            Problem::Misplaced => "Claude Code が読まない .claude/mcp.json",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mcp {
    /// Configuration files that were read.
    pub files: Vec<&'static str>,
    pub servers: usize,
    pub problems: Vec<(Problem, Evidence)>,
    pub unconfirmed: Vec<Unconfirmed>,
}

/// A server name in a field path. Like a job ID it is an identifier; anything that does not
/// look like one could carry arbitrary text, so it is replaced by `*`.
fn shown_name(name: &str) -> &str {
    let identifier =
        !name.is_empty() && name.len() <= 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if identifier {
        name
    } else {
        "*"
    }
}

fn is_local(url: &str) -> bool {
    let rest = &url["http://".len()..];
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    let host = if host.starts_with('[') {
        host.split(']').next().map(|h| &h[1..]).unwrap_or("")
    } else {
        host.split(':').next().unwrap_or("")
    };
    matches!(host, "localhost" | "127.0.0.1" | "::1" | "0.0.0.0") || host.ends_with(".localhost")
}

/// Check one server given as (key, string value) pairs plus its argument list.
struct Server<'a> {
    path: &'static str,
    field: String,
    command: Option<&'a str>,
    url: Option<&'a str>,
    kind: Option<&'a str>,
    args: Vec<&'a str>,
}

impl Server<'_> {
    fn check(&self, out: &mut Mcp) {
        out.servers += 1;
        let ev = |suffix: &str| Evidence::field(self.path, format!("{}{suffix}", self.field));
        let command = self.command.filter(|c| !c.trim().is_empty());
        let url = self.url.filter(|u| !u.trim().is_empty());
        if command.is_none() && url.is_none() {
            out.problems.push((Problem::NoTransport, ev("")));
        }
        if self.kind.is_some_and(|k| k.eq_ignore_ascii_case("sse")) {
            out.problems.push((Problem::Sse, ev(".type")));
        }
        if let Some(url) = url {
            let lower = url.to_ascii_lowercase();
            if lower.starts_with("http://") && !url.contains("${") && !is_local(&lower) {
                out.problems.push((Problem::Insecure, ev(".url")));
            }
        }
        let archived = |s: &str| ARCHIVED.iter().any(|a| s == *a || s.starts_with(&format!("{a}@")));
        if command.is_some_and(archived) {
            out.problems.push((Problem::Archived, ev(".command")));
        }
        for (i, arg) in self.args.iter().enumerate() {
            if archived(arg) {
                out.problems.push((Problem::Archived, ev(&format!(".args[{i}]"))));
            }
        }
    }
}

fn json_config(path: &'static str, key: &str, text: &str, out: &mut Mcp) {
    let root = match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => map,
        _ => return out.problems.push((Problem::Structure, Evidence::path(path))),
    };
    let Some(servers) = root.get(key).and_then(Value::as_object) else {
        return out.problems.push((Problem::Structure, Evidence::field(path, key)));
    };
    for (name, server) in servers {
        let field = format!("{key}.{}", shown_name(name));
        let Some(obj) = server.as_object() else {
            out.problems.push((Problem::Structure, Evidence::field(path, field)));
            continue;
        };
        let s = |k: &str| obj.get(k).and_then(Value::as_str);
        let args = obj
            .get("args")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        Server { path, field, command: s("command"), url: s("url"), kind: s("type"), args }.check(out);
    }
}

fn codex_config(table: &toml::Table, out: &mut Mcp) {
    let Some(servers) = table.get("mcp_servers") else { return };
    out.files.push(CODEX_CONFIG);
    let Some(servers) = servers.as_table() else {
        return out.problems.push((Problem::Structure, Evidence::field(CODEX_CONFIG, "mcp_servers")));
    };
    for (name, server) in servers {
        let field = format!("mcp_servers.{}", shown_name(name));
        let Some(t) = server.as_table() else {
            out.problems.push((Problem::Structure, Evidence::field(CODEX_CONFIG, field)));
            continue;
        };
        let s = |k: &str| t.get(k).and_then(|v| v.as_str());
        let args = t
            .get("args")
            .and_then(|a| a.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default();
        Server { path: CODEX_CONFIG, field, command: s("command"), url: s("url"), kind: s("type"), args }.check(out);
    }
}

pub fn mcp(snapshot: &Snapshot, codex: &CodexConfig) -> Mcp {
    let mut out = Mcp::default();
    for (path, key) in MCP_JSON {
        match snapshot.read(path) {
            ReadOutcome::Missing => {}
            ReadOutcome::Unreadable(reason) => out.unconfirmed.push(Unconfirmed::new(Evidence::path(path), *reason)),
            ReadOutcome::Text(text) => {
                out.files.push(path);
                json_config(path, key, text, &mut out);
            }
        }
    }
    match codex {
        CodexConfig::Table(table) => codex_config(table, &mut out),
        // The configuration may or may not declare servers; GRD-005 reports the file itself.
        CodexConfig::Unreadable(reason) => {
            out.unconfirmed.push(Unconfirmed::new(Evidence::path(CODEX_CONFIG), *reason))
        }
        CodexConfig::Invalid => {
            out.unconfirmed.push(Unconfirmed::new(Evidence::path(CODEX_CONFIG), Reason::SyntaxError))
        }
        CodexConfig::Missing => {}
    }
    match snapshot.probe(MISPLACED) {
        Entry::File => out.problems.push((Problem::Misplaced, Evidence::path(MISPLACED))),
        Entry::Unconfirmed(reason) => out.unconfirmed.push(Unconfirmed::new(Evidence::path(MISPLACED), reason)),
        Entry::Missing | Entry::Dir | Entry::Other => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(json: &str) -> Vec<Problem> {
        let mut out = Mcp::default();
        json_config(".mcp.json", "mcpServers", json, &mut out);
        out.problems.into_iter().map(|(p, _)| p).collect()
    }

    #[test]
    fn server_problems() {
        assert!(check(r#"{"mcpServers":{"a":{"command":"npx","args":["-y","@playwright/mcp@latest"]},"b":{"type":"http","url":"https://x.dev/mcp"},"c":{"url":"http://localhost:3000/mcp"}}}"#).is_empty());
        assert_eq!(check(r#"{"mcpServers":{"a":{"type":"sse","url":"https://x.dev/sse"}}}"#), vec![Problem::Sse]);
        assert_eq!(
            check(r#"{"mcpServers":{"a":{"type":"http","url":"http://mcp.example.com"}}}"#),
            vec![Problem::Insecure]
        );
        assert_eq!(
            check(r#"{"mcpServers":{"a":{"command":"npx","args":["-y","@modelcontextprotocol/server-github"]}}}"#),
            vec![Problem::Archived]
        );
        assert_eq!(check(r#"{"mcpServers":{"a":{"env":{}}}}"#), vec![Problem::NoTransport]);
        assert_eq!(check(r#"{"servers":{}}"#), vec![Problem::Structure]);
        assert_eq!(check("not json"), vec![Problem::Structure]);
        assert!(check(r#"{"mcpServers":{"a":{"url":"http://${HOST}/mcp"}}}"#).is_empty());
        assert!(check(r#"{"mcpServers":{"a":{"url":"http://[::1]:8080/mcp"}}}"#).is_empty());
    }
}
