// ABOUTME: Runs the tool as `git` itself: `worktree add` goes to git-sprout, every other
// ABOUTME: command goes to the real git found on PATH. Also installs, removes and checks it.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::argv::{self, GitCommand};
use crate::stats::Stats;

/// Holds the real git once the shim has found it, so git-sprout's own git calls and
/// nested shim invocations run it directly instead of searching PATH again.
pub const REAL_GIT_VAR: &str = "SPROUT_REAL_GIT";

/// How many shims started one another to reach this one. Every legitimate nesting
/// (git runs a hook or an alias, which runs git) adds one level; a wrapper `git` on
/// PATH that runs `git` again adds one per turn and never ends.
const DEPTH_VAR: &str = "SPROUT_SHIM_DEPTH";

/// Far more levels than git, a hook and git again ever need.
const MAX_DEPTH: u32 = 16;

/// Marks a shim directory whose `git.exe` copy git-sprout placed there.
#[cfg(not(unix))]
const MARKER_FILE: &str = ".git-sprout-shim";

/// The file name git has on PATH.
#[cfg(windows)]
const GIT_FILE: &str = "git.exe";
#[cfg(not(windows))]
const GIT_FILE: &str = "git";

/// The file name git-sprout has on PATH.
#[cfg(windows)]
const SPROUT_FILE: &str = "git-sprout.exe";
#[cfg(not(windows))]
const SPROUT_FILE: &str = "git-sprout";

/// True when the binary was started under the name `git`.
pub fn invoked_as_git(argv0: &OsStr) -> bool {
    let Some(stem) = Path::new(argv0).file_stem() else {
        return false;
    };
    if cfg!(windows) {
        stem.eq_ignore_ascii_case("git")
    } else {
        stem == OsStr::new("git")
    }
}

/// Runs a `git` command line, given everything after the program name.
pub fn run(args: Vec<OsString>) -> ExitCode {
    let real = match real_git_for_shim() {
        Ok(real) => real,
        Err(message) => {
            eprintln!("git-sprout: {message}");
            return ExitCode::from(128);
        }
    };
    let depth = std::env::var(DEPTH_VAR)
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    if depth >= MAX_DEPTH {
        eprintln!(
            "git-sprout: the git shim has started itself {depth} times; it was about to run \
             {real}, which leads back to the shim. Set {REAL_GIT_VAR} to the real git, or \
             put the shim after {directory} on PATH.",
            real = real.display(),
            directory = real.parent().unwrap_or(&real).display(),
        );
        return ExitCode::from(128);
    }
    std::env::set_var(DEPTH_VAR, (depth + 1).to_string());
    std::env::set_var(REAL_GIT_VAR, &real);

    match argv::parse_git(&args) {
        GitCommand::Other => crate::delegate::exec_git(&args),
        GitCommand::UnparsedAdd(reason) => {
            let mut stats = Stats::default();
            stats.fall_back(reason);
            stats.emit();
            crate::delegate::exec_git(&args)
        }
        GitCommand::Add(add) => crate::accelerate(&add),
    }
}

/// The real git, for the shim. Fails rather than run itself again.
fn real_git_for_shim() -> Result<PathBuf, String> {
    let this = std::env::current_exe()
        .map_err(|error| format!("cannot locate its own executable: {error}"))?;
    choose_real_git(
        std::env::var_os(REAL_GIT_VAR),
        &std::env::var_os("PATH").unwrap_or_default(),
        &this,
        shim_dir().as_deref(),
    )
}

/// The git that [`REAL_GIT_VAR`] names, or else the first one on `path` that is not
/// `this`. A name that leads back to `this` is an error: following it would make the
/// shim start itself forever.
fn choose_real_git(
    named: Option<OsString>,
    path: &OsStr,
    this: &Path,
    shim_dir: Option<&Path>,
) -> Result<PathBuf, String> {
    if let Some(named) = usable(named) {
        if same_file(&named, this) {
            return Err(format!(
                "{REAL_GIT_VAR} names the git shim itself ({}); \
                 it must name the real git",
                named.display()
            ));
        }
        return Ok(named);
    }
    find_real_git(path, this, shim_dir).ok_or_else(|| {
        format!(
            "no git on PATH other than the git shim ({}); \
             install git or put its directory on PATH",
            this.display()
        )
    })
}

