//! Facts about GitHub Actions workflows. One parse is shared by VER-002..005 and OBS-002..004.

use super::command::{scan_script, Tail};
use super::yaml::{self, Node, Value};
use super::Unconfirmed;
use crate::reason::Reason;
use crate::report::Evidence;
use crate::scan::{ReadOutcome, Snapshot};

/// The value of a `continue-on-error` key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    Absent,
    False,
    True,
    /// An expression or a non-boolean value.
    Other,
}

impl Flag {
    fn of(node: Option<&Node>) -> Flag {
        match node.map(|n| &n.value) {
            None => Flag::Absent,
            Some(Value::Bool(false)) => Flag::False,
            Some(Value::Bool(true)) => Flag::True,
            Some(_) => Flag::Other,
        }
    }
}

/// A step whose `run` has at least one definite test invocation line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestStep {
    /// Points at `jobs.<job>.steps[<i>].run`.
    pub evidence: Evidence,
    pub step_flag: Flag,
    pub step_flag_evidence: Evidence,
    pub job_flag: Flag,
    pub job_flag_evidence: Evidence,
    /// Has a non-empty `name` or `id`.
    pub named: bool,
    /// Test lines whose failure is turned into success (VER-006).
    pub swallowed: Vec<Evidence>,
    /// Piped test lines whose shell options cannot be determined.
    pub swallow_unsure: Vec<Unconfirmed>,
}

/// Whether a shell aborts a pipeline when an earlier command fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PipeFail {
    On,
    Off,
    Unknown(Reason),
}

fn is_windows(label: &str) -> bool {
    label.to_ascii_lowercase().contains("windows")
}

/// `bash` is run with `-eo pipefail`; `sh` and custom `bash {0}` lines are not. Other shells
/// (pwsh, cmd, python) treat pipes differently and are not judged.
fn shell_pipefail(node: &Node) -> PipeFail {
    let Some(shell) = node.as_str().map(str::trim) else { return PipeFail::Unknown(Reason::UnsupportedValue) };
    if shell.contains("${{") {
        PipeFail::Unknown(Reason::DynamicExpression)
    } else if shell == "bash" || shell.contains("pipefail") {
        PipeFail::On
    } else if shell == "sh" || shell.starts_with("sh ") || shell.starts_with("bash ") {
        PipeFail::Off
    } else {
        PipeFail::Unknown(Reason::UnsupportedValue)
    }
}

/// Without a `shell`, GitHub runs `bash -e {0}` on Linux and macOS (no pipefail) and pwsh on
/// Windows. A `${{ matrix.<key> }}` runner is resolved from a literal matrix list.
fn default_pipefail(job: &Node) -> PipeFail {
    let Some(runs_on) = job.get("runs-on") else { return PipeFail::Unknown(Reason::InvalidStructure) };
    let labels: Vec<&str> = match &runs_on.value {
        Value::Str(s) if s.contains("${{") => {
            let key = s
                .trim()
                .strip_prefix("${{")
                .and_then(|r| r.strip_suffix("}}"))
                .map(str::trim)
                .and_then(|i| i.strip_prefix("matrix."));
            let matrix = job.get("strategy").and_then(|st| st.get("matrix"));
            let (Some(key), Some(matrix)) = (key, matrix) else { return PipeFail::Unknown(Reason::DynamicExpression) };
            if matrix.get("include").is_some() {
                return PipeFail::Unknown(Reason::DynamicExpression);
            }
            let Some(values) = matrix.get(key).and_then(Node::as_seq) else {
                return PipeFail::Unknown(Reason::DynamicExpression);
            };
            let names: Option<Vec<&str>> = values.iter().map(Node::as_str).collect();
            let Some(names) = names else { return PipeFail::Unknown(Reason::DynamicExpression) };
            // One non-Windows runner in the matrix is enough for the failure to be lost there.
            return if names.iter().any(|n| !is_windows(n)) {
                PipeFail::Off
            } else {
                PipeFail::Unknown(Reason::UnsupportedValue)
            };
        }
        Value::Str(s) => vec![s.as_str()],
        Value::Seq(items) => match items.iter().map(Node::as_str).collect::<Option<Vec<&str>>>() {
            Some(labels) if !labels.iter().any(|l| l.contains("${{")) => labels,
            _ => return PipeFail::Unknown(Reason::DynamicExpression),
        },
        _ => return PipeFail::Unknown(Reason::DynamicExpression),
    };
    if labels.iter().any(|l| is_windows(l)) {
        PipeFail::Unknown(Reason::UnsupportedValue)
    } else {
        PipeFail::Off
    }
}

