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
git sprout --version
```

The version flag (`--version` or `-V`) prints `git-sprout` and the version number.

## Options

| Option | Effect |
|---|---|
| Any option of `git worktree add` | Passed to git. The tool accelerates the options it recognizes and hands the rest to git. |
| `--no-cow` | Do not clone. Run plain `git worktree add`. |

git's global options before the subcommand (`-C`, `-c`, `--git-dir`, `--work-tree`, `--namespace` and the standalone ones such as `--no-pager`) are kept in place. A global option it does not know sends the whole command to git.

## Environment variables

| Variable | Effect |
|---|---|
| `SPROUT_DISABLE=1` | Do not clone. Run plain `git worktree add`. |
| `SPROUT_STATS=1` | Print what the run did, as one JSON line on stderr, prefixed with `sprout-stats: `. |
| `SPROUT_STATS_FILE` | With `SPROUT_STATS=1`, append the JSON line to this file instead. |

[Check that it cloned](/docs/guides/check-that-it-cloned/) describes the fields of the statistics line.

## When git does the work

The command runs `git worktree add` in these cases, with the same arguments and without cloning: `--no-cow`, `SPROUT_DISABLE=1`, `--no-checkout`, `--orphan`, a repository with no commit, an option it does not recognize, and a repository or filesystem it cannot clone from. [Compatibility](/docs/reference/compatibility/#when-it-hands-the-command-to-git) lists them all.