/// The git that git-sprout's own git calls run.
///
/// With [`REAL_GIT_VAR`] unset this is the first `git` on PATH that is not this binary
/// or a shim, so that a shim on PATH never receives git-sprout's own calls. When there
/// is none, the plain name is left to the operating system's search.
pub fn real_git_for_tool() -> OsString {
    let found = std::env::current_exe().ok().and_then(|this| {
        if let Some(named) = usable(std::env::var_os(REAL_GIT_VAR)) {
            if !same_file(&named, &this) {
                return Some(named);
            }
        }
        let path = std::env::var_os("PATH").unwrap_or_default();
        find_real_git(&path, &this, shim_dir().as_deref())
    });
    match found {
        Some(path) => path.into_os_string(),
        None => OsString::from("git"),
    }
}

/// The value of [`REAL_GIT_VAR`], if it still names something git-sprout can run from
/// any directory. Every child of git inherits the variable, so it can outlive the git
/// it named (an upgrade, an uninstall); a value that no longer works is ignored and
/// PATH is searched again.
fn usable(named: Option<OsString>) -> Option<PathBuf> {
    let named = PathBuf::from(named?);
    (named.is_absolute() && is_executable(&named)).then_some(named)
}

/// The first executable `git` in `path` that is not `this` and not in `shim_dir`, as
/// an absolute path, so that it still names the same file after a hook or an alias
/// changes directory.
///
/// An empty entry means the current directory to a POSIX shell. It is skipped: running
/// a `git` from whatever directory a command happens to start in is never what the
/// shim should do.
fn find_real_git(path: &OsStr, this: &Path, shim_dir: Option<&Path>) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|directory| !directory.as_os_str().is_empty())
        .filter(|directory| shim_dir.is_none_or(|shim| !same_file(directory, shim)))
        .map(|directory| directory.join(GIT_FILE))
        .find(|candidate| is_executable(candidate) && !same_file(candidate, this))
        .map(|candidate| std::path::absolute(&candidate).unwrap_or(candidate))
}

/// PATH as the user set it. When git runs a subcommand it puts its own exec path first
/// on PATH and exports it as `GIT_EXEC_PATH`. That directory holds a `git` of its own,
/// which says nothing about the `git` the user's shell would run.
fn path_without_exec_path() -> OsString {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let Some(exec_path) = std::env::var_os("GIT_EXEC_PATH").filter(|value| !value.is_empty())
    else {
        return path;
    };
    let mut entries = std::env::split_paths(&path).peekable();
    while entries
        .next_if(|entry| entry.as_os_str() == exec_path)
        .is_some()
    {}
    std::env::join_paths(entries).unwrap_or(path)
}

/// The first executable `git` in `path`, whatever it is.
fn first_git(path: &OsStr) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|directory| !directory.as_os_str().is_empty())
        .map(|directory| directory.join(GIT_FILE))
        .find(|candidate| is_executable(candidate))
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// Whether two paths name the same file once symlinks are followed.
#[cfg(unix)]
fn same_file(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

#[cfg(not(unix))]
fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// The directory the shim is installed in.
#[cfg(windows)]
pub fn shim_dir() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").filter(|value| !value.is_empty())?;
    Some(PathBuf::from(base).join("git-sprout").join("shim"))
}

/// The directory the shim is installed in, under the XDG data directory.
#[cfg(not(windows))]
pub fn shim_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".local").join("share"))
        })?;
    Some(base.join("git-sprout").join("shim"))
}

/// `git sprout shim <install|uninstall|status>`.
pub fn command(args: &[OsString]) -> ExitCode {
    let action = args.first().and_then(|arg| arg.to_str());
    if args.len() != 1 {
        return usage();
    }
    let Some(directory) = shim_dir() else {
        eprintln!("git-sprout: cannot find a home directory to install the shim in");
        return ExitCode::from(1);
    };
    let outcome = match action {
        Some("install") => install(&directory),
        Some("uninstall") => uninstall(&directory),
        Some("status") => return status(&directory),
        _ => return usage(),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("git-sprout: {message}");
            ExitCode::from(1)
        }
    }
}

