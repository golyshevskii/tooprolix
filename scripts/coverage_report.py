"""
Read a coverage report, refuse to believe it if it did not measure what it claims, and print the
percentage.

A percentage rises when less is measured (branch coverage off, a file dropped from discovery, an
orphaned module), and the report stays plausible. So the report is graded against the source tree
on disk first, and the run fails instead of printing a flattering figure. The printed number is
read from the report and truncated, never rounded up.

Not fully refused: a report measuring MORE than the build (llvm-cov merging stale objects) deflates
the percentage; only a phantom under a file defining no function is caught.

Usage (this is the exact invocation in the Makefile's `rust.cov` recipe):

    python3 scripts/coverage_report.py --report target/coverage/llvm-cov.json --format llvm-cov

Run: make rust.cov / make py.cov / make cov
"""

from __future__ import annotations

import argparse
import json
import re
from decimal import ROUND_DOWN, Decimal
from pathlib import Path
from typing import Any

RUST_REPORT_FORMAT = "llvm-cov"
PYTHON_REPORT_FORMAT = "coverage.py"

# Derived from `--format` so the label cannot describe the wrong report.
_LABELS = {RUST_REPORT_FORMAT: "rust coverage", PYTHON_REPORT_FORMAT: "python coverage"}


def format_percent(percent: float) -> str:
    """
    Format a coverage percentage as one decimal, truncated toward zero.

    Truncated so the figure never overstates (99.96% reads `99.9%`). `Decimal` on the `repr`
    because `83.9 * 10` is `838.9999999999999` in floats.
    """
    truncated = Decimal(repr(float(percent))).quantize(Decimal("0.1"), rounding=ROUND_DOWN)
    return f"{truncated}%"


def percent_from_report(report: Path, report_format: str) -> float:
    """
    Read the total percentage out of a coverage tool's JSON report.

    A missing field raises `KeyError` instead of defaulting to 0.0, so a schema change cannot pass
    for zero coverage. The Rust figure is line coverage and the Python one folds in branches: they
    are not comparable.
    """
    data: Any = json.loads(report.read_text(encoding="utf-8"))

    if report_format == RUST_REPORT_FORMAT:
        # Lines: `branches` reads 0/0 on the pinned stable toolchain.
        return float(data["data"][0]["totals"]["lines"]["percent"])

    if report_format == PYTHON_REPORT_FORMAT:
        # Not `percent_covered_display`: it is pre-rounded.
        return float(data["totals"]["percent_covered"])

    raise ValueError(f"unknown report format: {report_format!r}")


# Per format: (source dirs, extension, top-level subdirs that are test data). Deliberately not read
# from `[tool.coverage.run]`: a check reading the config it checks agrees with any edit to it. The
# pyproject `source` and this list must agree; each catches a different narrowing.
_SOURCE_TREES: dict[str, tuple[tuple[str, ...], str, tuple[str, ...]]] = {
    RUST_REPORT_FORMAT: (("src",), ".rs", ()),
    PYTHON_REPORT_FORMAT: (("corpus", "scripts"), ".py", ("checkouts", "fixtures")),
}


def measurable_source_files(repo_root: Path, report_format: str) -> set[str]:
    """
    Walk the filesystem for the source files a coverage run of `report_format` must measure.

    Walked, not listed: coverage.py misses unexecuted files outside importable packages, and a
    fixed list would agree with a report that dropped a new file.
    """
    root_names, suffix, excluded = _SOURCE_TREES[report_format]
    return {
        path.relative_to(repo_root).as_posix()
        for root_name in root_names
        for path in (repo_root / root_name).rglob(f"*{suffix}")
        # Top-level only, matching the `omit` globs in pyproject.toml (`corpus/fixtures/*`).
        if path.is_file() and not set(path.relative_to(repo_root / root_name).parts[:1]) & set(excluded)
    }


