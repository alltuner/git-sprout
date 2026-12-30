// ABOUTME: Runs the binary as the git shim, with a `git` link to it first on PATH, the
// ABOUTME: way a coding agent finds it: worktree add is accelerated, the rest is plain git.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

/// Global options in the shape Claude Code puts before its `worktree add`: about 45
/// `-c` pairs, one of them a value with spaces, semicolons and `$1`.
const AGENT_CONFIG: &[&str] = &[
    "core.askPass=",
    "protocol.ext.allow=never",
    "submodule.recurse=false",
    "checkout.workers=12",
    "core.fsmonitor=false",
    "core.sshCommand=ssh",
    "credential.helper=",
    "gc.auto=0",
    "maintenance.auto=false",
    "fetch.recurseSubmodules=false",
    "diff.external=",
    "color.ui=never",
    "core.pager=cat",
    "pager.branch=false",
    "log.showSignature=false",
    "commit.gpgSign=false",
    "tag.gpgSign=false",
    "push.gpgSign=false",
    "core.editor=true",
    "sequence.editor=true",
    "merge.autoStash=false",
    "rebase.autoStash=false",
    "pull.rebase=false",
    "advice.detachedHead=false",
    "advice.statusHints=false",
    "advice.pushNonFastForward=false",
    "advice.resolveConflict=false",
    "advice.implicitIdentity=false",
    "advice.waitingForEditor=false",
    "advice.addEmptyPathspec=false",
    "advice.addIgnoredFile=false",
    "advice.checkoutAmbiguousRemoteBranchName=false",
    "advice.commitBeforeMerge=false",
    "advice.forceDeleteBranch=false",
    "advice.ignoredHook=false",
    "advice.mergeConflict=false",
    "advice.nestedTag=false",
    "advice.rmHints=false",
    "advice.skippedCherryPicks=false",
    "advice.worktreeAddOrphan=false",
    "core.longpaths=true",
    "protocol.file.allow=user",
    "http.followRedirects=initial",
    "user.useConfigOnly=false",
    "alias.agent-echo=!f() { echo \"$1\"; }; f",
];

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
            "sprout-shim-{name}-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        Sandbox(root)
    }

    /// A directory holding `git`, a link to the binary under test (a copy on Windows).
    fn shim_dir(&self) -> PathBuf {
        let directory = self.0.join("shim");
        fs::create_dir_all(&directory).unwrap();
        let binary = Path::new(env!("CARGO_BIN_EXE_git-sprout"));
        #[cfg(unix)]
        std::os::unix::fs::symlink(binary, directory.join("git")).unwrap();
        #[cfg(not(unix))]
        fs::copy(binary, directory.join("git.exe")).unwrap();
        directory
    }
}

fn shim_in(directory: &Path) -> PathBuf {
    directory.join(if cfg!(windows) { "git.exe" } else { "git" })
}

/// A command with the harness's fixed identity and no machine configuration.
fn isolated(program: &Path, cwd: &Path, path: &std::ffi::OsStr) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(cwd)
        .env("PATH", path)
        .env_remove("SPROUT_REAL_GIT")
        .env_remove("SPROUT_DISABLE")
        .env_remove("SPROUT_STATS")
        .env_remove("SPROUT_STATS_FILE")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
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

fn real_path() -> std::ffi::OsString {
    std::env::var_os("PATH").unwrap()
}

fn with_shim_first(shim_dir: &Path) -> std::ffi::OsString {
    std::env::join_paths(
        std::iter::once(shim_dir.to_path_buf()).chain(std::env::split_paths(&real_path())),
    )
    .unwrap()
}

fn plain_git(cwd: &Path, args: &[&str]) -> String {
    let output = isolated(Path::new("git"), cwd, &real_path())
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// A repository with a few committed files, and the commit they are in.
fn repository(sandbox: &Sandbox) -> (PathBuf, String) {
    let repo = sandbox.0.join("repo");
    fs::create_dir(&repo).unwrap();
    plain_git(&repo, &["init", "-q", "--object-format=sha1"]);
    plain_git(&repo, &["config", "core.autocrlf", "false"]);
    fs::create_dir(repo.join("src")).unwrap();
    for index in 0..20 {
        fs::write(
            repo.join("src").join(format!("file{index}.txt")),
            format!("contents of file {index}\n").repeat(200),
        )
        .unwrap();
    }
    fs::write(repo.join("README"), "a fixture\n").unwrap();
    plain_git(&repo, &["add", "."]);
    plain_git(&repo, &["commit", "-qm", "fixture"]);
    // A stat-clean source index, so its working copy can be trusted as a clone source.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    plain_git(&repo, &["update-index", "--refresh"]);
    let head = plain_git(&repo, &["rev-parse", "HEAD"]);
    (repo, head)
}

fn agent_globals() -> Vec<String> {
    AGENT_CONFIG
        .iter()
        .flat_map(|pair| ["-c".to_string(), pair.to_string()])
        .collect()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn an_agent_shaped_worktree_add_is_accelerated_through_the_shim() {
    let sandbox = Sandbox::new("agent");
    let (repo, head) = repository(&sandbox);
    let shim_dir = sandbox.shim_dir();
    let stats_file = sandbox.0.join("stats.jsonl");
    let destination = repo.join(".claude").join("worktrees").join("task");

    let output = isolated(&shim_in(&shim_dir), &repo, &with_shim_first(&shim_dir))
        .args(agent_globals())
        .args(["worktree", "add", "--no-track", "-B", "worktree-task"])
        .arg(&destination)
        .arg(format!("{head}^{{commit}}"))
        .env("SPROUT_STATS", "1")
        .env("SPROUT_STATS_FILE", &stats_file)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));

    let records = fs::read_to_string(&stats_file).unwrap();
    let records: Vec<serde_json::Value> = records
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 1, "one add, one record: {records:?}");
    let record = &records[0];
    let reason = record["fallback_reason"].as_str().unwrap_or("");
    if reason.starts_with("cloning a file failed") {
        println!("this filesystem has no block cloning: {reason}");
    } else {
        assert_eq!(record["fell_back"], false, "{record}");
        assert!(record["cloned"].as_u64().unwrap() > 0, "{record}");
    }

    assert_eq!(plain_git(&destination, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        plain_git(&destination, &["symbolic-ref", "HEAD"]),
        "refs/heads/worktree-task"
    );
    assert_eq!(
        plain_git(
            &destination,
            &["status", "--porcelain", "--untracked-files=all"]
        ),
        ""
    );
    assert_eq!(
        fs::read_to_string(destination.join("src").join("file3.txt")).unwrap(),
        "contents of file 3\n".repeat(200)
    );
}