fn usage() -> ExitCode {
    eprintln!("usage: git sprout shim <install|uninstall|status>");
    ExitCode::from(129)
}

/// The binary the shim should run: this one, under the name it has on PATH when it
/// has one there. A package manager's PATH entry survives an upgrade; the versioned
/// path behind it does not.
fn install_target() -> Result<PathBuf, String> {
    let this = std::env::current_exe()
        .map_err(|error| format!("cannot locate its own executable: {error}"))?;
    let path = std::env::var_os("PATH").unwrap_or_default();
    let on_path = std::env::split_paths(&path)
        .map(|directory| directory.join(SPROUT_FILE))
        .find(|candidate| candidate.is_absolute() && same_file(candidate, &this));
    Ok(on_path.unwrap_or(this))
}

fn install(directory: &Path) -> Result<(), String> {
    if let Some(existing) = shim_on_path_outside(directory) {
        println!(
            "`git` on PATH already runs git-sprout through {}. No shim installed.",
            existing.display()
        );
        return Ok(());
    }
    let target = install_target()?;
    std::fs::create_dir_all(directory)
        .map_err(|error| format!("cannot create {}: {error}", directory.display()))?;
    let shim = directory.join(GIT_FILE);
    if std::fs::symlink_metadata(&shim).is_ok() {
        refuse_unless_ours(&shim)?;
        std::fs::remove_file(&shim).map_err(|error| {
            format!(
                "cannot replace {}: {error}; close every program that runs git, then try again",
                shim.display()
            )
        })?;
    }
    place(&target, &shim).map_err(|error| format!("cannot create {}: {error}", shim.display()))?;

    println!("Installed the git shim at {}.", shim.display());
    println!("Put its directory first on PATH, in your shell's startup file:");
    println!();
    println!("    {}", path_line(directory));
    println!();
    println!("Then open a new shell and run `git sprout shim status`.");
    Ok(())
}

/// The first `git` on PATH when it is this binary under another path than `directory`,
/// such as the link a package manager provides.
fn shim_on_path_outside(directory: &Path) -> Option<PathBuf> {
    let this = std::env::current_exe().ok()?;
    let first = first_git(&path_without_exec_path())?;
    let inside = first
        .parent()
        .is_some_and(|parent| same_file(parent, directory));
    (same_file(&first, &this) && !inside).then_some(first)
}

/// A symlink, so the shim always runs the installed binary.
#[cfg(unix)]
fn place(target: &Path, shim: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, shim)
}

/// A copy: a symlink needs administrator rights or developer mode on Windows. The
/// marker beside it lets a later install or uninstall tell it from a file git-sprout
/// did not place.
#[cfg(not(unix))]
fn place(target: &Path, shim: &Path) -> std::io::Result<()> {
    std::fs::copy(target, shim)?;
    std::fs::write(shim.with_file_name(MARKER_FILE), b"")
}

/// Fails unless the `git` in the shim directory is one git-sprout placed. A file of
/// someone else's is never replaced or removed.
fn refuse_unless_ours(shim: &Path) -> Result<(), String> {
    if is_ours(shim) {
        return Ok(());
    }
    Err(format!(
        "{} exists and git-sprout did not place it there; remove it yourself if you \
         no longer need it",
        shim.display()
    ))
}

/// A symlink to this binary, or to any binary named like git-sprout (an older or
/// removed install).
#[cfg(unix)]
fn is_ours(shim: &Path) -> bool {
    let Ok(target) = std::fs::read_link(shim) else {
        return false;
    };
    let named_like_sprout = target
        .file_name()
        .is_some_and(|name| name == "git-sprout" || name == "git-worktree-fast");
    named_like_sprout || std::env::current_exe().is_ok_and(|this| same_file(shim, &this))
}

#[cfg(not(unix))]
fn is_ours(shim: &Path) -> bool {
    shim.with_file_name(MARKER_FILE).is_file()
}

