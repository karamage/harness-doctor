#![allow(dead_code)]
//! Test helpers: throwaway repositories and convenient access to results.

use harness_doctor::{diagnose, Category, Options, Report, RuleResult, Status};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A temporary directory removed on drop. Uses only `std` so that tests need no extra crates.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new() -> TempDir {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos();
        let name =
            format!("harness-doctor-test-{}-{}-{nanos}", std::process::id(), COUNTER.fetch_add(1, Ordering::SeqCst));
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir(&path).expect("create temp dir");
        TempDir { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub fn tempdir() -> TempDir {
    TempDir::new()
}

pub struct Repo {
    dir: TempDir,
}

impl Repo {
    pub fn new() -> Repo {
        Repo { dir: TempDir::new() }
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    pub fn file(self, rel: &str, content: impl AsRef<[u8]>) -> Repo {
        self.write(rel, content);
        self
    }

    pub fn write(&self, rel: &str, content: impl AsRef<[u8]>) {
        let p = self.dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
    }

    pub fn remove(&self, rel: &str) {
        std::fs::remove_file(self.dir.path().join(rel)).unwrap();
    }

    pub fn dir(self, rel: &str) -> Repo {
        std::fs::create_dir_all(self.dir.path().join(rel)).unwrap();
        self
    }

    #[cfg(unix)]
    pub fn symlink(self, rel: &str, target: impl AsRef<Path>) -> Repo {
        let p = self.dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(target, p).unwrap();
        self
    }

    pub fn report(&self, scope: &[Category]) -> Report {
        diagnose(self.path(), &Options { scope: scope.to_vec(), ..Options::default() }).expect("diagnose")
    }

    pub fn all(&self) -> Report {
        self.report(&[])
    }

    pub fn result(&self, id: &str) -> RuleResult {
        let rule = harness_doctor::rules::find(id).expect("known id");
        result_of(&self.report(&[rule.category]), id)
    }

    pub fn status(&self, id: &str) -> Status {
        self.result(id).status
    }

    pub fn cli(&self, args: &[&str]) -> Output {
        cli_in(self.path(), args)
    }
}

pub fn result_of(report: &Report, id: &str) -> RuleResult {
    report.results.iter().find(|r| r.id == id).cloned().unwrap_or_else(|| panic!("{id} not in report"))
}

pub fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_harness"))
}

/// Run `harness doctor <path> <args...>` with a clean environment.
pub fn cli_in(path: &Path, args: &[&str]) -> Output {
    let mut cmd = Command::new(bin());
    cmd.arg("doctor").arg(path).args(args).env_clear().env("NO_COLOR", "1");
    cmd.output().expect("run harness")
}

pub fn run(args: &[&str]) -> Output {
    Command::new(bin()).args(args).env_clear().output().expect("run harness")
}

pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

pub fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).expect("utf-8 stdout")
}

pub fn stderr(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).expect("utf-8 stderr")
}

pub fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

pub const WORKFLOW_HEAD: &str = "on: [pull_request]\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n";
