//! Parsed facts. Rules only see these, never the file system.
//!
//! Each fact keeps "not set", "invalid", "unsupported" and "unreadable" apart so that rules
//! can choose between `na`, `fail` and `unknown` precisely.

pub mod ci;
pub mod codeowners;
pub mod command;
pub mod environment;
pub mod instructions;
pub mod links;
pub mod loops;
pub mod markdown;
pub mod mcp;
pub mod rulefiles;
pub mod secrets;
pub mod settings;
pub mod spec;
pub mod yaml;

use crate::reason::Reason;
use crate::report::Evidence;
use crate::scan::Snapshot;

/// Something that exists but whose content could not be confirmed, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unconfirmed {
    pub evidence: Evidence,
    pub reason: Reason,
}

impl Unconfirmed {
    pub fn new(evidence: Evidence, reason: Reason) -> Self {
        Unconfirmed { evidence, reason }
    }
}

/// Everything the rules evaluate, derived once from a [`Snapshot`].
#[derive(Debug, Clone)]
pub struct Facts {
    pub instructions: Vec<instructions::Instruction>,
    pub skills: instructions::Skills,
    pub environment: environment::Environment,
    pub specs: spec::Specs,
    pub ci: ci::Ci,
    pub settings: settings::Settings,
    pub codeowners: settings::Codeowners,
    pub loops: loops::Loops,
    pub links: links::Links,
    pub rule_files: rulefiles::RuleFiles,
    pub codex: settings::CodexConfig,
    pub mcp: mcp::Mcp,
    pub secrets: secrets::Secrets,
}

impl Facts {
    pub fn gather(snapshot: &Snapshot) -> Facts {
        let codex = settings::codex(snapshot);
        Facts {
            links: links::links(snapshot),
            rule_files: rulefiles::rule_files(snapshot),
            mcp: mcp::mcp(snapshot, &codex),
            codex,
            secrets: secrets::secrets(snapshot),
            instructions: instructions::instructions(snapshot),
            skills: instructions::skills(snapshot),
            environment: environment::environment(snapshot),
            specs: spec::specs(snapshot),
            ci: ci::ci(snapshot),
            settings: settings::settings(snapshot),
            codeowners: settings::codeowners(snapshot),
            loops: loops::loops(snapshot),
        }
    }
}
