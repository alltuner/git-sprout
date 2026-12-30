// ABOUTME: Runs the real git and passes its exit status through unchanged.
// ABOUTME: Every path the tool declines to accelerate ends here.

use std::ffi::OsString;
use std::process::{Command, ExitCode};

/// Replaces this process with `git <args>` where the platform allows it, so stdout,
/// stderr, the exit code and signal disposition are git's own.
pub fn exec_git(args: &[OsString]) -> ExitCode {
    let mut command = Command::new(crate::git::program());
    command.args(args);

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let error = command.exec();
        eprintln!("git-sprout: could not run git: {error}");
        ExitCode::from(1)
    }

    #[cfg(not(unix))]
    wait_for(&mut command)
}

/// Runs git as a child and exits with its full exit code, which on Windows can be
/// larger than the byte [`ExitCode`] holds.
///
/// Ctrl-C reaches every process attached to the console, git included. This process
/// ignores it while it waits, so git decides how to stop and its exit code is the one
/// the caller sees.
#[cfg(not(unix))]
fn wait_for(command: &mut Command) -> ExitCode {
    console::ignore_interrupts();
    match command.status() {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("git-sprout: could not run git: {error}");
            ExitCode::from(1)
        }
    }
}

#[cfg(windows)]
mod console {
    type Handler = unsafe extern "system" fn(u32) -> i32;

    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<Handler>, add: i32) -> i32;
    }

    /// Reports every console event as handled, so it does not end this process.
    unsafe extern "system" fn handled(_event: u32) -> i32 {
        1
    }

    /// A handler routine, unlike `SetConsoleCtrlHandler(NULL, TRUE)`, is not inherited:
    /// git still receives Ctrl-C.
    pub fn ignore_interrupts() {
        // SAFETY: `handled` matches the HandlerRoutine signature and touches no state.
        unsafe {
            SetConsoleCtrlHandler(Some(handled), 1);
        }
    }
}

#[cfg(all(not(unix), not(windows)))]
mod console {
    pub fn ignore_interrupts() {}
}
