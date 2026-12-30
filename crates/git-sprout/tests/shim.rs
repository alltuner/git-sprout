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
        .env_remove("SPROUT_SHIM_DEPTH")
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

/// Claude Code runs its `worktree add` with `GIT_DIR`, `GIT_WORK_TREE` and
/// `GIT_COMMON_DIR` naming the source checkout, and puts the worktree inside it. The new
/// worktree gets every file, and the source keeps its uncommitted edit and its index.
#[test]
fn an_agent_worktree_add_under_the_source_repository_environment_keeps_the_source() {
    let sandbox = Sandbox::new("agent-environment");
    let (repo, head) = repository(&sandbox);
    fs::write(repo.join(".git").join("info").join("exclude"), ".claude/\n").unwrap();
    fs::write(repo.join("README"), "a fixture\nan uncommitted edit\n").unwrap();
    let index = repo.join(".git").join("index");
    let index_before = fs::read(&index).unwrap();
    let shim_dir = sandbox.shim_dir();
    let stats_file = sandbox.0.join("stats.jsonl");
    let destination = repo.join(".claude").join("worktrees").join("task");

    let output = isolated(&shim_in(&shim_dir), &repo, &with_shim_first(&shim_dir))
        .args(agent_globals())
        .args(["worktree", "add", "--no-track", "-B", "worktree-task"])
        .arg(&destination)
        .arg(format!("{head}^{{commit}}"))
        .env("GIT_DIR", repo.join(".git"))
        .env("GIT_WORK_TREE", &repo)
        .env("GIT_COMMON_DIR", repo.join(".git"))
        .env("SPROUT_STATS", "1")
        .env("SPROUT_STATS_FILE", &stats_file)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));

    assert!(
        fs::read(&index).unwrap() == index_before,
        "the source index was rewritten"
    );
    assert_eq!(
        fs::read_to_string(repo.join("README")).unwrap(),
        "a fixture\nan uncommitted edit\n"
    );
    let status = isolated(Path::new("git"), &repo, &real_path())
        .args(["status", "--porcelain"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&status.stdout), " M README\n");

    assert_eq!(plain_git(&destination, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        plain_git(
            &destination,
            &["status", "--porcelain", "--untracked-files=all"]
        ),
        ""
    );
    assert_eq!(
        fs::read_to_string(destination.join("README")).unwrap(),
        "a fixture\n"
    );
    assert_eq!(
        fs::read_to_string(destination.join("src").join("file3.txt")).unwrap(),
        "contents of file 3\n".repeat(200)
    );

    let record: serde_json::Value =
        serde_json::from_str(fs::read_to_string(&stats_file).unwrap().trim()).unwrap();
    let reason = record["fallback_reason"].as_str().unwrap_or("");
    if !reason.starts_with("cloning a file failed") {
        assert!(record["cloned"].as_u64().unwrap() > 0, "{record}");
    }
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

#[cfg(unix)]
fn executable(path: &Path, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, script).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A wrapper `git` after the shim on PATH that runs `git` again leads back to the shim
/// every time. The shim stops with a message instead of looping forever.
#[cfg(unix)]
#[test]
fn a_wrapper_that_leads_back_to_the_shim_stops() {
    let sandbox = Sandbox::new("wrapper-loop");
    let shim_dir = sandbox.shim_dir();
    let wrappers = sandbox.0.join("wrappers");
    fs::create_dir(&wrappers).unwrap();
    executable(&wrappers.join("git"), "#!/bin/sh\nexec git \"$@\"\n");
    let path = std::env::join_paths(
        [shim_dir.clone(), wrappers.clone()]
            .into_iter()
            .chain(std::env::split_paths(&real_path())),
    )
    .unwrap();

    let output = isolated(&shim_in(&shim_dir), &sandbox.0, &path)
        .arg("version")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(128), "{}", stderr(&output));
    let message = stderr(&output);
    assert!(message.contains("started itself 16 times"), "{message}");
    assert!(
        message.contains(&wrappers.join("git").display().to_string()),
        "{message}"
    );
    assert!(message.contains("SPROUT_REAL_GIT"), "{message}");
}

