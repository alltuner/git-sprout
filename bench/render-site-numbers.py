#!/usr/bin/env python3
# ABOUTME: Writes every benchmark figure on the site from bench/results.json: the Numbers page,
# ABOUTME: the figures repeated on the landing, and the disk chart. `--check` writes nothing.
"""
Renders the site's figures from the committed benchmark report.

    python3 bench/render-site-numbers.py            # rewrite the pages and the chart
    python3 bench/render-site-numbers.py --check    # exit 1 when any of them is out of date
    python3 bench/render-site-numbers.py --print-keys

Two marker forms carry a figure.

In a Markdown body, a span: `<!--bench:kernel.disk.git-->1883 MiB<!--/bench-->`. The script
replaces what sits between the markers.

In YAML frontmatter, which has no inline comment, a template line. The line after it is
rewritten from the template, with `{key}` standing for a figure:

    # bench-line: body: One worktree takes {kernel.disk.git}.
    body: One worktree takes 1883 MiB.

A `<!--bench:region-->` ... `<!--/bench:region-->` pair asserts that every digit inside it
comes from a span, so a figure typed by hand fails the check.

The script reads only the standard library, so Workers Builds, CI and a laptop all run it
with `python3`.
"""

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent
REPORT = REPO_ROOT / "bench" / "results.json"
NUMBERS_PAGE = "docs/reference/numbers.md"
LANDING = "docs/index.md"
CHART = "docs/assets/kernel-disk.svg"
TEXT_TARGETS: list[str] = [NUMBERS_PAGE, LANDING]

# The page names a workload; the harness names a scenario.
WORKLOADS: dict[str, str] = {
    "kernel": "kernel",
    "same": "same-commit",
    "cross": "cross-commit",
    "nomatch": "no-match",
}

# Ten engineers with five worktrees each.
FLEET_WORKTREES = 50

SPAN_RE = re.compile(r"<!--bench:(?!region\b)([A-Za-z0-9_.\-]+)-->(.*?)<!--/bench-->", re.DOTALL)
REGION_RE = re.compile(r"<!--bench:region-->(.*?)<!--/bench:region-->", re.DOTALL)
COMMENT_RE = re.compile(r"<!--.*?-->", re.DOTALL)
LINE_TEMPLATE_RE = re.compile(r"^(\s*)# bench-line: (.*)$")
PLACEHOLDER_RE = re.compile(r"\{([A-Za-z0-9_.\-]+)\}")
DIGITS_RE = re.compile(r"\d")


# --- formatting ----------------------------------------------------------------


def fmt_time(seconds: float) -> str:
    return f"{seconds:.2f} s"


def fmt_size(mebibytes: float) -> str:
    """MiB below 1 GiB, and GiB above, with one decimal under 10."""
    if mebibytes >= 1024:
        return fmt_size_unit(mebibytes / 1024, "GiB")
    return fmt_size_unit(mebibytes, "MiB")


def fmt_size_unit(value: float, unit: str) -> str:
    return f"{value:.1f} {unit}" if value < 10 else f"{value:.0f} {unit}"


def fmt_mib(mebibytes: float) -> str:
    return fmt_size_unit(mebibytes, "MiB")


def fmt_count(value: int) -> str:
    return f"{value:,}".replace(",", " ") if value >= 10000 else str(value)


# --- the figures ---------------------------------------------------------------


def median(scenario: dict[str, Any], side: str, metric: str) -> float:
    return float(scenario["sides"][side][metric]["median"])


def require_publishable(report: dict[str, Any], scenarios: dict[str, dict[str, Any]]) -> None:
    """Refuse a report that cannot support a published claim."""
    problems: list[str] = []
    if report["baseline_only"]:
        problems.append("the report is baseline-only: its git-sprout column is git worktree add")
    if not report["quality"]["trustworthy"]:
        problems.append("the report's quality block says it is not trustworthy")
    if not report["differential_verified"]:
        problems.append("the differential suite was not confirmed green for this build")
    for key, scenario_id in WORKLOADS.items():
        scenario = scenarios.get(scenario_id)
        if scenario is None or scenario["status"] != "ok":
            problems.append(f"scenario {scenario_id} was not measured")
            continue
        comparison = scenario["comparison"]
        if not (comparison["tree_oid_match"] and comparison["dirty_paths_match"]):
            problems.append(f"scenario {scenario_id}: the two commands did not produce the same worktree")
    if problems:
        raise SystemExit("bench: cannot publish this report:\n  " + "\n  ".join(problems))


def build_keys(report: dict[str, Any]) -> dict[str, str]:
    scenarios = {s["id"]: s for s in report["scenarios"]}
    require_publishable(report, scenarios)

    keys: dict[str, str] = {}
    for key, scenario_id in WORKLOADS.items():
        scenario = scenarios[scenario_id]
        fixture = scenario["fixture"]
        keys[f"{key}.files"] = fmt_count(fixture["tracked_files"])
        keys[f"{key}.size"] = fmt_size(fixture["logical_bytes"] / 1024**2)
        for side in ("git", "sprout"):
            keys[f"{key}.disk.{side}"] = fmt_mib(median(scenario, side, "disk_mb"))
            keys[f"{key}.time.{side}"] = fmt_time(median(scenario, side, "time_s"))

    kernel = scenarios["kernel"]
    git_disk = median(kernel, "git", "disk_mb")
    sprout_disk = median(kernel, "sprout", "disk_mb")
    keys["kernel.commit"] = kernel["fixture"]["source_commit"][:7]
    keys["kernel.disk.ratio"] = f"{git_disk / sprout_disk:.0f}x"
    keys["fleet.worktrees"] = str(FLEET_WORKTREES)
    keys["fleet.disk.git"] = fmt_size(git_disk * FLEET_WORKTREES)
    keys["fleet.disk.sprout"] = fmt_size(sprout_disk * FLEET_WORKTREES)

    machine = report["machine"]
    keys["env.machine"] = (
        f"{machine['cpu']}, {machine['os']}, "
        f"git {machine['git_version'].removeprefix('git version ').split(' ')[0]}, "
        f"{machine['filesystem'].upper()}"
    )
    keys["tool.version"] = report["tool"]["version"].removeprefix("git-sprout ")
    keys["runs"] = str(report["runs_per_side"])
    keys["unit.mib"] = "1 048 576 bytes"
    return keys


