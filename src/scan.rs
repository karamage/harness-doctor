//! Enumerating and reading the allowed inputs (see README「個人情報とファイルの扱い」).
//!
//! This is the only module that touches the file system. It never follows symbolic links
//! below the root, never opens anything but regular files, never writes, and records a
//! [`Reason`] for every input it could not confirm instead of treating it as absent.
//! Names are matched against real directory entries, so matching is case-sensitive even on
//! case-insensitive file systems.

use crate::reason::Reason;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// Reading limits. The defaults are the product settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max_file_bytes: u64,
    pub max_total_bytes: u64,
    pub max_candidates: usize,
    pub max_depth: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { max_file_bytes: 1024 * 1024, max_total_bytes: 32 * 1024 * 1024, max_candidates: 2_000, max_depth: 12 }
    }
}

/// Directory names skipped while enumerating.
const EXCLUDED_DIRS: [&str; 7] = [".git", "node_modules", "target", "dist", "vendor", ".next", ".venv"];
const EXCLUDED_PATHS: [&str; 1] = [".harness/.snapshots"];

/// Root files that may be read when present.
pub const FIXED_FILES: [&str; 19] = [
    "AGENTS.md",
    "CLAUDE.md",
    "README.md",
    "README.ja.md",
    "package.json",
    "Cargo.toml",
    "spec.md",
    "SPEC.md",
    ".claude/settings.json",
    ".github/CODEOWNERS",
    "CODEOWNERS",
    "docs/CODEOWNERS",
    ".mcp.json",
    ".cursor/mcp.json",
    ".vscode/mcp.json",
    ".codex/config.toml",
    "Makefile",
    "GNUmakefile",
    "makefile",
];

/// Directories of path-scoped rule files and the suffix each one uses.
pub const RULE_DIRS: [(&str, &str); 3] =
    [(".claude/rules", ".md"), (".cursor/rules", ".mdc"), (".github/instructions", ".instructions.md")];

/// What a root-relative path refers to, checked without following links.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Missing,
    File,
    Dir,
    /// Exists but is neither a regular file nor a directory.
    Other,
    /// A link on the way, or a directory that could not be listed.
    Unconfirmed(Reason),
}

/// The result of reading an input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadOutcome {
    Missing,
    /// UTF-8 text with any BOM removed. Line endings are kept as found.
    Text(String),
    Unreadable(Reason),
}

/// The files matching one input pattern, plus the entries that could not be confirmed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    pub files: Vec<String>,
    pub issues: Vec<(String, Reason)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    File,
    Dir,
    Symlink,
    Other,
}

/// Entries of a directory: valid UTF-8 names, and lossy names that are not UTF-8.
type DirEntries = (BTreeMap<String, Kind>, Vec<(String, Kind)>);

#[derive(Debug, Clone)]
enum DirState {
    Entries { names: BTreeMap<String, Kind>, non_utf8: Vec<(String, Kind)> },
    Unconfirmed(Reason),
}

/// Whether a file name looks like it holds secrets; such files are never opened.
pub fn is_secret_name(name: &str) -> bool {
    name == ".env"
        || name.starts_with(".env.")
        || name.ends_with(".pem")
        || name.ends_with(".key")
        || name.contains(".local.")
}

