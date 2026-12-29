// ABOUTME: Exercises concurrent worktree registrations and source edits during an add.
// ABOUTME: A git wrapper selects the interleaving without relying on timing.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

struct Sandbox(PathBuf);

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git(cwd: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(cwd)
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
        .env("GIT_COMMITTER_NAME", "Fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn another_registration_cannot_steal_the_requested_destination() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let sandbox = Sandbox(std::env::temp_dir().join(format!(
        "sprout-destination-{}-{unique}",
        std::process::id()
    )));
    fs::create_dir_all(&sandbox.0).unwrap();
    let source = sandbox.0.join("source");
    fs::create_dir(&source).unwrap();
    git(&source, &["init", "-q"]);
    fs::write(source.join("marker"), "requested contents\n").unwrap();
    git(&source, &["add", "marker"]);
    git(
        &source,
        &["-c", "commit.gpgsign=false", "commit", "-qm", "requested"],
    );
    let requested = git(&source, &["rev-parse", "HEAD"]);
    fs::write(source.join("marker"), "companion contents\n").unwrap();
    git(&source, &["add", "marker"]);
    git(
        &source,
        &["-c", "commit.gpgsign=false", "commit", "-qm", "companion"],
    );
    let companion_commit = git(&source, &["rev-parse", "HEAD"]);
    git(&source, &["reset", "--hard", &requested]);

    let real_git = PathBuf::from(git(&source, &["--exec-path"])).join("git");
    assert!(real_git.is_file());
    let wrappers = sandbox.0.join("wrappers");
    fs::create_dir(&wrappers).unwrap();
    let wrapper = wrappers.join("git");
    fs::write(&wrapper, r#"#!/bin/sh
if [ "$1" = worktree ] && [ "$2" = add ]; then
  "$SPROUT_TEST_REAL_GIT" "$@" || exit $?
  "$SPROUT_TEST_REAL_GIT" -C "$SPROUT_TEST_SOURCE" worktree add --detach "$SPROUT_TEST_COMPANION" "$SPROUT_TEST_OTHER_COMMIT" >/dev/null 2>&1
  exit $?
fi
exec "$SPROUT_TEST_REAL_GIT" "$@"
"#).unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();
    let target = sandbox.0.join("z-requested");
    let companion = sandbox.0.join("a-companion");
    let path = std::env::join_paths(
        std::iter::once(wrappers).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    // Register the companion after Git adds our target but before Sprout locates it.
    // This forces the concurrent interleaving without scheduler-dependent timing.
    let output = Command::new(env!("CARGO_BIN_EXE_git-sprout"))
        .current_dir(&source)
        .args(["add", "--detach"])
        .arg(&target)
        .arg(&requested)
        .env("PATH", path)
        .env_remove("SPROUT_DISABLE")
        .env_remove("SPROUT_STATS_FILE")
        .env("SPROUT_STATS", "0")
        .env("SPROUT_TEST_REAL_GIT", real_git)
        .env("SPROUT_TEST_SOURCE", &source)
        .env("SPROUT_TEST_COMPANION", &companion)
        .env("SPROUT_TEST_OTHER_COMMIT", &companion_commit)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(target.join("marker")).unwrap(),
        "requested contents\n"
    );
    assert_eq!(
        fs::read_to_string(companion.join("marker")).unwrap(),
        "companion contents\n"
    );
}

/// Change both paths after the stat checks, keeping their lengths. The source
/// stays edited, but the new worktree must hold the commit even when git status
/// would trust the clone's stat data and skip reading either path.
#[test]
#[allow(deprecated)] // The standard library equivalents need newer Rust than our MSRV.
fn a_late_source_edit_is_not_copied_to_the_new_worktree() {
    for format in ["sha1", "sha256"] {
        let sandbox = Sandbox(
            std::env::temp_dir().join(format!("sprout-late-edit-{}-{format}", std::process::id())),
        );
        let source = sandbox.0.join("source");
        fs::create_dir_all(source.join("sub")).unwrap();
        git(
            &source,
            &["init", "-q", &format!("--object-format={format}")],
        );
        let file = source.join("sub/file");
        let link = source.join("link");
        fs::write(&file, "original").unwrap();
        std::os::unix::fs::symlink("original", &link).unwrap();
        // Exercise both the small plan and a plan large enough for parallel
        // verification. Identical blobs must still be checked at every path.
        let siblings = if format == "sha256" { 128 } else { 1 };
        for i in 0..siblings {
            fs::write(source.join(format!("sub/unchanged-{i}")), "original").unwrap();
        }
        let old = filetime::FileTime::from_system_time(
            SystemTime::now() - std::time::Duration::from_secs(10),
        );
        filetime::set_file_mtime(&file, old).unwrap();
        filetime::set_symlink_file_times(&link, old, old).unwrap();
        git(&source, &["add", "."]);
        git(
            &source,
            &["-c", "commit.gpgsign=false", "commit", "-qm", "base"],
        );

        let real_git = PathBuf::from(git(&source, &["--exec-path"])).join("git");
        let wrapper = sandbox.0.join("git");
        fs::write(
            &wrapper,
            r#"#!/bin/sh
set -e
if [ "$1" = -C ] && [ "$3" = cat-file ]; then
  printf modified > sub/file
  rm link
  ln -s modified link
fi
exec "$SPROUT_TEST_REAL_GIT" "$@"
"#,
        )
        .unwrap();
        fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();
        let path = std::env::join_paths(
            std::iter::once(sandbox.0.clone())
                .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
        )
        .unwrap();
        let target = sandbox.0.join("target");
        let stats = sandbox.0.join("stats");
        let output = Command::new(env!("CARGO_BIN_EXE_git-sprout"))
            .current_dir(&source)
            .args(["add", "--detach"])
            .arg(&target)
            .arg("HEAD")
            .env_clear()
            .env("HOME", &sandbox.0)
            .env("PATH", path)
            .env("SPROUT_TEST_REAL_GIT", real_git)
            .env("SPROUT_STATS", "1")
            .env("SPROUT_STATS_FILE", &stats)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(fs::read(&file).unwrap(), b"modified");
        assert_eq!(fs::read_link(&link).unwrap(), Path::new("modified"));
        assert_eq!(fs::read(target.join("sub/file")).unwrap(), b"original");
        assert_eq!(
            fs::read_link(target.join("link")).unwrap(),
            Path::new("original")
        );
        assert_eq!(git(&target, &["status", "--short"]), "");

        if git_sprout::clone::for_this_platform()
            .clone_file(&file, &sandbox.0.join("probe"))
            .is_ok()
        {
            let report: serde_json::Value =
                serde_json::from_slice(&fs::read(stats).unwrap()).unwrap();
            assert_eq!(report["cloned"], siblings, "{report}");
            assert_eq!(report["cloned_directories"], 0);
        }
    }
}
