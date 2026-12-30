// ABOUTME: Runs one worktree-add on one side of a comparison and captures every
// ABOUTME: observable it produces: streams, exit status, hooks fired and statistics.

use crate::env::Workspace;
use crate::stats::Stats;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Hooks git fires during a worktree add, per the semantics probe against git 2.55.0.
const LOGGED_HOOKS: &[&str] = &[
    "reference-transaction",
    "post-index-change",
    "post-checkout",
];

/// Which implementation materialises the worktree on a given side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tool {
    /// Real `git worktree add`.
    Git,
    /// `git-sprout add`, from the binary at this path.
    Sprout(PathBuf),
    /// `git worktree add` through the git shim: a `git` that is the binary at this
    /// path, first on PATH.
    Shim(PathBuf),
}

impl Tool {
    /// The candidate side. With `SPROUT_BIN` unset the harness compares real git
    /// against real git, which is how it stays exercisable and honest with no tool
    /// present. `SPROUT_VIA_SHIM=1` runs the binary as the git shim instead.
    pub fn candidate() -> Tool {
        match std::env::var_os("SPROUT_BIN") {
            Some(path) if via_shim() => Tool::Shim(PathBuf::from(path)),
            Some(path) => Tool::Sprout(PathBuf::from(path)),
            None => Tool::Git,
        }
    }

    pub fn is_self_test(&self) -> bool {
        matches!(self, Tool::Git)
    }

    /// The binary under test, when there is one.
    pub fn binary(&self) -> Option<&Path> {
        match self {
            Tool::Git => None,
            Tool::Sprout(bin) | Tool::Shim(bin) => Some(bin),
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Tool::Git => "git worktree add (self-test)".to_string(),
            Tool::Sprout(p) => format!("{} add", p.display()),
            Tool::Shim(p) => format!("git worktree add through a shim of {}", p.display()),
        }
    }
}

fn via_shim() -> bool {
    std::env::var_os("SPROUT_VIA_SHIM").is_some_and(|value| value == "1")
}

/// Global options in the shape a coding agent puts before its `worktree add`: about
/// 45 `-c` pairs, one of them a value with spaces, semicolons and `$1`. Claude Code
/// sends one like it. Both sides get them when the candidate runs through the shim,
/// so the comparison stays like for like.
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

fn agent_globals() -> Vec<&'static str> {
    if !via_shim() {
        return Vec::new();
    }
    AGENT_CONFIG.iter().flat_map(|pair| ["-c", pair]).collect()
}