fn file_name(rel: &str) -> &str {
    rel.rsplit('/').next().unwrap_or(rel)
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

fn depth(rel: &str) -> usize {
    rel.split('/').count()
}

/// A read-only view of the inputs under one root, read once in lexicographic order.
#[derive(Debug)]
pub struct Snapshot {
    root: PathBuf,
    limits: Limits,
    files: BTreeMap<String, ReadOutcome>,
    /// `.claude/skills/*/SKILL.md` and `.agents/skills/*/SKILL.md`
    pub skills: Listing,
    /// `spec.md`, `SPEC.md`, `specs/**/*.md`, `docs/specs/**/*.md`
    pub specs: Listing,
    /// `.github/workflows/*.yml` and `*.yaml`
    pub ci_workflows: Listing,
    /// `.harness/workflows/*.md`
    pub studio_workflows: Listing,
    /// `.claude/rules/**/*.md`, `.cursor/rules/**/*.mdc`, `.github/instructions/**/*.instructions.md`
    pub rule_files: Listing,
    dirs: RefCell<HashMap<String, DirState>>,
    candidates: usize,
}

static MISSING: ReadOutcome = ReadOutcome::Missing;

impl Snapshot {
    /// Enumerate and read all allowed inputs under `root`, which must already be canonical.
    pub fn load(root: &Path, limits: Limits) -> Snapshot {
        let mut snap = Snapshot {
            root: root.to_path_buf(),
            limits,
            files: BTreeMap::new(),
            skills: Listing::default(),
            specs: Listing::default(),
            ci_workflows: Listing::default(),
            studio_workflows: Listing::default(),
            rule_files: Listing::default(),
            dirs: RefCell::new(HashMap::new()),
            candidates: 0,
        };

        // Fixed files count toward the candidate limit first.
        let mut to_read: BTreeSet<String> = BTreeSet::new();
        for rel in FIXED_FILES {
            match snap.lookup(rel) {
                Entry::Missing => {
                    snap.files.insert(rel.to_string(), ReadOutcome::Missing);
                }
                Entry::File => {
                    if snap.take_candidate() {
                        to_read.insert(rel.to_string());
                    } else {
                        snap.files.insert(rel.to_string(), ReadOutcome::Unreadable(Reason::CandidateLimit));
                    }
                }
                Entry::Dir | Entry::Other => {
                    snap.files.insert(rel.to_string(), ReadOutcome::Unreadable(Reason::NotRegular));
                }
                Entry::Unconfirmed(reason) => {
                    snap.files.insert(rel.to_string(), ReadOutcome::Unreadable(reason));
                }
            }
        }

        let mut skills = Listing::default();
        for base in [".claude/skills", ".agents/skills"] {
            snap.list_skills(base, &mut skills);
        }
        let mut ci = Listing::default();
        snap.list_flat(".github/workflows", &[".yml", ".yaml"], &mut ci);
        let mut studio = Listing::default();
        snap.list_flat(".harness/workflows", &[".md"], &mut studio);

        let mut specs = Listing::default();
        for rel in ["spec.md", "SPEC.md"] {
            if to_read.contains(rel) {
                specs.files.push(rel.to_string());
            } else if let Some(ReadOutcome::Unreadable(reason)) = snap.files.get(rel) {
                specs.issues.push((rel.to_string(), *reason));
            }
        }
        for base in ["specs", "docs/specs"] {
            snap.list_recursive(base, ".md", &mut specs);
        }

        let mut rule_files = Listing::default();
        for (base, ext) in RULE_DIRS {
            snap.list_recursive(base, ext, &mut rule_files);
        }

        for listing in [&mut skills, &mut ci, &mut studio, &mut specs, &mut rule_files] {
            listing.files.sort();
            listing.files.dedup();
            listing.issues.sort();
            listing.issues.dedup();
            to_read.extend(listing.files.iter().cloned());
        }

        // Read in lexicographic order so that the total budget is spent deterministically.
        let mut total: u64 = 0;
        for rel in to_read {
            let outcome = snap.read_file(&rel, &mut total);
            snap.files.insert(rel, outcome);
        }

        snap.skills = skills;
        snap.specs = specs;
        snap.ci_workflows = ci;
        snap.studio_workflows = studio;
        snap.rule_files = rule_files;
        snap
    }

    /// The read result of a fixed or enumerated input. Unknown paths read as missing.
    pub fn read(&self, rel: &str) -> &ReadOutcome {
        self.files.get(rel).unwrap_or(&MISSING)
    }

    /// Check what a normalized root-relative path refers to, without opening it.
    pub fn probe(&self, rel: &str) -> Entry {
        self.lookup(rel)
    }

    /// When `rel` is a symbolic link whose own text names a regular file inside the root
    /// (`CLAUDE.md -> AGENTS.md`), that file's root-relative path. The link is never followed:
    /// only its text is read, resolved lexically, and the result checked without links.
    pub fn alias(&self, rel: &str) -> Option<String> {
        if self.lookup(rel) != Entry::Unconfirmed(Reason::Symlink) {
            return None;
        }
        let (dir, _) = rel.rsplit_once('/').unwrap_or(("", rel));
        if !dir.is_empty() && self.lookup(dir) != Entry::Dir {
            return None;
        }
        let text = fs::read_link(self.root.join(rel)).ok()?;
        let target = normalize(dir, text.to_str()?).ok()?;
        (self.lookup(&target) == Entry::File).then_some(target)
    }

    fn take_candidate(&mut self) -> bool {
        if self.candidates >= self.limits.max_candidates {
            false
        } else {
            self.candidates += 1;
            true
        }
    }

    fn dir_state(&self, rel: &str) -> DirState {
        if let Some(state) = self.dirs.borrow().get(rel) {
            return state.clone();
        }
        let path = if rel.is_empty() { self.root.clone() } else { self.root.join(rel) };
        let state = match fs::read_dir(&path) {
            Err(e) => DirState::Unconfirmed(io_reason(&e)),
            Ok(iter) => {
                let mut names = BTreeMap::new();
                let mut non_utf8 = Vec::new();
                let mut failed = None;
                for entry in iter {
                    let entry = match entry {
                        Ok(entry) => entry,
                        Err(e) => {
                            failed = Some(io_reason(&e));
                            break;
                        }
                    };
                    let kind = match entry.file_type() {
                        Ok(t) if t.is_symlink() => Kind::Symlink,
                        Ok(t) if t.is_dir() => Kind::Dir,
                        Ok(t) if t.is_file() => Kind::File,
                        Ok(_) => Kind::Other,
                        Err(e) => {
                            failed = Some(io_reason(&e));
                            break;
                        }
                    };
                    match entry.file_name().into_string() {
                        Ok(name) => {
                            names.insert(name, kind);
                        }
                        Err(os) => non_utf8.push((os.to_string_lossy().into_owned(), kind)),
                    }
                }
                match failed {
                    Some(reason) => DirState::Unconfirmed(reason),
                    None => {
                        non_utf8.sort_by(|a, b| a.0.cmp(&b.0));
                        DirState::Entries { names, non_utf8 }
                    }
                }
            }
        };
        self.dirs.borrow_mut().insert(rel.to_string(), state.clone());
        state
    }

    fn lookup(&self, rel: &str) -> Entry {
        let parts: Vec<&str> = rel.split('/').collect();
        let mut dir = String::new();
        for (i, part) in parts.iter().enumerate() {
            let last = i + 1 == parts.len();
            let kind = match self.dir_state(&dir) {
                DirState::Unconfirmed(reason) => return Entry::Unconfirmed(reason),
                DirState::Entries { names, .. } => match names.get(*part) {
                    None => return Entry::Missing,
                    Some(kind) => *kind,
                },
            };
            match (kind, last) {
                (Kind::Symlink, _) => return Entry::Unconfirmed(Reason::Symlink),
                (Kind::File, true) => return Entry::File,
                (Kind::Dir, true) => return Entry::Dir,
                (Kind::Other, true) => return Entry::Other,
                (Kind::Dir, false) => dir = join(&dir, part),
                (Kind::File | Kind::Other, false) => return Entry::Missing,
            }
        }
        Entry::Dir
    }

    /// Resolve a base directory for enumeration. Returns `None` when there is nothing to list.
    fn base_entries(&self, base: &str, listing: &mut Listing) -> Option<DirEntries> {
        match self.lookup(base) {
            Entry::Missing | Entry::File | Entry::Other => None,
            Entry::Unconfirmed(reason) => {
                listing.issues.push((base.to_string(), reason));
                None
            }
            Entry::Dir => match self.dir_state(base) {
                DirState::Unconfirmed(reason) => {
                    listing.issues.push((base.to_string(), reason));
                    None
                }
                DirState::Entries { names, non_utf8 } => Some((names, non_utf8)),
            },
        }
    }

    fn add_file(&mut self, rel: String, listing: &mut Listing) {
        if self.take_candidate() {
            listing.files.push(rel);
        } else {
            listing.issues.push((rel, Reason::CandidateLimit));
        }
    }

    fn list_skills(&mut self, base: &str, listing: &mut Listing) {
        let Some((names, non_utf8)) = self.base_entries(base, listing) else { return };
        for (name, _) in non_utf8 {
            listing.issues.push((join(base, &name), Reason::NonUtf8Path));
        }
        for (name, kind) in names {
            let dir = join(base, &name);
            if EXCLUDED_DIRS.contains(&name.as_str()) {
                continue;
            }
            match kind {
                Kind::Symlink => listing.issues.push((dir, Reason::Symlink)),
                Kind::Dir => {
                    let skill = join(&dir, "SKILL.md");
                    match self.lookup(&skill) {
                        Entry::Missing => {}
                        Entry::File => self.add_file(skill, listing),
                        Entry::Dir | Entry::Other => listing.issues.push((skill, Reason::NotRegular)),
                        Entry::Unconfirmed(reason) => listing.issues.push((skill, reason)),
                    }
                }
                Kind::File | Kind::Other => {}
            }
        }
    }

    fn list_flat(&mut self, base: &str, exts: &[&str], listing: &mut Listing) {
        let Some((names, non_utf8)) = self.base_entries(base, listing) else { return };
        let matches = |name: &str| exts.iter().any(|ext| name.ends_with(ext));
        for (name, _) in non_utf8 {
            if matches(&name) {
                listing.issues.push((join(base, &name), Reason::NonUtf8Path));
            }
        }
        for (name, kind) in names {
            if !matches(&name) {
                continue;
            }
            let rel = join(base, &name);
            match kind {
                Kind::File => self.add_file(rel, listing),
                Kind::Symlink => listing.issues.push((rel, Reason::Symlink)),
                Kind::Other => listing.issues.push((rel, Reason::NotRegular)),
                Kind::Dir => {}
            }
        }
    }

    fn list_recursive(&mut self, base: &str, ext: &str, listing: &mut Listing) {
        let Some((names, non_utf8)) = self.base_entries(base, listing) else { return };
        self.walk(base, names, non_utf8, ext, listing);
    }

    fn walk(
        &mut self,
        dir: &str,
        names: BTreeMap<String, Kind>,
        non_utf8: Vec<(String, Kind)>,
        ext: &str,
        listing: &mut Listing,
    ) {
        if self.candidates >= self.limits.max_candidates {
            // Stop walking huge trees once the limit is reached; the rest is unconfirmed.
            listing.issues.push((dir.to_string(), Reason::CandidateLimit));
            return;
        }
        for (name, kind) in non_utf8 {
            if kind != Kind::File || name.ends_with(ext) {
                listing.issues.push((join(dir, &name), Reason::NonUtf8Path));
            }
        }
        for (name, kind) in names {
            let rel = join(dir, &name);
            match kind {
                Kind::Dir => {
                    if EXCLUDED_DIRS.contains(&name.as_str()) || EXCLUDED_PATHS.contains(&rel.as_str()) {
                        continue;
                    }
                    if depth(&rel) >= self.limits.max_depth {
                        listing.issues.push((rel, Reason::DepthLimit));
                        continue;
                    }
                    match self.dir_state(&rel) {
                        DirState::Unconfirmed(reason) => listing.issues.push((rel, reason)),
                        DirState::Entries { names, non_utf8 } => self.walk(&rel, names, non_utf8, ext, listing),
                    }
                }
                Kind::File if name.ends_with(ext) => self.add_file(rel, listing),
                Kind::File => {}
                Kind::Symlink => listing.issues.push((rel, Reason::Symlink)),
                Kind::Other if name.ends_with(ext) => listing.issues.push((rel, Reason::NotRegular)),
                Kind::Other => {}
            }
        }
    }

    fn read_file(&self, rel: &str, total: &mut u64) -> ReadOutcome {
        if is_secret_name(file_name(rel)) {
            return ReadOutcome::Unreadable(Reason::Secret);
        }
        let file = match open_no_follow(&self.root.join(rel)) {
            Ok(file) => file,
            Err(e) => return ReadOutcome::Unreadable(io_reason(&e)),
        };
        let meta = match file.metadata() {
            Ok(meta) => meta,
            Err(e) => return ReadOutcome::Unreadable(io_reason(&e)),
        };
        if !meta.is_file() {
            return ReadOutcome::Unreadable(Reason::NotRegular);
        }
        if meta.len() > self.limits.max_file_bytes {
            return ReadOutcome::Unreadable(Reason::TooLarge);
        }
        if *total + meta.len() > self.limits.max_total_bytes {
            return ReadOutcome::Unreadable(Reason::TotalBudget);
        }
        let mut bytes = Vec::with_capacity(meta.len() as usize);
        if let Err(e) = file.take(self.limits.max_file_bytes + 1).read_to_end(&mut bytes) {
            return ReadOutcome::Unreadable(io_reason(&e));
        }
        if bytes.len() as u64 > self.limits.max_file_bytes {
            return ReadOutcome::Unreadable(Reason::TooLarge);
        }
        *total += bytes.len() as u64;
        match String::from_utf8(bytes) {
            Ok(mut text) => {
                if text.starts_with('\u{feff}') {
                    text.drain(..'\u{feff}'.len_utf8());
                }
                ReadOutcome::Text(text)
            }
            Err(_) => ReadOutcome::Unreadable(Reason::NotUtf8),
        }
    }
}

#[cfg(unix)]
fn open_no_follow(path: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    // O_NONBLOCK keeps a FIFO swapped in after enumeration from blocking the scan.
    OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC).open(path)
}

