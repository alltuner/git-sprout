---
title: Coding agents and CI
description: Use git-sprout where an agent or a CI job creates a worktree for every task.
sidebar:
  order: 2
---

A worktree is a standard way to give a coding agent a tree it can break without touching yours. Tools that run agents in parallel create one worktree per task, and they create and delete them all day. Each plain `git worktree add` writes a full copy of the repository.

On a repository like the Linux kernel, one copy is 1.8 GB. An engineer who runs several agents on a monorepo allocates that again for every task. On a CI or agent machine, this becomes a disk provisioning cost.

## Use it

git-sprout takes the arguments of `git worktree add`, so you can swap the command wherever you control it.

```sh
git sprout add --no-track ../task-42 -b task-42 origin/main
```

If you write the script that creates the worktree, call `git sprout add` there. If a tool starts `git` itself, install the `git` shim. See [Tools that run git themselves](/docs/guides/make-it-automatic/#tools-that-run-git-themselves).

## Tell your agent

Add this to your agent's instructions:

```text
When you need a git worktree, run `git sprout add` with the same
arguments you would give `git worktree add`.
```

## What has to be true

- Every worktree and its source checkout must be on the same volume, and the volume must clone blocks. See [Getting started](/docs/getting-started/#what-has-to-be-true).
- The repository needs a checkout for the new worktree to clone from. A fresh CI clone has one: the main worktree.
- A repository that arrives as a copy has stale stat data. Run `git update-index --refresh` once. See [Check that it cloned](/docs/guides/check-that-it-cloned/).
