---
title: Numbers
description: What one new worktree costs in disk and time with git worktree add and with git sprout add, measured on macOS.
sidebar:
  order: 3
---

git-sprout saves disk. It does not save time. These figures come from the benchmark harness in [`bench/`](https://github.com/alltuner/git-sprout/tree/main/bench), run on git-sprout 0.1.6 with the differential suite green. The committed report is [`bench/results.json`](https://github.com/alltuner/git-sprout/blob/main/bench/results.json).

## One new worktree

Each row creates one worktree with `git worktree add` and with `git sprout add` from the same source checkout. Disk is the real space the volume gave out (MiB, 1 MiB = 1 048 576 bytes). Each figure is the median of 5 runs. Times are for the small repositories only.

| Repository | `git worktree add` | `git sprout add` |
|---|---|---|
| Linux kernel, 97 398 files, 1.6 GiB | 1883 MiB | 45 MiB |
| 250 MiB, 2000 files | 251 MiB, 0.24 s | 0.8 MiB, 0.32 s |
| 188 MiB, 3000 files, source checkout 6 paths behind | 189 MiB, 0.26 s | 1.7 MiB, 0.37 s |
| 250 MiB, 2000 files, no path shared with the source | 251 MiB, 0.24 s | 251 MiB, 0.44 s |

In every run, both commands produced the same tree and the same set of modified paths.

- The disk saving is close to total at every size, and the cost of the remaining disk scales with the number of files, not with their bytes.
- On a small repository, git-sprout is slower by about 0.1 s. It runs several `git` commands and checks every file before it clones it.
- The kernel row has no time. Wall-clock time on a repository that size varied too much between machines and runs to support a claim, so only the disk figure is published.
- The last row is the worst case. Nothing can be shared, so git-sprout writes the same bytes as git and costs extra time.

## Many worktrees

Ten engineers with five kernel worktrees each have 50 worktrees. At 1883 MiB each, that is about 92 GiB with git. At 45 MiB each, it is about 2.2 GiB with git-sprout.

## How the figures were measured

- Machine: Apple M4 Pro, macOS 27.0.1, git 2.54.0, APFS.
- Kernel: a shallow clone of the Linux kernel, at commit `0c2bc7e`.
- Fixtures other than the kernel hold random bytes, so they do not compress.
- The harness times only the `worktree add` process, and it discards one warm-up run on each side.
- A free-space measurement covers the whole volume, so a busy machine changes it. The harness marks a report it cannot trust, and it refuses to commit one.

These figures are for one machine and one filesystem. The harness also has a btrfs and an ext4 scenario for Linux. Those were not measured for this page.