#[cfg(not(unix))]
fn open_no_follow(path: &Path) -> io::Result<File> {
    OpenOptions::new().read(true).open(path)
}

fn io_reason(e: &io::Error) -> Reason {
    #[cfg(unix)]
    if e.raw_os_error() == Some(libc::ELOOP) {
        return Reason::Symlink;
    }
    match e.kind() {
        io::ErrorKind::PermissionDenied => Reason::PermissionDenied,
        _ => Reason::Io,
    }
}

/// Split a reference into normal root-relative components, rejecting escapes.
///
/// Returns `Err(Reason::AbsolutePath)` for absolute paths and `Err(Reason::OutsideRoot)` when
/// `..` climbs above `base`.
pub fn normalize(base: &str, reference: &str) -> Result<String, Reason> {
    if reference.starts_with('/') {
        return Err(Reason::AbsolutePath);
    }
    let mut parts: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    for part in reference.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err(Reason::OutsideRoot);
                }
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        return Err(Reason::OutsideRoot);
    }
    Ok(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_names() {
        for name in [".env", ".env.production", "id.pem", "tls.key", "CLAUDE.local.md", "a.local.json"] {
            assert!(is_secret_name(name), "{name}");
        }
        for name in ["env", "AGENTS.md", "keys.md", "local.md", "environment.yml"] {
            assert!(!is_secret_name(name), "{name}");
        }
    }

    #[test]
    fn normalize_paths() {
        assert_eq!(normalize("", "docs/a.md"), Ok("docs/a.md".into()));
        assert_eq!(normalize("", "./docs/../docs/a.md"), Ok("docs/a.md".into()));
        assert_eq!(normalize("", "../x.md"), Err(Reason::OutsideRoot));
        assert_eq!(normalize("", "docs/../../x.md"), Err(Reason::OutsideRoot));
        assert_eq!(normalize("", "/etc/x.md"), Err(Reason::AbsolutePath));
        assert_eq!(normalize("sub", "../x.md"), Ok("x.md".into()));
    }
}
