---
title: Compatibility
description: What git-sprout promises to match in git worktree add, how the promise is checked, and the two differences you can see.
sidebar:
  order: 2
---

`git sprout add` is meant to be indistinguishable from `git worktree add`, except for time, disk and the two differences below. Anything else you can tell apart is a bug.

## The contract

- Same flags, same stdout and same exit codes. The stderr is the same too, apart from the progress meter described below.
- Same hooks, in the same order, with the same arguments.
- Same files, same modes and same index, compared byte for byte with `git worktree add`. The comparison covers `eol` conversion, `ident`, custom filters, LFS, submodules, sparse checkout, split index, SHA-256 repositories and case-insensitive filesystems. On a case-insensitive filesystem, the correct result is the set of modified paths git itself leaves behind.
- Untracked and ignored files are not copied, as git does not copy them.
- Your repository's configuration is not modified.
- On a filesystem without block cloning, `git sprout add` runs `git worktree add`.
- A flag or a combination it does not fully understand is not an error. It hands the whole command to git and exits with git's status.

## Two differences

**Modification times.** A cloned file keeps the timestamp it had in the checkout it came from. Git gives every file the time of the checkout. Nothing in git depends on this, but `make` and other tools that read modification times can see it.

**The progress meter.** On a big repository, `git worktree add` prints a progress meter while it writes files. git-sprout leaves few files for git to write, so git never starts the meter. You see less output because less happened.

## How it is checked

The differential suite in [`tests/differential/`](https://github.com/alltuner/git-sprout/tree/main/tests/differential) runs each operation twice, once through real `git worktree add` and once through git-sprout, and compares the results. It has 36 repository fixtures and 41 argument shapes, and it runs on every commit on macOS and Linux (btrfs, XFS and ext4). On Windows (NTFS and ReFS), it runs a core set of 6 argument shapes. Two more runs, on macOS and on Linux, compare the results on a shallow clone of the Linux kernel.

The suite checks itself in two ways. It runs git against git and expects no difference. It also applies 19 deliberate corruptions to a finished worktree and expects it to report each one.

## When it hands the command to git

`git sprout add` runs `git worktree add` in these cases:

- You pass `--no-cow`, `--no-checkout` or `--orphan`.
- The environment has `SPROUT_DISABLE=1`.
- The repository has no commit on `HEAD`.
- It does not recognize an option, or the command has more arguments than `git worktree add` takes.
- No other checkout of the repository is on the same volume.
- The filesystem cannot clone blocks.
- The repository uses a split index, or an index format other than version 2.
- The two worktrees convert files differently (`core.autocrlf`, `core.eol`, `core.symlinks`, `core.ignoreCase`, an attributes file or `attr.tree`).

In the last cases git writes the whole worktree. It also writes any single path that it cannot trust the source for.

Git writes the tracked `.gitattributes` files. When deciding which paths need conversion, git-sprout asks git to read the rules from the target commit. A later edit to the source worktree or its index cannot replace those rules.

`git check-attr` prints `unset` both for `-text` and for the string `text=unset`, and git reads only the first as binary. When a path's `text` or `crlf` reads `unset`, git-sprout asks `git ls-files --format` for git's own reading. That option needs git 2.38 or newer. With an older git, git writes every such path, binary files marked `-text` included.
