//! # harness-doctor
//!
//! A static, read-only diagnosis of how ready a repository is to hand development over to an
//! AI agent: instructions, environment, specifications, verification, guardrails, loop limits
//! and observability — 7 areas, 43 rules, each with evidence and a concrete fix.
//!
//! The pipeline is `scan → facts → rules → report → render`:
//!
//! ```no_run
//! use harness_doctor::{diagnose, Options, render, FailOn};
//!
//! let report = diagnose(".".as_ref(), &Options::default()).expect("root is readable");
//! print!("{}", render::json(&report));
//! let code = harness_doctor::exit_code(&report, FailOn::Critical, false);
//! # let _ = code;
//! ```
//!
//! Diagnosis never runs commands, never touches the network, never writes, and never follows
//! symbolic links below the root.

pub mod baseline;
pub mod explain;
pub mod facts;
pub mod reason;
pub mod render;
pub mod report;
pub mod rules;
pub mod scan;

pub use baseline::Baseline;
pub use report::{Category, Evidence, Report, RuleResult, Severity, Status, Summary};
pub use scan::Limits;

use std::fmt;
use std::fs;
use std::path::Path;

/// The tool version, embedded in every report.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What to diagnose.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Categories to evaluate. Empty means all seven.
    pub scope: Vec<Category>,
    /// Reading limits. The default is the product setting.
    pub limits: Limits,
    /// Rule IDs to leave out of the report entirely.
    pub skip: Vec<String>,
}

impl Options {
    /// The effective scope, in canonical order and without duplicates.
    pub fn effective_scope(&self) -> Vec<Category> {
        if self.scope.is_empty() {
            Category::ALL.to_vec()
        } else {
            Category::ALL.into_iter().filter(|c| self.scope.contains(c)).collect()
        }
    }
}

/// Failures that prevent a diagnosis altogether (exit code 2). Messages never contain paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    RootNotFound,
    RootNotDirectory,
    RootUnreadable,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::RootNotFound => "指定したルートが存在しません",
            Error::RootNotDirectory => "指定したルートはディレクトリではありません",
            Error::RootUnreadable => "指定したルートを開けません",
        })
    }
}

impl std::error::Error for Error {}

/// Diagnose the directory at `root`. Only the root itself is resolved to its real path.
pub fn diagnose(root: &Path, options: &Options) -> Result<Report, Error> {
    let real = fs::canonicalize(root).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => Error::RootNotFound,
        _ => Error::RootUnreadable,
    })?;
    let meta = fs::metadata(&real).map_err(|_| Error::RootUnreadable)?;
    if !meta.is_dir() {
        return Err(Error::RootNotDirectory);
    }
    fs::read_dir(&real).map_err(|_| Error::RootUnreadable)?;

    let snapshot = scan::Snapshot::load(&real, options.limits);
    let facts = facts::Facts::gather(&snapshot);
    let scope = options.effective_scope();
    let results =
        rules::evaluate(&facts, &scope).into_iter().filter(|r| !options.skip.iter().any(|s| s == r.id)).collect();
    Ok(Report::new(scope, results))
}

/// Which failed severities make the exit code 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FailOn {
    #[default]
    Critical,
    Warning,
    Never,
}

impl FailOn {
    fn includes(self, severity: Severity) -> bool {
        match self {
            FailOn::Critical => severity == Severity::Critical,
            FailOn::Warning => severity <= Severity::Warning,
            FailOn::Never => false,
        }
    }
}

/// Exit code for a complete report (see README「終了コード」): 1 when `require_complete` and any `unknown`,
/// or when any `fail` has a severity selected by `fail_on`; otherwise 0.
pub fn exit_code(report: &Report, fail_on: FailOn, require_complete: bool) -> i32 {
    exit_code_with_baseline(report, fail_on, require_complete, None)
}

/// Like [`exit_code`], but results already present in `baseline` do not count.
pub fn exit_code_with_baseline(
    report: &Report,
    fail_on: FailOn,
    require_complete: bool,
    baseline: Option<&Baseline>,
) -> i32 {
    let new = |r: &&RuleResult| baseline.map_or(true, |b| !b.is_known(r));
    if require_complete && report.results.iter().filter(new).any(|r| r.status == Status::Unknown) {
        return 1;
    }
    let failing = report.results.iter().filter(new).any(|r| r.status == Status::Fail && fail_on.includes(r.severity));
    i32::from(failing)
}