/// git runs a hook, the hook runs git: each level goes through the shim and works.
#[cfg(unix)]
#[test]
fn a_hook_that_runs_git_works_through_the_shim() {
    let sandbox = Sandbox::new("hook");
    let (repo, _) = repository(&sandbox);
    let shim_dir = sandbox.shim_dir();
    let record = sandbox.0.join("hook-saw");
    executable(
        &repo.join(".git").join("hooks").join("post-commit"),
        &format!("#!/bin/sh\ngit rev-parse HEAD > '{}'\n", record.display()),
    );
    let output = isolated(&shim_in(&shim_dir), &repo, &with_shim_first(&shim_dir))
        .args(["commit", "-q", "--allow-empty", "-m", "hooked"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        fs::read_to_string(&record).unwrap().trim(),
        plain_git(&repo, &["rev-parse", "HEAD"])
    );
}

/// A relative PATH entry is exported as an absolute path, so git started by an alias
/// in another directory still finds it.
#[cfg(unix)]
#[test]
fn a_git_found_through_a_relative_path_entry_works_from_another_directory() {
    let sandbox = Sandbox::new("relative");
    let (repo, _) = repository(&sandbox);
    let shim_dir = sandbox.shim_dir();
    let real = Path::new(&plain_git(&repo, &["--exec-path"])).join("git");
    let relative = repo.join("rel");
    fs::create_dir(&relative).unwrap();
    std::os::unix::fs::symlink(&real, relative.join("git")).unwrap();
    let path = std::env::join_paths(
        [shim_dir.clone(), PathBuf::from("rel")]
            .into_iter()
            .chain(std::env::split_paths(&real_path())),
    )
    .unwrap();
    let output = isolated(&shim_in(&shim_dir), &repo, &path)
        .args([
            "-c",
            "alias.elsewhere=!cd / && printf '%s\\n' \"$SPROUT_REAL_GIT\" && git version",
            "elsewhere",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let named = stdout.lines().next().unwrap();
    let named = Path::new(named);
    assert!(named.is_absolute(), "{}", named.display());
    assert_eq!(named.file_name().unwrap(), "git");
    assert_eq!(
        fs::canonicalize(named.parent().unwrap()).unwrap(),
        fs::canonicalize(&relative).unwrap()
    );
    assert!(stdout.contains("git version"), "{stdout}");
}

/// A SPROUT_REAL_GIT inherited from before an upgrade or an uninstall is ignored.
#[test]
fn a_stale_real_git_is_ignored() {
    let sandbox = Sandbox::new("stale");
    let (repo, head) = repository(&sandbox);
    let shim_dir = sandbox.shim_dir();
    let output = isolated(&shim_in(&shim_dir), &repo, &with_shim_first(&shim_dir))
        .env("SPROUT_REAL_GIT", sandbox.0.join("gone").join("git"))
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), head);
}

/// `git sprout shim <action>` with the given PATH and an empty data directory, so the
/// shim directory git-sprout manages is not one that PATH names.
#[cfg(unix)]
fn shim_command(sandbox: &Sandbox, action: &str, path: &std::ffi::OsStr) -> Output {
    let data = sandbox.0.join("data");
    isolated(
        Path::new(env!("CARGO_BIN_EXE_git-sprout")),
        &sandbox.0,
        path,
    )
    .env("XDG_DATA_HOME", &data)
    .args(["shim", action])
    .output()
    .unwrap()
}

#[cfg(unix)]
#[test]
fn status_accepts_a_link_to_the_binary_outside_its_own_shim_directory() {
    let sandbox = Sandbox::new("status-other-link");
    let link_dir = sandbox.shim_dir();
    let output = shim_command(&sandbox, "status", &with_shim_first(&link_dir));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}{}", stderr(&output));
    assert!(
        stdout.contains(&format!(
            "git runs the shim at {}",
            shim_in(&link_dir).display()
        )),
        "{stdout}"
    );
    assert!(stdout.contains("none in"), "{stdout}");
}