/// The directory holding the shim, created once per workspace: a symlink named `git`
/// to the binary, or a copy on Windows, where a symlink needs privileges.
fn shim_dir(workspace: &Workspace, bin: &Path) -> std::io::Result<PathBuf> {
    let directory = workspace.root().join("shim");
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    let shim = directory.join(name);
    if shim.exists() {
        return Ok(directory);
    }
    std::fs::create_dir_all(&directory)?;
    // Several cases can race to create it; the loser finds it in place.
    let placed = {
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(bin, &shim)
        }
        #[cfg(not(unix))]
        {
            // Unique per thread: cases run in parallel threads of one process.
            let staging = directory.join(format!(
                "{name}.{}.{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            std::fs::copy(bin, &staging).and_then(|_| std::fs::rename(&staging, &shim))
        }
    };
    match placed {
        Err(error) if !shim.exists() => Err(error),
        _ => Ok(directory),
    }
}

/// One side of a comparison: an independent copy of the fixture repository, the
/// destination the worktree is created at, and the logs the run writes.
pub struct Side {
    pub label: &'static str,
    pub root: PathBuf,
    pub repo: PathBuf,
    pub worktree: PathBuf,
    pub hook_log: PathBuf,
    pub stats_file: PathBuf,
}

impl Side {
    pub fn new(case_dir: &Path, label: &'static str, slot: &str) -> Side {
        let root = case_dir.join(slot);
        Side {
            label,
            repo: root.join("repo"),
            worktree: root.join("wt"),
            hook_log: root.join("hooks.log"),
            stats_file: root.join("stats.json"),
            root,
        }
    }
}

/// Everything one add produced.
#[derive(Debug, Clone, Default)]
pub struct RunOutput {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub status: i32,
    pub hooks: Vec<String>,
    pub stats: Option<Stats>,
    /// The run had to be killed. A worktree add that never returns is a failure
    /// with a name, not a suite that sits there until CI gives up on it.
    pub timed_out: bool,
}

/// How long one add may take before the harness kills it and calls it a hang.
/// Generous enough for a 95 000-file checkout on a loaded machine.
fn add_timeout() -> Duration {
    let seconds = std::env::var("SPROUT_ADD_TIMEOUT_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(300);
    Duration::from_secs(seconds)
}

/// Installs the logging hooks in a repository. The log path is absolute because the
/// hooks run with the repository as their working directory, and a relative path
/// makes the reference-transaction hook fail, which aborts the whole add.
pub fn install_hooks(repo: &Path, log: &Path) -> std::io::Result<()> {
    let hooks_dir = repo.join(".git").join("hooks");
    std::fs::create_dir_all(&hooks_dir)?;
    let log = log.to_string_lossy().replace('\\', "/");
    for hook in LOGGED_HOOKS {
        let script = format!(
            "#!/bin/sh\n\
             log='{log}'\n\
             printf '%s' '{hook}' >> \"$log\"\n\
             for a in \"$@\"; do printf ' %s' \"$a\" >> \"$log\"; done\n\
             printf '\\n' >> \"$log\"\n\
             while IFS= read -r line; do printf '%s stdin %s\\n' '{hook}' \"$line\" >> \"$log\"; done\n\
             exit 0\n"
        );
        let path = hooks_dir.join(hook);
        std::fs::write(&path, script)?;
        set_executable(&path)?;
    }
    Ok(())
}

fn set_executable(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Runs the add on one side. `args` is the argv after `add`, identical on both
/// sides, with the destination expressed relative to the repository so that not
/// even the argument bytes differ.
pub fn worktree_add(
    workspace: &Workspace,
    side: &Side,
    tool: &Tool,
    args: &[String],
) -> std::io::Result<RunOutput> {
    let _ = std::fs::remove_file(&side.hook_log);
    let _ = std::fs::remove_file(&side.stats_file);

    let mut path_prefix = None;
    let mut cmd = match tool {
        Tool::Git => {
            let mut c = Command::new("git");
            c.args(agent_globals()).arg("worktree").arg("add");
            c
        }
        Tool::Sprout(bin) => {
            let mut c = Command::new(bin);
            c.arg("add");
            c
        }
        Tool::Shim(bin) => {
            let directory = shim_dir(workspace, bin)?;
            let mut c = Command::new(directory.join(if cfg!(windows) { "git.exe" } else { "git" }));
            c.args(agent_globals()).arg("worktree").arg("add");
            path_prefix = Some(directory);
            c
        }
    };
    cmd.args(args);
    cmd.current_dir(&side.repo);
    workspace.apply(&mut cmd);
    if let Some(directory) = path_prefix {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let joined =
            std::env::join_paths(std::iter::once(directory).chain(std::env::split_paths(&path)))
                .map_err(std::io::Error::other)?;
        cmd.env("PATH", joined);
    }
    cmd.env("SPROUT_STATS", "1");
    cmd.env("SPROUT_STATS_FILE", &side.stats_file);
    cmd.stdin(Stdio::null());

    let out = run_with_timeout(cmd, add_timeout())?;
    let hooks = read_hook_log(&side.hook_log);
    let stats = Stats::collect(&side.stats_file, &out.stderr);
    Ok(RunOutput {
        stdout: out.stdout,
        stderr: out.stderr,
        status: out.status,
        hooks,
        stats,
        timed_out: out.timed_out,
    })
}

struct Captured {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    status: i32,
    timed_out: bool,
}

/// Runs a command, draining both pipes on their own threads so a chatty child
/// cannot fill a pipe buffer and deadlock, and killing it if it outlives the
/// deadline. Whatever it wrote before being killed is still returned.
fn run_with_timeout(mut cmd: Command, timeout: Duration) -> std::io::Result<Captured> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn()?;
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let mut stderr = child.stderr.take().expect("stderr is piped");

    let readers = std::thread::scope(|scope| {
        let out = scope.spawn(move || {
            let mut buffer = Vec::new();
            let _ = stdout.read_to_end(&mut buffer);
            buffer
        });
        let err = scope.spawn(move || {
            let mut buffer = Vec::new();
            let _ = stderr.read_to_end(&mut buffer);
            buffer
        });
        let (status, timed_out) = wait_or_kill(&mut child, timeout);
        let stdout = out.join().unwrap_or_default();
        let stderr = err.join().unwrap_or_default();
        Captured {
            stdout,
            stderr,
            status,
            timed_out,
        }
    });
    Ok(readers)
}

fn wait_or_kill(child: &mut Child, timeout: Duration) -> (i32, bool) {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return (exit_code(&status), false),
            Ok(None) => {}
            Err(_) => return (-1, false),
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let status = child.wait().ok().map(|s| exit_code(&s)).unwrap_or(-1);
            return (status, true);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn read_hook_log(path: &Path) -> Vec<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => text.lines().map(str::to_string).collect(),
        Err(_) => Vec::new(),
    }
}

pub fn exit_code(status: &std::process::ExitStatus) -> i32 {
    status.code().unwrap_or_else(|| {
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            status.signal().map(|s| 128 + s).unwrap_or(-1)
        }
        #[cfg(not(unix))]
        -1
    })
}

/// Runs a git command inside a repository under the harness environment and
/// returns its stdout. Used for the read-only observations a snapshot makes.
pub fn git(workspace: &Workspace, cwd: &Path, args: &[&str]) -> std::io::Result<Vec<u8>> {
    let out = git_full(workspace, cwd, args)?;
    Ok(out.stdout)
}

pub fn git_full(
    workspace: &Workspace,
    cwd: &Path,
    args: &[&str],
) -> std::io::Result<std::process::Output> {
    let mut cmd = Command::new("git");
    cmd.args(args).current_dir(cwd).stdin(Stdio::null());
    workspace.apply(&mut cmd);
    cmd.output()
}

/// git stdout as a trimmed string, for single-value queries.
pub fn git_line(workspace: &Workspace, cwd: &Path, args: &[&str]) -> String {
    match git(workspace, cwd, args) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).trim().to_string(),
        Err(e) => format!("<error: {e}>"),
    }
}
