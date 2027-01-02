---
title: Command line
description: Every command, flag and environment variable of git-sprout.
sidebar:
  order: 1
---

## Commands

```sh
git sprout add [<options>] <path> [<commit-ish>]
git worktree-fast add [<options>] <path> [<commit-ish>]
```

`git worktree-fast` is a second name for the same program. Git finds each command by the name of its binary: `git-sprout` and `git-worktree-fast`.

`add` takes the arguments of `git worktree add`. It exits with the status that git returns, and it writes the same output.

Any other subcommand goes to `git worktree` unchanged. `git sprout list` runs `git worktree list`.

```sh
git sprout shim install
git sprout shim uninstall
git sprout shim status
```

`shim` installs, removes and checks the `git` shim. Under the name `git`, the program sends `git [<global options>] worktree add` to git-sprout and runs every other command with the real git. [Tools that run git themselves](/docs/guides/make-it-automatic/#tools-that-run-git-themselves) describes the shim. `shim install` is for installs that do not ship a shim (cargo, release archives, mise). The Homebrew formula ships one in `$(brew --prefix)/opt/git-sprout/libexec/shim`: put that directory first on `PATH`. `shim status` accepts either, and `shim install` installs nothing when a git-sprout link is already first on `PATH`.

```sh
git sprout --version
```

The version flag (`--version` or `-V`) prints `git-sprout` and the version number.

## Options

| Option | Effect |
|---|---|
| Any option of `git worktree add` | Passed to git. The tool accelerates the options it recognizes and hands the rest to git. |
| `--no-cow` | Do not clone. Run plain `git worktree add`. |

git's global options before the subcommand (`-C`, `-c`, `--config-env`, `--git-dir`, `--work-tree`, `--namespace`, `--exec-path=<path>` and the standalone ones such as `--no-pager`) are kept in place. A global option it does not know sends the whole command to git.

`--git-dir`, `--work-tree` and git's own variables such as `GIT_DIR`, `GIT_WORK_TREE` and `GIT_INDEX_FILE` choose the repository the new worktree is added to, as they do for `git worktree add`. The commands git-sprout then runs in one worktree, the new one or the checkout it clones from, ignore them and use that worktree's own `.git`.

## Environment variables

| Variable | Effect |
|---|---|
| `SPROUT_DISABLE=1` | Do not clone. Run plain `git worktree add`. |
| `SPROUT_STATS=1` | Print what the run did, as one JSON line on stderr, prefixed with `sprout-stats: `. |
| `SPROUT_STATS_FILE` | With `SPROUT_STATS=1`, append the JSON line to this file instead. |
| `SPROUT_REAL_GIT` | The git that git-sprout runs. The shim sets it to the real git it found on `PATH`, so that the commands it starts do not search again. A value that is not an absolute path to an executable file is ignored. |
| `SPROUT_SHIM_DEPTH` | Set by the shim: how many shims started one another. At 16 the shim stops with an error, because a wrapper `git` on `PATH` after the shim leads back to it. |

[Check that it cloned](/docs/guides/check-that-it-cloned/) describes the fields of the statistics line.

## When git does the work

The command runs `git worktree add` in these cases, with the same arguments and without cloning: `--no-cow`, `SPROUT_DISABLE=1`, `--no-checkout`, `--orphan`, a repository with no commit, an option it does not recognize, and a repository or filesystem it cannot clone from. [Compatibility](/docs/reference/compatibility/#when-it-hands-the-command-to-git) lists them all.
