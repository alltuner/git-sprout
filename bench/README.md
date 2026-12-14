# bench — where every number on the site comes from

The scripts here measure and write `results.json`. `render-site-numbers.py` writes every
figure on the site's Numbers page (`docs/reference/numbers.md`), the figures the landing
page repeats and the disk chart (`docs/assets/kernel-disk.svg`) from `results.json`.
`just site` runs it before the build, and CI fails when its output differs from what is
committed.

```
bench/
  run.sh                  the driver; `just bench`
  lib.sh                  timing, real-disk accounting, machine facts
  loopfs.sh               loopback btrfs / XFS / ext4 images for the Linux scenarios
  build-report.py         raw NDJSON -> bench.json
  render-site-numbers.py  results.json -> the Numbers page, the landing figures, the chart
  results/bench.json      output of a local run (gitignored)
  results.json            the committed, release-time copy the site renders from
```

## Running it

```bash
just bench                        # every scenario
just bench kernel same-commit     # a subset
just bench --baseline-only        # git worktree add on both sides; no tool needed
just bench --fetch kernel         # download the kernel fixture (about 2 GB)
just bench --runs 5
just site-numbers                 # rewrite the pages from results.json
python3 bench/render-site-numbers.py --check       # write nothing; exit 1 when out of date
python3 bench/render-site-numbers.py --print-keys  # every key and its value
```

The tool under measurement is taken from `$SPROUT_BIN`, else
`./target/release/git-sprout`, else `git-sprout` on `PATH`. With none of those the
run degrades to `--baseline-only` rather than failing: the harness is fully
exercisable before the tool exists, and the report says so.

Fixtures and scratch live under `$BENCH_CACHE` (default
`~/.cache/git-sprout-bench`), never inside the repo. The kernel clone is kept
between runs; everything else is rebuilt and deleted.

## Scenarios

| id | what it measures |
| --- | --- |
| `kernel` | shallow clone of the Linux kernel — the headline row, and the only fixture that exercises case-colliding paths |
| `same-commit` | 250 MB / 2000 files, new worktree at the same commit |
| `cross-commit` | 188 MB / 3000 files, source checkout six paths behind the target |
| `no-match` | 250 MB / 2000 files where the target commit shares no blob with the source checkout — the worst case, budgeted at ≤30% overhead |
| `btrfs` | 188 MB / 1500 files on a loopback btrfs image; also captures `btrfs filesystem du` |
| `ext4` | the same tree on ext4, which has no block cloning, so the tool must fall back |

`btrfs` and `ext4` need Linux, root, and `mkfs.btrfs` / `mkfs.ext4`. Anywhere else
they are recorded with `"status": "skipped"` and a `skip_reason` naming what was
missing — they never fail the run and never carry a guessed number. The release-time
report is assembled from a macOS run and a Linux CI run:

```bash
./bench/run.sh --merge linux-ci-bench.json --promote
```

`--merge` folds in scenarios this machine skipped; each scenario keeps its own
`machine` block, so a reader can always tell which machine produced which row.

## Methodology

- **Wall clock** is measured around the `worktree add` process only, by a single
  wrapper process, so no shell or interpreter startup lands inside the measurement.
- **Real disk consumed** is a free-space delta on the volume holding the worktree,
  sampled until two readings agree within 2 MB, because APFS keeps accounting for a
  while after a large write. Logical size (`du`, `ls`) is deliberately not used: the
  whole point is that logical size does not change and allocation does.
- Each side runs one **discarded warm-up** before its timed runs, so whichever side
  goes first does not pay the cold page cache.
- Each side runs `--runs` times (default 3); the report carries median, min, max and
  every sample.
- After each run the new worktree's **first `git status --porcelain`** is timed, and
  its **tree oid** and dirty-path count recorded. The report's `comparison` block
  states whether the two sides produced the same tree oid and the same dirty count.
- Fixture content is random bytes, because a compressible fixture would understate
  what a real checkout allocates and flatter every disk figure on the page.

### The disk figure needs a quiet volume

A free-space delta measures the whole volume, so anything else writing or deleting
gigabytes during a run lands in the number — a concurrent build or test suite can
produce a worktree that apparently consumed nothing, or negative disk. The harness
does not hide this:

- `settle_kb` gives up after `SETTLE_TIMEOUT_S` (default 20) if free space never
  stops moving, and the sample is recorded with `"settled": false`.
- Every side carries `unsettled_runs`, `stable` (its slowest run took no more than
  twice its fastest), and `load_avg` (median, min, max of the one-minute load average
  at the end of each run).
- The report's top-level `quality` block names every unsettled and unstable side and
  reduces them to one boolean, `trustworthy`.

**`--promote` refuses a report whose `quality.trustworthy` is false**, so figures
measured next to a busy build cannot reach a page. This is not a formality: a
contaminated run will flatter or slander the tool at random, and spec §9.1 is emphatic
that the honest framing is the persuasive one.

## The Linux rows in CI

`bench/ci-linux.sh` is the entry point for `btrfs` and `ext4`. It re-execs itself
under `sudo`, installs `btrfs-progs` / `e2fsprogs` if they are missing, and writes its
own report:

