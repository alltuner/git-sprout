// ABOUTME: Proves a worktree add run with the source repository named by GIT_DIR and
// ABOUTME: GIT_WORK_TREE, or their options, fills the new worktree and keeps the source intact.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The uncommitted edit the source checkout holds while a worktree is added.
const EDIT: &str = "an uncommitted edit\n";

struct Sandbox(PathBuf);

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Sandbox {
    fn new(name: &str) -> Sandbox {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "sprout-repo-env-{name}-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        Sandbox(fs::canonicalize(root).unwrap())
    }
}

/// A command with no repository in its environment, a fixed identity and no machine
/// configuration.
fn isolated(program: &Path, cwd: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(cwd);
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_PREFIX",
        "SPROUT_DISABLE",
        "SPROUT_STATS",
        "SPROUT_STATS_FILE",
        "SPROUT_REAL_GIT",
        "SPROUT_SHIM_DEPTH",
    ] {
        command.env_remove(name);
    }
    command
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
        .env("GIT_COMMITTER_NAME", "Fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
        .stdin(Stdio::null());
    command
}

/// Runs plain git and returns its stdout with only the final newline removed, so a
/// status line keeps its leading space.
fn git(cwd: &Path, args: &[&str]) -> String {
    let output = isolated(Path::new("git"), cwd).args(args).output().unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .trim_end_matches(['\n', '\r'])
        .to_owned()
}

/// A repository with committed files, a stat-clean index so its working copy can be
/// trusted as a clone source, `.claude/` excluded the way a coding agent excludes it,
/// and an uncommitted edit to `README`.
fn source_repository(sandbox: &Sandbox) -> PathBuf {
    let source = sandbox.0.join("source");
    fs::create_dir_all(source.join("src")).unwrap();
    git(&source, &["init", "-q", "--object-format=sha1"]);
    git(&source, &["config", "core.autocrlf", "false"]);
    for index in 0..20 {
        fs::write(
            source.join("src").join(format!("file{index}.txt")),
            format!("contents of file {index}\n").repeat(200),
        )
        .unwrap();
    }
    fs::write(source.join("README"), "a fixture\n").unwrap();
    git(&source, &["add", "."]);
    git(&source, &["commit", "-qm", "fixture"]);
    fs::write(
        source.join(".git").join("info").join("exclude"),
        ".claude/\n",
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    git(&source, &["update-index", "-q", "--refresh"]);
    fs::write(source.join("README"), format!("a fixture\n{EDIT}")).unwrap();
    source
}

/// How the caller names the source repository to git.
#[derive(Clone, Copy, Debug)]
enum Naming {
    /// `GIT_DIR`, `GIT_WORK_TREE` and `GIT_COMMON_DIR`, as Claude Code exports them.
    Environment,
    /// `GIT_DIR` alone, absolute, as a script that sets it by hand might.
    GitDirOnly,
    /// The `--git-dir` and `--work-tree` options.
    Options,
}

/// The global options and environment that name `source` this way.
fn naming(source: &Path, how: Naming) -> (Vec<OsString>, Vec<(&'static str, PathBuf)>) {
    let git_dir = source.join(".git");
    match how {
        Naming::Environment => (
            Vec::new(),
            vec![
                ("GIT_DIR", git_dir.clone()),
                ("GIT_WORK_TREE", source.to_path_buf()),
                ("GIT_COMMON_DIR", git_dir),
            ],
        ),
        Naming::GitDirOnly => (Vec::new(), vec![("GIT_DIR", git_dir)]),
        Naming::Options => {
            let mut git_dir_option = OsString::from("--git-dir=");
            git_dir_option.push(&git_dir);
            (
                vec![git_dir_option, "--work-tree".into(), source.into()],
                Vec::new(),
            )
        }
    }
}

/// Runs `<program> <globals> <subcommand…> -q --no-track -B <branch> <destination> HEAD`
/// from the source, with the source named the given way.
fn add(
    program: &Path,
    subcommand: &[&str],
    source: &Path,
    how: Naming,
    branch: &str,
    destination: &Path,
    stats_file: Option<&Path>,
) -> Output {
    let (globals, environment) = naming(source, how);
    let mut command = isolated(program, source);
    command
        .args(globals)
        .args(subcommand)
        .args(["-q", "--no-track", "-B", branch])
        .arg(destination)
        .arg("HEAD")
        .envs(environment);
    if let Some(stats_file) = stats_file {
        command
            .env("SPROUT_STATS", "1")
            .env("SPROUT_STATS_FILE", stats_file);
    }
    command.output().unwrap()
}

/// Every file under `root` outside `.git`, by its path relative to `root`.
fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().is_some_and(|name| name == ".git") {
                continue;
            }
            if path.is_dir() {
                pending.push(path);
            } else {
                let relative = path.strip_prefix(root).unwrap().to_path_buf();
                found.insert(relative, fs::read(&path).unwrap());
            }
        }
    }
    found
}