#[test]
fn other_commands_pass_through_unchanged() {
    let sandbox = Sandbox::new("passthrough");
    let (repo, head) = repository(&sandbox);
    let shim_dir = sandbox.shim_dir();
    let shim = shim_in(&shim_dir);
    let path = with_shim_first(&shim_dir);
    let stats_file = sandbox.0.join("stats.jsonl");

    let output = isolated(&shim, &repo, &path)
        .args(agent_globals())
        .args(["rev-parse", "HEAD"])
        .env("SPROUT_STATS", "1")
        .env("SPROUT_STATS_FILE", &stats_file)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), head);
    assert!(
        !stats_file.exists(),
        "a pass-through must not write statistics"
    );

    // The value with shell syntax reaches git intact: the alias prints its argument.
    let output = isolated(&shim, &repo, &path)
        .args(agent_globals())
        .args(["agent-echo", "a b; $2"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "a b; $2");

    // Exit status and stderr are git's own.
    let ours = isolated(&shim, &repo, &path)
        .args(["rev-parse", "--verify", "no-such-ref"])
        .output()
        .unwrap();
    let theirs = isolated(Path::new("git"), &repo, &real_path())
        .args(["rev-parse", "--verify", "no-such-ref"])
        .output()
        .unwrap();
    assert_eq!(ours.status.code(), theirs.status.code());
    assert_eq!(ours.stderr, theirs.stderr);

    // Stdin reaches git.
    let mut child = isolated(&shim, &repo, &path)
        .args(["hash-object", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        child.stdin.take().unwrap().write_all(b"hello\n").unwrap();
    }
    let output = child.wait_with_output().unwrap();
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "ce013625030ba8dba906f756967f9e9ca394464a"
    );
}

#[test]
fn nested_git_calls_get_the_real_git() {
    let sandbox = Sandbox::new("nested");
    let (repo, _) = repository(&sandbox);
    let shim_dir = sandbox.shim_dir();
    let output = isolated(&shim_in(&shim_dir), &repo, &with_shim_first(&shim_dir))
        .args(["-c", "alias.real=!printf '%s' \"$SPROUT_REAL_GIT\"", "real"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    let named = PathBuf::from(String::from_utf8(output.stdout).unwrap());
    assert!(named.is_absolute(), "{}", named.display());
    assert!(
        !named.starts_with(&shim_dir),
        "SPROUT_REAL_GIT names the shim: {}",
        named.display()
    );
}

#[test]
fn a_shim_with_no_real_git_fails_instead_of_running_itself() {
    let sandbox = Sandbox::new("alone");
    let shim_dir = sandbox.shim_dir();
    let shim = shim_in(&shim_dir);

    let output = isolated(&shim, &sandbox.0, shim_dir.as_os_str())
        .arg("version")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(128));
    assert!(
        stderr(&output).contains("no git on PATH"),
        "{}",
        stderr(&output)
    );

    let output = isolated(&shim, &sandbox.0, &with_shim_first(&shim_dir))
        .env("SPROUT_REAL_GIT", &shim)
        .arg("version")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(128));
    assert!(
        stderr(&output).contains("SPROUT_REAL_GIT names the git shim"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn sprout_disable_sends_worktree_add_to_git() {
    let sandbox = Sandbox::new("disable");
    let (repo, _) = repository(&sandbox);
    let shim_dir = sandbox.shim_dir();
    let stats_file = sandbox.0.join("stats.jsonl");
    let destination = sandbox.0.join("wt");
    let output = isolated(&shim_in(&shim_dir), &repo, &with_shim_first(&shim_dir))
        .args(["worktree", "add", "-q"])
        .arg(&destination)
        .env("SPROUT_DISABLE", "1")
        .env("SPROUT_STATS", "1")
        .env("SPROUT_STATS_FILE", &stats_file)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    let record: serde_json::Value =
        serde_json::from_str(fs::read_to_string(&stats_file).unwrap().trim()).unwrap();
    assert_eq!(record["fell_back"], true);
    assert_eq!(record["fallback_reason"], "SPROUT_DISABLE=1");
    assert!(destination.join("README").is_file());
}