```bash
# in a privileged container
docker run --rm --privileged -v "$PWD:/src" -w /src debian:stable-slim \
  bash bench/ci-linux.sh
# on a Linux CI runner
sudo -E bench/ci-linux.sh --out bench/results/linux.json
```

## Provenance and the `provisional` flag

Every report carries `"provisional": true` — at the top level and on every scenario —
until two things are true: the run measured a real `git-sprout` binary (not
`--baseline-only`), and it was invoked with `--differential-verified`, which the
release process passes only when the differential suite is green. Nothing here may be
presented as verified before then.

In a `--baseline-only` report the `sprout` side is a real measurement of
`git worktree add`, recorded with `"tool": "git worktree add"` so it cannot be
mistaken for the tool. Never publish those figures in a tool column.

`--promote` copies the report to `bench/results.json` and refuses to do it for a
baseline-only run, so a promoted report is always a measurement of the tool.

## JSON schema (`schema_version: 1`)

Sizes are binary: `MB` is 2²⁰ bytes, `GB` is 2³⁰.

```jsonc
{
  "schema_version": 1,
  "generated_at": "2026-08-19T11:30:28+00:00",  // ISO 8601, UTC
  "provisional": true,             // no figure here is verified while this is true
  "baseline_only": true,           // both sides were `git worktree add`
  "differential_verified": false,  // the differential suite was green for this build
  "runs_per_side": 3,
  "quality": {                     // is this report fit to publish?
    "unsettled_sides": [],         // "kernel.git" — free space never stopped moving
    "unstable_sides": [],          // "kernel.git" — slowest run over 2x the fastest
    "trustworthy": true            // --promote refuses the report when this is false
  },
  "units": { "time_s": "...", "disk_mb": "...", ... },   // prose, per metric suffix
  "tool":    { "name": "git-sprout", "path": "...", "version": "..." },
  "machine": {
    "cpu": "Apple M2", "cores": 8, "os": "macOS 26.6.1",
    "kernel": "Darwin 25.6.0", "arch": "arm64",
    "git_version": "git version 2.55.0", "filesystem": "apfs",
    "scratch_path": "/Users/.../.cache/git-sprout-bench"
  },
  "scenarios": [
    {
      "id": "kernel",
      "provisional": true,
      "title": "Linux kernel shallow clone",   // never carries a number
      "status": "ok",                          // ok | skipped | failed
      "skip_reason": null,                     // why, when status is not ok
      "machine": { ... },                      // the machine that measured THIS row
      "fixture": {
        "tracked_files": 95056,
        "logical_bytes": 1518073744,           // working tree, excluding .git
        "source_commit": "<full oid>",
        "target_commitish": "HEAD",
        "filesystem": "apfs"
      },
      "sides": {
        "git": {
          "tool": "git worktree add",          // what actually ran
          "command": ["git", "worktree", "add", "-b", "...", "..."],
          "cwd": "/path/to/source/repo",
          "runs": 3,
          "time_s":         { "median": 11.58, "min": ..., "max": ..., "samples": [...] },
          "disk_mb":        { "median": 1805.0, "min": ..., "max": ..., "samples": [...] },
          "first_status_s": { "median": 0.35,  "min": ..., "max": ..., "samples": [...] },
          "load_avg":       { "median": 0.9,   "min": ..., "max": ..., "samples": [...] },
          "unsettled_runs": 0,                 // runs whose disk figure is untrustworthy
          "stable": true,                      // slowest run within 2x of the fastest
          "tree_oid": "92b9cabb...",           // a list, if the runs disagreed
          "dirty_paths": 13
        },
        "sprout": { ... same shape ... }
      },
      "comparison": {
        "time_ratio": 2.12,        // git / sprout; null when the divisor is ~0
        "disk_ratio": 42.0,
        "tree_oid_match": true,
        "dirty_paths_match": true
      },
      "proof": {                   // btrfs only
        "label": "btrfs filesystem du -s",
        "text": "       Total   Exclusive  Set shared  Filename\n..."
      }
    }
  ]
}
```

Every metric's units are in its field name: `_s` is seconds, `_mb` is mebibytes,
`_bytes` is bytes. `time_ratio` and `disk_ratio` are dimensionless and are `null`
rather than a large number when the divisor is under 0.005.

## Markers on the site

A figure on a page is either a span in a Markdown body or a template line in YAML
frontmatter. A name is `scenario.metric.side` (`kernel.disk.git`, `same.time.sprout`),
and `--print-keys` lists them all.

```md
Linux kernel, <!--bench:kernel.files-->97 398<!--/bench--> files
```

```yaml
# bench-line: body: One worktree takes {kernel.disk.git}.
body: One worktree takes 1883 MiB.
```

The script rewrites what sits between a span's markers, and the line after a
`# bench-line:` template. Put `<!--bench:region-->` and `<!--/bench:region-->` around a
passage to assert that it holds no hand-typed digit. The script also refuses to publish a
report that is baseline-only, not `trustworthy`, not `differential_verified`, or whose two
sides produced different worktrees.
