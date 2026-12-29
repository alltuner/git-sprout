---
title: Check that it cloned
description: Confirm that a new worktree shares blocks, and find out why one did not.
sidebar:
  order: 3
---

git-sprout creates a correct worktree whether or not it cloned anything. The result looks the same, so check the first few times.

## Read the statistics

Set `SPROUT_STATS=1` and git-sprout prints one JSON line to stderr.

```sh
SPROUT_STATS=1 git sprout add ../wt -b feature
```

To keep the line out of your terminal, set `SPROUT_STATS_FILE` to a path. git-sprout appends one line per run to that file.

```sh
SPROUT_STATS=1 SPROUT_STATS_FILE=/tmp/sprout.jsonl \
  git sprout add ../wt -b feature
```

| Field | Meaning |
|---|---|
| `cloned` | Paths that share blocks with the source. |
| `cloned_directories` | Subtrees cloned in one call. Currently zero on all platforms. |
| `skipped`, `checked_out_by_git` | Paths that git wrote itself. |
| `source` | The checkout the clones came from. |
| `clone_backend` | `apfs`, `ficlone`, `refs` or `none`. |
| `fell_back` | `true` when git did all the work. |
| `fallback_reason` | Why, when `fell_back` is `true`. |

## A copied repository clones nothing

git-sprout clones a file only when git already considers the source's copy unmodified. Git decides this from the inode, size and modification time that it records in the index.

A `cp -r`, an rsync, a container image layer, a restored CI cache and an unpacked tarball give every file a new inode and a new modification time. Every entry then looks modified, even though every byte is the same. The plan comes back empty and the worktree is correct, but nothing is shared.

Run this once in the source repository, and the clones appear:

```sh
git update-index --refresh
```