#[cfg(windows)]
fn path_line(directory: &Path) -> String {
    format!("$env:Path = \"{};$env:Path\"", directory.display())
}

#[cfg(not(windows))]
fn path_line(directory: &Path) -> String {
    format!("export PATH=\"{}:$PATH\"", directory.display())
}

fn uninstall(directory: &Path) -> Result<(), String> {
    let shim = directory.join(GIT_FILE);
    if std::fs::symlink_metadata(&shim).is_err() {
        println!("No git shim is installed at {}.", shim.display());
        return Ok(());
    }
    refuse_unless_ours(&shim)?;
    std::fs::remove_file(&shim)
        .map_err(|error| format!("cannot remove {}: {error}", shim.display()))?;
    #[cfg(not(unix))]
    let _ = std::fs::remove_file(directory.join(MARKER_FILE));
    let _ = std::fs::remove_dir(directory);
    println!("Removed the git shim from {}.", shim.display());
    println!(
        "Remove {} from PATH in your shell's startup file.",
        directory.display()
    );
    Ok(())
}

/// Reports whether `git` on PATH reaches this git-sprout, and which real git it runs.
/// The shim can be the one in `directory` or any other link to this binary, such as
/// the one a package manager provides. Exits 0 only when `git` on PATH reaches it.
fn status(directory: &Path) -> ExitCode {
    let shim = directory.join(GIT_FILE);
    let path = path_without_exec_path();
    let this = std::env::current_exe().ok();
    let state = shim_state(&shim);
    let first = first_git(&path);

    let own_first = first.as_ref().is_some_and(|first| same_file(first, &shim));
    let reached = match (&first, &this) {
        (Some(first), Some(this)) => {
            same_file(first, this) || (own_first && matches!(state, ShimState::Current))
        }
        _ => false,
    };

    match &state {
        ShimState::Missing if reached => println!("shim:     none in {}", directory.display()),
        ShimState::Missing => println!("shim:     not installed (run `git sprout shim install`)"),
        ShimState::Current => println!("shim:     {}", shim.display()),
        ShimState::Other(detail) => println!(
            "shim:     {} runs {detail}, not this git-sprout \
             (run `git sprout shim install` again)",
            shim.display()
        ),
    }

    match &first {
        Some(_) if reached && own_first => println!("PATH:     git runs the shim"),
        Some(first) if reached => {
            println!("PATH:     git runs the shim at {}", first.display())
        }
        Some(first) => println!(
            "PATH:     git runs {}, not the shim; put {} first on PATH",
            first.display(),
            directory.display()
        ),
        None => println!(
            "PATH:     no git on PATH; put {} first on PATH",
            directory.display()
        ),
    }

    let mut active = reached;
    match this {
        Some(this) => match find_real_git(&path, &this, Some(directory)) {
            Some(real) => println!("real git: {}", real.display()),
            None => {
                println!("real git: none found on PATH");
                active = false;
            }
        },
        None => active = false,
    }

    if active {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

enum ShimState {
    Missing,
    Current,
    /// Installed, but it runs something other than this binary.
    Other(String),
}

#[cfg(unix)]
fn shim_state(shim: &Path) -> ShimState {
    if std::fs::symlink_metadata(shim).is_err() {
        return ShimState::Missing;
    }
    let runs = std::fs::read_link(shim)
        .map(|target| target.display().to_string())
        .unwrap_or_else(|_| "a file that is not a link".to_string());
    match std::env::current_exe() {
        Ok(this) if same_file(shim, &this) => ShimState::Current,
        _ => ShimState::Other(runs),
    }
}

/// A copy is current when its bytes are this binary's; an upgrade leaves it behind.
#[cfg(not(unix))]
fn shim_state(shim: &Path) -> ShimState {
    let Ok(installed) = std::fs::read(shim) else {
        return ShimState::Missing;
    };
    let current = std::env::current_exe().and_then(std::fs::read);
    match current {
        Ok(current) if current == installed => ShimState::Current,
        _ if is_ours(shim) => ShimState::Other("an older copy of git-sprout".to_string()),
        _ => ShimState::Other("a file git-sprout did not place".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let root =
                std::env::temp_dir().join(format!("git-sprout-shim-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).expect("mkdir");
            Scratch(root)
        }

        /// A directory holding an executable `git` file with the given contents.
        fn git_in(&self, name: &str, contents: &[u8]) -> PathBuf {
            let directory = self.0.join(name);
            std::fs::create_dir_all(&directory).expect("mkdir");
            let git = directory.join(GIT_FILE);
            std::fs::write(&git, contents).expect("write");
            make_executable(&git);
            git
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(unix)]
    fn make_executable(path: &Path) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }

    #[cfg(not(unix))]
    fn make_executable(_path: &Path) {}

    fn path_of(directories: &[&Path]) -> OsString {
        std::env::join_paths(directories).expect("join")
    }

    #[test]
    fn recognises_the_git_name() {
        assert!(invoked_as_git(OsStr::new("git")));
        assert!(invoked_as_git(OsStr::new("/usr/local/shim/git")));
        assert!(!invoked_as_git(OsStr::new("git-sprout")));
        assert!(!invoked_as_git(OsStr::new("/usr/bin/git-worktree-fast")));
        assert!(!invoked_as_git(OsStr::new("")));
        if cfg!(windows) {
            assert!(invoked_as_git(OsStr::new(r"C:\shim\GIT.EXE")));
        }
    }

    #[test]
    fn skips_itself_on_path() {
        let scratch = Scratch::new("skip-self");
        let this = scratch.git_in("shim", b"this binary");
        let real = scratch.git_in("real", b"real git");
        let path = path_of(&[this.parent().unwrap(), real.parent().unwrap()]);
        assert_eq!(find_real_git(&path, &this, None), Some(real));
    }

    #[cfg(unix)]
    #[test]
    fn skips_a_link_to_itself() {
        let scratch = Scratch::new("skip-link");
        let this = scratch.git_in("install", b"this binary");
        let links = scratch.0.join("links");
        std::fs::create_dir_all(&links).unwrap();
        std::os::unix::fs::symlink(&this, links.join("git")).unwrap();
        let real = scratch.git_in("real", b"real git");
        let path = path_of(&[&links, real.parent().unwrap()]);
        assert_eq!(find_real_git(&path, &this, None), Some(real));
    }

    #[test]
    fn skips_the_shim_directory() {
        let scratch = Scratch::new("skip-dir");
        let this = scratch.0.join("git-sprout-binary");
        std::fs::write(&this, b"this binary").unwrap();
        let copy = scratch.git_in("shim", b"an older copy");
        let real = scratch.git_in("real", b"real git");
        let path = path_of(&[copy.parent().unwrap(), real.parent().unwrap()]);
        assert_eq!(
            find_real_git(&path, &this, copy.parent()),
            Some(real.clone())
        );
        assert_eq!(find_real_git(&path, &this, None), Some(copy));
    }

    #[test]
    fn finds_nothing_when_only_itself_is_on_path() {
        let scratch = Scratch::new("only-self");
        let this = scratch.git_in("shim", b"this binary");
        let empty = scratch.0.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let path = path_of(&[this.parent().unwrap(), &empty]);
        assert_eq!(find_real_git(&path, &this, None), None);
    }

    #[test]
    fn uses_the_named_git_without_searching() {
        let scratch = Scratch::new("named");
        let this = scratch.git_in("shim", b"this binary");
        let real = scratch.git_in("real", b"real git");
        let path = path_of(&[this.parent().unwrap()]);
        assert_eq!(
            choose_real_git(Some(real.clone().into_os_string()), &path, &this, None),
            Ok(real)
        );
    }

    #[test]
    fn refuses_a_named_git_that_is_itself() {
        let scratch = Scratch::new("named-self");
        let this = scratch.git_in("shim", b"this binary");
        let real = scratch.git_in("real", b"real git");
        let path = path_of(&[real.parent().unwrap()]);
        let error = choose_real_git(Some(this.clone().into_os_string()), &path, &this, None)
            .expect_err("a shim that names itself must not run itself");
        assert!(error.contains(REAL_GIT_VAR), "{error}");
    }

    #[test]
    fn refuses_to_run_when_only_itself_is_on_path() {
        let scratch = Scratch::new("refuse-only-self");
        let this = scratch.git_in("shim", b"this binary");
        let path = path_of(&[this.parent().unwrap()]);
        let error = choose_real_git(None, &path, &this, None)
            .expect_err("a shim alone on PATH must not run itself");
        assert!(error.contains("no git on PATH"), "{error}");
        assert!(choose_real_git(Some(OsString::new()), &path, &this, None).is_err());
    }

    #[test]
    fn ignores_a_named_git_that_no_longer_works() {
        let scratch = Scratch::new("named-stale");
        let this = scratch.git_in("shim", b"this binary");
        let real = scratch.git_in("real", b"real git");
        let path = path_of(&[this.parent().unwrap(), real.parent().unwrap()]);
        for named in [
            scratch
                .0
                .join("uninstalled")
                .join(GIT_FILE)
                .into_os_string(),
            OsString::from("relative/git"),
            scratch.0.clone().into_os_string(),
        ] {
            assert_eq!(
                choose_real_git(Some(named.clone()), &path, &this, None),
                Ok(real.clone()),
                "{named:?}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn finds_a_git_in_a_relative_directory_as_an_absolute_path() {
        let scratch = Scratch::new("relative");
        let this = scratch.git_in("shim", b"this binary");
        let real = scratch.git_in("real", b"real git");
        // A relative PATH entry, spelled relative to the test's working directory.
        let cwd = std::env::current_dir().unwrap();
        let relative = pathdiff(real.parent().unwrap(), &cwd);
        assert!(relative.is_relative());
        let path = path_of(&[this.parent().unwrap(), &relative]);
        let found = find_real_git(&path, &this, None).expect("a git");
        assert!(found.is_absolute(), "{}", found.display());
        assert!(same_file(&found, &real));
    }

    /// `target` spelled relative to `base`, by climbing to the filesystem root.
    #[cfg(unix)]
    fn pathdiff(target: &Path, base: &Path) -> PathBuf {
        let mut relative = PathBuf::new();
        for _ in base.components().skip(1) {
            relative.push("..");
        }
        relative.join(
            target
                .strip_prefix(target.ancestors().last().unwrap())
                .unwrap(),
        )
    }

    #[cfg(unix)]
    #[test]
    fn install_and_uninstall_leave_a_foreign_git_alone() {
        let scratch = Scratch::new("foreign");
        let directory = scratch.0.join("shim");
        std::fs::create_dir_all(&directory).unwrap();
        let foreign = directory.join(GIT_FILE);
        std::fs::write(&foreign, b"someone else's git").unwrap();
        assert!(install(&directory).is_err());
        assert!(uninstall(&directory).is_err());
        assert_eq!(std::fs::read(&foreign).unwrap(), b"someone else's git");

        std::fs::remove_file(&foreign).unwrap();
        std::os::unix::fs::symlink("/usr/bin/true", &foreign).unwrap();
        assert!(install(&directory).is_err());
        assert!(uninstall(&directory).is_err());
        assert_eq!(
            std::fs::read_link(&foreign).unwrap(),
            Path::new("/usr/bin/true")
        );
    }

    #[test]
    fn install_replaces_and_uninstall_removes_its_own_shim() {
        let scratch = Scratch::new("own");
        let directory = scratch.0.join("shim");
        install(&directory).expect("install");
        install(&directory).expect("install over its own shim");
        assert!(matches!(
            shim_state(&directory.join(GIT_FILE)),
            ShimState::Current
        ));
        uninstall(&directory).expect("uninstall");
        assert!(std::fs::symlink_metadata(directory.join(GIT_FILE)).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn skips_a_git_that_is_not_executable() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = Scratch::new("not-executable");
        let this = scratch.git_in("shim", b"this binary");
        let plain = scratch.git_in("plain", b"not runnable");
        std::fs::set_permissions(&plain, std::fs::Permissions::from_mode(0o644)).unwrap();
        let real = scratch.git_in("real", b"real git");
        let path = path_of(&[plain.parent().unwrap(), real.parent().unwrap()]);
        assert_eq!(find_real_git(&path, &this, None), Some(real));
    }
}