#[cfg(unix)]
#[test]
fn status_fails_when_the_first_git_is_not_git_sprout() {
    let sandbox = Sandbox::new("status-real-git");
    let output = shim_command(&sandbox, "status", &real_path());
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("not the shim"), "{stdout}");
}

#[cfg(unix)]
#[test]
fn install_leaves_a_shim_that_is_already_first_on_path_alone() {
    let sandbox = Sandbox::new("install-other-link");
    let link_dir = sandbox.shim_dir();
    let output = shim_command(&sandbox, "install", &with_shim_first(&link_dir));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}{}", stderr(&output));
    assert!(stdout.contains("already runs git-sprout"), "{stdout}");
    assert!(!sandbox.0.join("data").exists());
}

/// A directory with the shim as `git` and the binary as `git-sprout`, the way a package
/// manager links them, so that `git sprout` finds the subcommand.
#[cfg(unix)]
fn shim_and_subcommand_dir(sandbox: &Sandbox) -> PathBuf {
    let directory = sandbox.shim_dir();
    std::os::unix::fs::symlink(
        env!("CARGO_BIN_EXE_git-sprout"),
        directory.join("git-sprout"),
    )
    .unwrap();
    directory
}

/// `git sprout shim <action>` through the shim and a real git, which puts its own exec
/// path first on the subcommand's PATH.
#[cfg(unix)]
fn shim_command_through_git(sandbox: &Sandbox, action: &str, directory: &Path) -> Output {
    isolated(&shim_in(directory), &sandbox.0, &with_shim_first(directory))
        .env("XDG_DATA_HOME", sandbox.0.join("data"))
        .args(["sprout", "shim", action])
        .output()
        .unwrap()
}

#[cfg(unix)]
#[test]
fn status_through_git_ignores_the_exec_path_git_puts_first_on_path() {
    let sandbox = Sandbox::new("status-via-git");
    let directory = shim_and_subcommand_dir(&sandbox);
    let output = shim_command_through_git(&sandbox, "status", &directory);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}{}", stderr(&output));
    assert!(
        stdout.contains(&format!(
            "git runs the shim at {}",
            shim_in(&directory).display()
        )),
        "{stdout}"
    );
    let exec_path = plain_git(&sandbox.0, &["--exec-path"]);
    assert!(!stdout.contains(&exec_path), "{stdout}");
}

#[cfg(unix)]
#[test]
fn status_run_directly_ignores_the_exec_path_in_git_exec_path() {
    let sandbox = Sandbox::new("status-exec-path");
    let directory = shim_and_subcommand_dir(&sandbox);
    let exec_path = plain_git(&sandbox.0, &["--exec-path"]);
    let path = std::env::join_paths(
        std::iter::once(PathBuf::from(&exec_path))
            .chain(std::env::split_paths(&with_shim_first(&directory))),
    )
    .unwrap();
    let output = isolated(&directory.join("git-sprout"), &sandbox.0, &path)
        .env("GIT_EXEC_PATH", &exec_path)
        .env("XDG_DATA_HOME", sandbox.0.join("data"))
        .args(["shim", "status"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}{}", stderr(&output));
    assert!(stdout.contains("git runs the shim at"), "{stdout}");
}

#[cfg(unix)]
#[test]
fn install_through_git_leaves_a_shim_that_is_first_on_path_alone() {
    let sandbox = Sandbox::new("install-via-git");
    let directory = shim_and_subcommand_dir(&sandbox);
    let output = shim_command_through_git(&sandbox, "install", &directory);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}{}", stderr(&output));
    assert!(stdout.contains("already runs git-sprout"), "{stdout}");
    assert!(!sandbox.0.join("data").exists());
}
