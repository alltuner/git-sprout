// ABOUTME: Entry point shared by the git-sprout and git-worktree-fast binaries, and the
// ABOUTME: git shim. Decides whether a `worktree add` can be accelerated and runs it either way.

use std::ffi::OsString;
use std::process::ExitCode;

pub mod argv;
pub mod attributes;
pub mod clone;
pub mod delegate;
pub mod git;
pub mod interrupt;
pub mod plan;
pub mod scratch_index;
pub mod shim;
pub mod source;
pub mod sprout;
pub mod stats;
pub mod tree;
pub mod verify;

use argv::{AddCommand, Invocation};
use stats::Stats;

/// Runs the tool with its full argv. Under the name `git` it is the git shim.
pub fn main(argv: Vec<OsString>) -> ExitCode {
    let mut argv = argv.into_iter();
    let program = argv.next().unwrap_or_default();
    let args = argv.collect();
    if shim::invoked_as_git(&program) {
        shim::run(args)
    } else {
        run(args)
    }
}

/// Runs the tool with the given argv tail (everything after the program name).
pub fn run(args: Vec<OsString>) -> ExitCode {
    if args.first().is_some_and(|arg| arg == "shim") {
        return shim::command(&args[1..]);
    }

    let (git_args, reason) = match argv::parse(&args) {
        Invocation::Version => {
            println!("git-sprout {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Invocation::Delegate { git_args, reason } => (git_args, reason.to_string()),
        Invocation::Add(add) => return accelerate(&add),
    };

    let mut stats = Stats::default();
    stats.fall_back(reason);
    stats.emit();
    delegate::exec_git(&git_args)
}

/// Creates the worktree with cloned files, or hands the request to git when it cannot.
fn accelerate(add: &AddCommand) -> ExitCode {
    let mut stats = Stats::default();
    match decline(add) {
        Some(reason) => {
            stats.fall_back(reason);
            stats.emit();
            delegate::exec_git(&add.git_args())
        }
        None => sprout::add(add, &mut stats),
    }
}

/// Why this request cannot be accelerated, if it cannot be.
fn decline(add: &AddCommand) -> Option<String> {
    if add.no_cow {
        return Some("--no-cow".to_string());
    }
    if std::env::var_os("SPROUT_DISABLE").is_some_and(|value| value == "1") {
        return Some("SPROUT_DISABLE=1".to_string());
    }
    if !add.checkout {
        return Some("--no-checkout".to_string());
    }
    if add.orphan {
        return Some("--orphan".to_string());
    }
    if head_is_unborn(add) {
        return Some("no commits yet".to_string());
    }
    None
}

/// True when the repository has no commit for HEAD to name.
///
/// Git infers `--orphan` for itself in that situation, without the flag ever
/// appearing in argv, and then refuses to combine its own inference with the
/// `--no-checkout` this tool relies on. Declining here keeps the request on
/// git's own path, where it succeeds.
fn head_is_unborn(add: &AddCommand) -> bool {
    add.commit_ish.is_none()
        && git::Git::new(add.globals.clone())
            .capture(None, ["rev-parse", "--verify", "--quiet", "HEAD"])
            .is_ok_and(|output| output.is_empty())
}