/// Whether the run was excused from cloning anything: a filesystem without block
/// cloning picks no backend, or one whose first clone fails.
fn filesystem_cannot_clone(stats: &serde_json::Value) -> bool {
    stats["clone_backend"] == "none"
        || stats["fallback_reason"]
            .as_str()
            .is_some_and(|reason| reason.starts_with("cloning a file failed"))
}

/// Adds a worktree with plain git and with git-sprout, both with the source named `how`,
/// and checks that the source checkout kept its edit and its index, that the new worktree
/// holds every file with a clean status, and that it matches what plain git made.
fn check(how: Naming, inside: bool) {
    let sandbox = Sandbox::new(&format!("{how:?}-{inside}"));
    let source = source_repository(&sandbox);
    let parent = if inside {
        source.join(".claude").join("worktrees")
    } else {
        sandbox.0.clone()
    };
    let control = parent.join("control");
    let candidate = parent.join("candidate");
    let stats_file = sandbox.0.join("stats.jsonl");

    let output = add(
        Path::new("git"),
        &["worktree", "add"],
        &source,
        how,
        "control",
        &control,
        None,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        git(
            &control,
            &["status", "--porcelain", "--untracked-files=all"]
        ),
        "",
        "plain git is the reference, so its worktree must be complete"
    );

    let index = source.join(".git").join("index");
    let index_before = fs::read(&index).unwrap();
    let output = add(
        sprout(),
        &["add"],
        &source,
        how,
        "candidate",
        &candidate,
        Some(&stats_file),
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    // Read before anything runs `git status` there, which may refresh the index.
    assert!(
        fs::read(&index).unwrap() == index_before,
        "the source index was rewritten"
    );
    assert_eq!(
        fs::read_to_string(source.join("README")).unwrap(),
        format!("a fixture\n{EDIT}"),
        "the source checkout lost its edit"
    );
    assert_eq!(git(&source, &["status", "--porcelain"]), " M README");

    assert_eq!(
        git(
            &candidate,
            &["status", "--porcelain", "--untracked-files=all"]
        ),
        ""
    );
    assert_eq!(
        git(&candidate, &["symbolic-ref", "HEAD"]),
        "refs/heads/candidate"
    );
    assert_eq!(
        git(&candidate, &["rev-parse", "HEAD"]),
        git(&control, &["rev-parse", "HEAD"])
    );
    let made = files(&candidate);
    assert_eq!(made.len(), 21, "{:?}", made.keys());
    assert!(
        made == files(&control),
        "the worktree differs from plain git's"
    );

    let stats: serde_json::Value =
        serde_json::from_str(fs::read_to_string(&stats_file).unwrap().trim()).unwrap();
    if !filesystem_cannot_clone(&stats) {
        assert!(
            stats["cloned"].as_u64().unwrap() > 0,
            "the clean files should have been cloned: {stats}"
        );
    }
}

fn sprout() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_git-sprout"))
}

#[test]
fn a_worktree_inside_a_source_named_by_the_environment() {
    check(Naming::Environment, true);
}

#[test]
fn a_worktree_outside_a_source_named_by_the_environment() {
    check(Naming::Environment, false);
}

#[test]
fn a_worktree_outside_a_source_named_by_git_dir_alone() {
    check(Naming::GitDirOnly, false);
}

#[test]
fn a_worktree_inside_a_source_named_by_options() {
    check(Naming::Options, true);
}

#[test]
fn a_worktree_outside_a_source_named_by_options() {
    check(Naming::Options, false);
}

/// A hook can export an index of its own. It describes the checkout the hook runs for,
/// so the new worktree neither writes nor reads it.
#[test]
fn an_inherited_index_file_is_left_alone() {
    let sandbox = Sandbox::new("index-file");
    let source = source_repository(&sandbox);
    let destination = sandbox.0.join("candidate");
    let other_index = sandbox.0.join("other-index");

    let output = isolated(sprout(), &source)
        .args(["add", "-q", "--detach"])
        .arg(&destination)
        .arg("HEAD")
        .env("GIT_INDEX_FILE", &other_index)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!other_index.exists(), "the inherited index was written");
    assert_eq!(
        git(
            &destination,
            &["status", "--porcelain", "--untracked-files=all"]
        ),
        ""
    );
    assert_eq!(files(&destination).len(), 21);
    assert_eq!(git(&source, &["status", "--porcelain"]), " M README");
}