def _measured_files(data: Any, report_format: str, repo_root: Path) -> set[str]:
    if report_format == RUST_REPORT_FORMAT:
        names = [entry["filename"] for entry in data["data"][0]["files"]]
    else:
        names = list(data["files"])
    measured = set()
    for name in names:
        path = Path(name)
        # llvm-cov paths are absolute. One outside the repo is kept verbatim to surface as unexpected.
        measured.add(
            path.relative_to(repo_root).as_posix()
            if path.is_absolute() and path.is_relative_to(repo_root)
            else path.as_posix()
        )
    return measured


def _defines_functions(repo_root: Path, name: str) -> bool:
    r"""
    Whether a source file's own text defines something `cargo llvm-cov` could have instrumented.

    A file without one may be absent from an llvm-cov report and must not be present in one.
    `\bfn\s` also matches `fn` followed by a newline or tab, which an orphaned (unformatted) file
    may contain.

    Known ceilings: functions from a macro expansion are invisible (the one macro in `src/` makes none), so
    such a file is silently excused when absent and blamed on a stale object when present; `fn ` in
    comments or strings also matches.
    """
    return re.search(r"\bfn\s", (repo_root / name).read_text(encoding="utf-8")) is not None


def verify_report_measured_the_source_tree(data: Any, report_format: str, repo_root: Path) -> None:
    """
    Refuse a report that measured something other than the whole source tree.

    Catches what a plausible percentage hides: branch coverage off, a source file missing from the
    denominator, and test code inside it.
    """
    if report_format == PYTHON_REPORT_FORMAT and not data["meta"]["branch_coverage"]:
        raise ValueError(
            "the coverage report says branch coverage was OFF, so this percentage counts statements "
            "only and is not the measure it is read as; restore `branch = true` under "
            "[tool.coverage.run] in pyproject.toml"
        )

    expected = measurable_source_files(repo_root, report_format)
    measured = _measured_files(data, report_format, repo_root)

    missing = expected - measured
    # Stale objects can add records under real filenames; only those under a function-less file
    # are caught.
    # ponytail: the full fix grades against the `-object` list given to `llvm-cov export`; build
    # it when a phantom lands under a function-bearing file.
    if report_format == RUST_REPORT_FORMAT and (
        phantom := {name for name in measured & expected if not _defines_functions(repo_root, name)}
    ):
        raise ValueError(
            f"the coverage report measured {len(phantom)} source file(s) that define no "
            f"function: {', '.join(sorted(phantom))} — llvm-cov cannot have instrumented that "
            f"text, so the denominator carries records from a stale object; clear the target "
            f"directory of artifacts no current target builds and measure again"
        )
    if missing and report_format == RUST_REPORT_FORMAT:
        # llvm-cov omits files with nothing to instrument; any other missing file was orphaned
        # from the module tree or feature-gated. `==`, not `!=`: a new format gets no excuse.
        missing = {name for name in missing if _defines_functions(repo_root, name)}
    if missing:
        raise ValueError(
            f"the coverage report never measured {len(missing)} source file(s) that exist on disk: "
            f"{', '.join(sorted(missing))} — they are outside the denominator, so the percentage is "
            f"higher than the truth"
        )
    if extra := measured - expected:
        raise ValueError(
            f"the coverage report measured files outside the source tree: {', '.join(sorted(extra))} "
            f"— the denominator is meant to be production code only, and one that contains the tests "
            f"grows whenever more test code is written"
        )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=Path, required=True, help="JSON report written by the coverage tool")
    parser.add_argument("--format", required=True, choices=[RUST_REPORT_FORMAT, PYTHON_REPORT_FORMAT])
    args = parser.parse_args()

    data: Any = json.loads(args.report.read_text(encoding="utf-8"))
    # Verify before printing: a rejected report must leave no number behind to be quoted.
    verify_report_measured_the_source_tree(data, args.format, Path(__file__).resolve().parents[1])

    percent = percent_from_report(args.report, args.format)
    print(f"{_LABELS[args.format]}: {format_percent(percent)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
