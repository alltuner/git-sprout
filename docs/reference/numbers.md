---
title: Numbers
description: What one new worktree costs in disk and time with git worktree add and with git sprout add, measured on macOS.
sidebar:
  order: 3
---

<!--bench:region-->
git-sprout saves disk. It does not save time. These figures come from the benchmark harness in [`bench/`](https://github.com/alltuner/git-sprout/tree/main/bench), run on git-sprout <!--bench:tool.version-->0.1.6<!--/bench--> with the differential suite green. A script writes every figure on this page from the committed report, [`bench/results.json`](https://github.com/alltuner/git-sprout/blob/main/bench/results.json).

![Bar chart of the disk one Linux kernel worktree uses. The git sprout add bar is a small fraction of the git worktree add bar.](/assets/kernel-disk.svg)

## One new worktree

Each row creates one worktree with `git worktree add` and with `git sprout add` from the same source checkout. Disk is the real space the volume gave out, in MiB (one MiB is <!--bench:unit.mib-->1 048 576 bytes<!--/bench-->). Each figure is the median of <!--bench:runs-->5<!--/bench--> runs. Times are for the small repositories only.

| Repository | `git worktree add` | `git sprout add` |
|---|---|---|
| Linux kernel, <!--bench:kernel.files-->97 398<!--/bench--> files, <!--bench:kernel.size-->1.6 GiB<!--/bench--> | <!--bench:kernel.disk.git-->1883 MiB<!--/bench--> | <!--bench:kernel.disk.sprout-->45 MiB<!--/bench--> |
| <!--bench:same.size-->250 MiB<!--/bench-->, <!--bench:same.files-->2000<!--/bench--> files | <!--bench:same.disk.git-->251 MiB<!--/bench-->, <!--bench:same.time.git-->0.24 s<!--/bench--> | <!--bench:same.disk.sprout-->0.8 MiB<!--/bench-->, <!--bench:same.time.sprout-->0.32 s<!--/bench--> |
| <!--bench:cross.size-->188 MiB<!--/bench-->, <!--bench:cross.files-->3000<!--/bench--> files, source checkout behind the target | <!--bench:cross.disk.git-->189 MiB<!--/bench-->, <!--bench:cross.time.git-->0.26 s<!--/bench--> | <!--bench:cross.disk.sprout-->1.7 MiB<!--/bench-->, <!--bench:cross.time.sprout-->0.37 s<!--/bench--> |
| <!--bench:nomatch.size-->250 MiB<!--/bench-->, <!--bench:nomatch.files-->2000<!--/bench--> files, no path shared with the source | <!--bench:nomatch.disk.git-->251 MiB<!--/bench-->, <!--bench:nomatch.time.git-->0.24 s<!--/bench--> | <!--bench:nomatch.disk.sprout-->251 MiB<!--/bench-->, <!--bench:nomatch.time.sprout-->0.44 s<!--/bench--> |

In every run, both commands produced the same tree and the same set of modified paths.

- The disk saving is close to total at every size, and the cost of the remaining disk scales with the number of files, not with their bytes.
- On a small repository, git-sprout is slower: <!--bench:same.time.sprout-->0.32 s<!--/bench--> against <!--bench:same.time.git-->0.24 s<!--/bench-->. It runs several `git` commands and checks every file before it clones it.
- The kernel row has no time. Wall-clock time on a repository that size varied too much between machines and runs to support a claim, so only the disk figure is published.
- The last row is the worst case. Nothing can be shared, so git-sprout writes the same bytes as git and costs extra time.

## Many worktrees

Ten engineers with five kernel worktrees each have <!--bench:fleet.worktrees-->50<!--/bench--> worktrees. At <!--bench:kernel.disk.git-->1883 MiB<!--/bench--> each, that is about <!--bench:fleet.disk.git-->92 GiB<!--/bench--> with git. At <!--bench:kernel.disk.sprout-->45 MiB<!--/bench--> each, it is about <!--bench:fleet.disk.sprout-->2.2 GiB<!--/bench--> with git-sprout.

## How the figures were measured

- Machine: <!--bench:env.machine-->Apple M4 Pro, macOS 27.0.1, git 2.54.0, APFS<!--/bench-->.
- Kernel: a shallow clone of the Linux kernel, at commit <!--bench:kernel.commit-->0c2bc7e<!--/bench-->.
- Fixtures other than the kernel hold random bytes, so they do not compress.
- The harness times only the `worktree add` process, and it discards one warm-up run on each side.
- A free-space measurement covers the whole volume, so a busy machine changes it. The harness marks a report it cannot trust, and the renderer refuses to publish one.

These figures are for one machine and one filesystem. The harness also has scenarios for Linux filesystems. Those were not measured for this page.
<!--/bench:region-->