def disk_chart(report: dict[str, Any], keys: dict[str, str]) -> str:
    """Two bars, git worktree add and git sprout add, drawn to the same scale."""
    kernel = {s["id"]: s for s in report["scenarios"]}["kernel"]
    git_disk = median(kernel, "git", "disk_mb")
    sprout_disk = median(kernel, "sprout", "disk_mb")
    bar_width = 290.0
    rows = [
        ("git worktree add", git_disk, keys["kernel.disk.git"], "#8a7f84"),
        ("git sprout add", sprout_disk, keys["kernel.disk.sprout"], "#5b2333"),
    ]
    parts = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 420 170" role="img" '
        'font-family="Figtree, system-ui, sans-serif" font-size="15">',
        '<rect width="420" height="170" rx="8" fill="#f7f4f3"/>',
        '<text x="16" y="28" font-size="13" fill="#6b5f64">'
        f"One Linux kernel worktree, {keys['kernel.files']} files</text>",
    ]
    for index, (label, value, text, color) in enumerate(rows):
        y = 44 + index * 60
        width = max(value / git_disk * bar_width, 3.0)
        parts.append(f'<text x="16" y="{y + 14}" fill="#2a2326">{label}</text>')
        parts.append(f'<rect x="16" y="{y + 22}" width="{width:.1f}" height="24" rx="3" fill="{color}"/>')
        parts.append(f'<text x="{16 + width + 8:.1f}" y="{y + 40}" fill="#2a2326">{text}</text>')
    parts.append("</svg>")
    return "\n".join(parts) + "\n"


# --- rewriting -----------------------------------------------------------------


def fill_spans(text: str, keys: dict[str, str], problems: list[str], name: str) -> str:
    def span(match: re.Match[str]) -> str:
        key = match.group(1)
        if key not in keys:
            problems.append(f"{name}: marker '{key}' has no value in the report")
            return match.group(0)
        return f"<!--bench:{key}-->{keys[key]}<!--/bench-->"

    return SPAN_RE.sub(span, text)


def fill_templates(text: str, keys: dict[str, str], problems: list[str], name: str) -> str:
    """Rewrites the line after each `# bench-line:` template."""
    lines = text.split("\n")
    for index, line in enumerate(lines[:-1]):
        match = LINE_TEMPLATE_RE.match(line)
        if not match:
            continue
        indent, template = match.groups()
        missing = [key for key in PLACEHOLDER_RE.findall(template) if key not in keys]
        if missing:
            problems.append(f"{name}: template uses {missing[0]!r}, which the report does not have")
            continue
        lines[index + 1] = indent + PLACEHOLDER_RE.sub(lambda m: keys[m.group(1)], template)
    return "\n".join(lines)


def hand_typed_figures(text: str) -> list[str]:
    """Lines in a bench region that carry a digit no span produced."""
    offenders: list[str] = []
    for region in REGION_RE.findall(text):
        visible = COMMENT_RE.sub(" ", SPAN_RE.sub(" ", region))
        offenders += [line.strip() for line in visible.splitlines() if DIGITS_RE.search(line)]
    return offenders


def render_text(relative: str, keys: dict[str, str], problems: list[str]) -> tuple[str, str]:
    path = REPO_ROOT / relative
    original = path.read_text()
    updated = fill_templates(fill_spans(original, keys, problems, relative), keys, problems, relative)
    if original.count("<!--bench:region-->") != original.count("<!--/bench:region-->"):
        problems.append(f"{relative}: unbalanced bench region markers")
    problems += [
        f"{relative}: a figure typed by hand inside a bench region: {line}"
        for line in hand_typed_figures(updated)
    ]
    return original, updated


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    parser.add_argument("--check", action="store_true", help="write nothing; exit 1 when a file is out of date")
    parser.add_argument("--print-keys", action="store_true", help="print every key and its value")
    args = parser.parse_args()

    report = json.loads(REPORT.read_text())
    keys = build_keys(report)
    if args.print_keys:
        for key in sorted(keys):
            print(f"{key}\t{keys[key]}")
        return 0

    problems: list[str] = []
    outputs: dict[str, tuple[str, str]] = {
        relative: render_text(relative, keys, problems) for relative in TEXT_TARGETS
    }
    chart_path = REPO_ROOT / CHART
    outputs[CHART] = (chart_path.read_text() if chart_path.exists() else "", disk_chart(report, keys))

    for problem in problems:
        print(f"bench: {problem}", file=sys.stderr)
    if problems:
        return 1

    stale = [relative for relative, (before, after) in outputs.items() if before != after]
    if args.check:
        for relative in stale:
            print(f"bench: {relative} is out of date; run `just site-numbers`", file=sys.stderr)
        return 1 if stale else 0

    for relative in stale:
        (REPO_ROOT / relative).parent.mkdir(parents=True, exist_ok=True)
        (REPO_ROOT / relative).write_text(outputs[relative][1])
        print(f"bench: wrote {relative}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