fn defaults_shell(node: &Node) -> Option<&Node> {
    node.get("defaults").and_then(|d| d.get("run")).and_then(|r| r.get("shell"))
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkflowData {
    pub pull_request: Option<Evidence>,
    pub tests: Vec<TestStep>,
    /// Places where a test invocation may hide but cannot be confirmed.
    pub uncertain: Vec<Unconfirmed>,
    pub artifact: Option<Evidence>,
    pub step_summary: Option<Evidence>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowState {
    Unreadable(Reason),
    /// Not YAML, or not a mapping with a non-empty `jobs` mapping (fails VER-002).
    Invalid {
        reason: Reason,
        evidence: Evidence,
    },
    Parsed(WorkflowData),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workflow {
    pub path: String,
    pub state: WorkflowState,
}

/// Whether test invocations could be found across all workflows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detection {
    /// No workflow files and nothing unconfirmed.
    NoCi,
    Found,
    NotFound,
    Undetermined,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ci {
    pub workflows: Vec<Workflow>,
    /// Workflow paths that could not be enumerated.
    pub unconfirmed: Vec<Unconfirmed>,
}

impl Ci {
    /// Everything that may hide a test invocation: unreadable or invalid workflows, unclear
    /// lines and unlisted entries.
    pub fn undetermined(&self) -> Vec<Unconfirmed> {
        let mut out = self.unconfirmed.clone();
        for wf in &self.workflows {
            match &wf.state {
                WorkflowState::Unreadable(r) => out.push(Unconfirmed::new(Evidence::path(&wf.path), *r)),
                WorkflowState::Invalid { reason, evidence } => out.push(Unconfirmed::new(evidence.clone(), *reason)),
                WorkflowState::Parsed(data) => out.extend(data.uncertain.iter().cloned()),
            }
        }
        out
    }

    pub fn tests(&self) -> impl Iterator<Item = &TestStep> {
        self.parsed().flat_map(|(_, d)| d.tests.iter())
    }

    /// Parsed workflows with their path.
    pub fn parsed(&self) -> impl Iterator<Item = (&str, &WorkflowData)> {
        self.workflows.iter().filter_map(|wf| match &wf.state {
            WorkflowState::Parsed(d) => Some((wf.path.as_str(), d)),
            _ => None,
        })
    }

    pub fn detection(&self) -> Detection {
        if self.workflows.is_empty() && self.unconfirmed.is_empty() {
            Detection::NoCi
        } else if self.tests().next().is_some() {
            Detection::Found
        } else if self.undetermined().is_empty() {
            Detection::NotFound
        } else {
            Detection::Undetermined
        }
    }
}

fn mentions_pull_request(node: &Node) -> bool {
    match &node.value {
        Value::Str(s) => s == "pull_request",
        Value::Seq(items) => items.iter().any(|n| n.as_str() == Some("pull_request")),
        Value::Map(entries) => entries.iter().any(|e| e.key == "pull_request"),
        _ => false,
    }
}

fn analyze(path: &str, root: Option<Node>) -> WorkflowState {
    let invalid = |field: Option<&str>, line: Option<usize>| WorkflowState::Invalid {
        reason: Reason::InvalidStructure,
        evidence: Evidence::at(path, line, field.map(str::to_string)),
    };
    let Some(root) = root else { return invalid(None, None) };
    if root.as_map().is_none() {
        return invalid(None, Some(root.line));
    }
    let jobs = match root.entry("jobs") {
        None => return invalid(Some("jobs"), None),
        Some(e) => match e.value.as_map() {
            Some(m) if !m.is_empty() => m,
            _ => return invalid(Some("jobs"), Some(e.key_line)),
        },
    };

    let mut data = WorkflowData {
        pull_request: root
            .entry("on")
            .filter(|e| mentions_pull_request(&e.value))
            .map(|e| Evidence::at(path, Some(e.key_line), Some("on".into()))),
        ..WorkflowData::default()
    };

    for job in jobs {
        let job_field = format!("jobs.{}", job.key);
        let uncertain = |field: String, line: usize, reason: Reason| {
            Unconfirmed::new(Evidence::at(path, Some(line), Some(field)), reason)
        };
        if job.value.as_map().is_none() {
            data.uncertain.push(uncertain(job_field, job.key_line, Reason::InvalidStructure));
            continue;
        }
        if let Some(uses) = job.value.entry("uses") {
            data.uncertain.push(uncertain(format!("{job_field}.uses"), uses.key_line, Reason::ReusableWorkflow));
        }
        let job_coe = job.value.entry("continue-on-error");
        let job_flag = Flag::of(job_coe.map(|e| &e.value));
        let job_flag_evidence =
            Evidence::at(path, job_coe.map(|e| e.key_line), Some(format!("{job_field}.continue-on-error")));
        let Some(steps_entry) = job.value.entry("steps") else { continue };
        let Some(steps) = steps_entry.value.as_seq() else {
            data.uncertain.push(uncertain(
                format!("{job_field}.steps"),
                steps_entry.key_line,
                Reason::InvalidStructure,
            ));
            continue;
        };
        for (i, step) in steps.iter().enumerate() {
            let step_field = format!("{job_field}.steps[{i}]");
            if step.as_map().is_none() {
                data.uncertain.push(uncertain(step_field, step.line, Reason::InvalidStructure));
                continue;
            }
            if let Some(uses) = step.entry("uses") {
                let is_upload = uses.value.as_str().is_some_and(|s| s.starts_with("actions/upload-artifact@"));
                let has_path = step.get("with").and_then(|w| w.get("path")).is_some_and(Node::is_non_empty_str);
                if is_upload && has_path && data.artifact.is_none() {
                    data.artifact = Some(Evidence::at(path, Some(uses.key_line), Some(format!("{step_field}.uses"))));
                }
            }
            let Some(run) = step.entry("run") else { continue };
            let run_field = format!("{step_field}.run");
            let Some(script) = run.value.as_str() else {
                data.uncertain.push(uncertain(run_field, run.key_line, Reason::UnsupportedValue));
                continue;
            };
            if data.step_summary.is_none()
                && (script.contains("$GITHUB_STEP_SUMMARY") || script.contains("${GITHUB_STEP_SUMMARY}"))
            {
                data.step_summary = Some(Evidence::at(path, Some(run.key_line), Some(run_field.clone())));
            }
            let scan = scan_script(script);
            let pipefail =
                || match step.get("shell").or_else(|| defaults_shell(&job.value)).or_else(|| defaults_shell(&root)) {
                    Some(shell) => shell_pipefail(shell),
                    None => default_pipefail(&job.value),
                };
            let mut swallowed = Vec::new();
            let mut swallow_unsure = Vec::new();
            let line_evidence = Evidence::at(path, Some(run.key_line), Some(run_field.clone()));
            for (_, tail) in &scan.tests {
                match tail {
                    Some(Tail::OrTrue) => swallowed.push(line_evidence.clone()),
                    Some(Tail::Pipe) => match pipefail() {
                        PipeFail::On => {}
                        PipeFail::Off => swallowed.push(line_evidence.clone()),
                        PipeFail::Unknown(reason) => {
                            swallow_unsure.push(Unconfirmed::new(line_evidence.clone(), reason))
                        }
                    },
                    None => {}
                }
            }
            let lines: Vec<&str> = script.lines().collect();
            for offset in &scan.uncertain {
                let reason = if lines[*offset].contains("${{") || lines[*offset].trim_start().starts_with('$') {
                    Reason::DynamicExpression
                } else {
                    Reason::ComplexCommand
                };
                data.uncertain.push(uncertain(run_field.clone(), run.key_line, reason));
            }
            if !scan.tests.is_empty() {
                let step_coe = step.entry("continue-on-error");
                data.tests.push(TestStep {
                    evidence: Evidence::at(path, Some(run.key_line), Some(run_field.clone())),
                    step_flag: Flag::of(step_coe.map(|e| &e.value)),
                    step_flag_evidence: Evidence::at(
                        path,
                        step_coe.map(|e| e.key_line),
                        Some(format!("{step_field}.continue-on-error")),
                    ),
                    job_flag,
                    job_flag_evidence: job_flag_evidence.clone(),
                    named: step.get("name").is_some_and(Node::is_non_empty_str)
                        || step.get("id").is_some_and(Node::is_non_empty_str),
                    swallowed,
                    swallow_unsure,
                });
            }
        }
    }
    WorkflowState::Parsed(data)
}

pub fn ci(snapshot: &Snapshot) -> Ci {
    let listing = &snapshot.ci_workflows;
    let workflows = listing
        .files
        .iter()
        .map(|path| {
            let state = match snapshot.read(path) {
                ReadOutcome::Unreadable(r) => WorkflowState::Unreadable(*r),
                ReadOutcome::Missing => WorkflowState::Unreadable(Reason::Io),
                ReadOutcome::Text(text) => match yaml::parse(text, 1) {
                    Ok(root) => analyze(path, root),
                    Err(_) => WorkflowState::Invalid { reason: Reason::SyntaxError, evidence: Evidence::path(path) },
                },
            };
            Workflow { path: path.clone(), state }
        })
        .collect();
    let unconfirmed = listing.issues.iter().map(|(p, r)| Unconfirmed::new(Evidence::path(p), *r)).collect();
    Ci { workflows, unconfirmed }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> WorkflowState {
        analyze("w.yml", yaml::parse(text, 1).unwrap())
    }

    #[test]
    fn finds_tests_and_flags() {
        let state = parse(
            "on: [pull_request]\njobs:\n  t:\n    continue-on-error: ${{ matrix.experimental }}\n    steps:\n      - uses: actions/checkout@v4\n      - name: Test\n        run: |\n          npm ci\n          npm test\n        continue-on-error: false\n",
        );
        let WorkflowState::Parsed(d) = state else { panic!("{state:?}") };
        assert!(d.pull_request.is_some());
        assert_eq!(d.tests.len(), 1);
        let t = &d.tests[0];
        assert_eq!((t.step_flag, t.job_flag, t.named), (Flag::False, Flag::Other, true));
        assert_eq!(t.evidence.field.as_deref(), Some("jobs.t.steps[1].run"));
        assert_eq!(t.evidence.line, Some(8));
    }

    #[test]
    fn invalid_structures() {
        assert!(matches!(parse("name: x\n"), WorkflowState::Invalid { .. }));
        assert!(matches!(parse("jobs: {}\n"), WorkflowState::Invalid { .. }));
        assert!(matches!(parse("- a\n"), WorkflowState::Invalid { .. }));
    }

    #[test]
    fn reusable_and_complex_are_uncertain() {
        let WorkflowState::Parsed(d) = parse("jobs:\n  a:\n    uses: ./.github/workflows/x.yml\n  b:\n    steps:\n      - run: npm ci && npm test\n      - run: echo hi > out\n")
        else {
            panic!()
        };
        assert!(d.tests.is_empty());
        let reasons: Vec<Reason> = d.uncertain.iter().map(|u| u.reason).collect();
        assert_eq!(reasons, vec![Reason::ReusableWorkflow, Reason::ComplexCommand]);
    }

    fn swallow(text: &str) -> (usize, usize) {
        let WorkflowState::Parsed(d) = parse(text) else { panic!() };
        let t = &d.tests[0];
        (t.swallowed.len(), t.swallow_unsure.len())
    }

    #[test]
    fn failures_lost_by_the_shell() {
        let head = "jobs:\n  t:\n    runs-on: ubuntu-latest\n    steps:\n";
        assert_eq!(swallow(&format!("{head}      - run: npm test || true\n")), (1, 0));
        assert_eq!(swallow(&format!("{head}      - run: npm test | tee log\n")), (1, 0));
        assert_eq!(swallow(&format!("{head}      - run: npm test | tee log\n        shell: bash\n")), (0, 0));
        assert_eq!(swallow(&format!("{head}      - run: npm test\n")), (0, 0));
        let defaults = "defaults:\n  run:\n    shell: bash\njobs:\n  t:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo test | tee x\n";
        assert_eq!(swallow(defaults), (0, 0));
        let windows = "jobs:\n  t:\n    runs-on: windows-latest\n    steps:\n      - run: npm test | tee x\n";
        assert_eq!(swallow(windows), (0, 1));
        let matrix = "jobs:\n  t:\n    runs-on: ${{ matrix.os }}\n    strategy:\n      matrix:\n        os: [ubuntu-latest, windows-latest]\n    steps:\n      - run: npm test | tee x\n";
        assert_eq!(swallow(matrix), (1, 0));
        let dynamic = "jobs:\n  t:\n    runs-on: ${{ inputs.runner }}\n    steps:\n      - run: npm test | tee x\n";
        assert_eq!(swallow(dynamic), (0, 1));
    }

    #[test]
    fn artifacts_and_summary() {
        let WorkflowState::Parsed(d) = parse("jobs:\n  a:\n    steps:\n      - run: cargo test\n      - run: echo ok >> $GITHUB_STEP_SUMMARY\n      - uses: actions/upload-artifact@v4\n        with:\n          path: out/\n")
        else {
            panic!()
        };
        assert!(d.artifact.is_some());
        assert!(d.step_summary.is_some());
        assert!(!d.tests[0].named);
    }
}
