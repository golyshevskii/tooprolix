"""
AC3 release benchmark: a full warm-cache run over pinned repositories, well under 5 s.

Every run is checked before it is timed: an unexpected exit code or empty output aborts the
whole benchmark instead of contributing a fast sample of a crash. Every root has findings, so
`EXPECT_EXIT` is 1. Timings are wall-clock on one machine (see `corpus/REPORT.md` §7.6):
re-runnable, not byte-reproducible.

Usage:
    CORPUS_ROOT=/somewhere/outside uv run python3 corpus/bench.py

The binary is selected only by `TOOPROLIX_BIN`, as in `corpus/run_all.sh` and
`corpus/determinism_check.sh`; the script takes no arguments.
"""

from __future__ import annotations

import json
import os
import statistics
import subprocess
import sys
import time
from collections.abc import Sequence
from pathlib import Path

#: `(run name, walk root)`, ordered by size. `crewAI` is narrowed: the whole repository exits 2
#: (unparsable Jinja templates). `corpus/run_all.sh` owns these pairs;
#: `tests/unit/test_units.py::TestOneOwnerForTheRunTable` fails if this copy drifts.
ROOTS: tuple[tuple[str, str], ...] = (
    ("requests", "requests"),
    ("pydantic", "pydantic"),
    ("langgraph", "langgraph"),
    ("crewAI", "crewAI/lib/crewai"),
    ("OpenHands", "OpenHands"),
    ("openai-agents-python", "openai-agents-python"),
)

#: The exit code every root above produces. Not a wildcard: see the module docstring.
EXPECT_EXIT: int = 1

#: Samples per root, plus one discarded run to warm the page cache.
SAMPLES: int = 10

#: The same fallback the two shell runners use.
DEFAULT_BINARY: Path = Path(__file__).resolve().parents[1] / "target/release/tooprolix"


def binary_from() -> Path:
    """
    Return `$TOOPROLIX_BIN`, else the release build.

    Matches the shell runners' `${TOOPROLIX_BIN:-...}`, so a substituted binary reaches all three
    runners. There is deliberately no positional override: it would let this runner measure a
    different binary than the shells.
    """
    override: str | None = os.environ.get("TOOPROLIX_BIN")
    # Absolute against the caller's cwd: runs use `cwd=CORPUS_ROOT`, where a relative path would
    # name another file. `absolute()`, not `resolve()`, matches the shells' `$PWD/$BINARY`.
    return (Path(override) if override else DEFAULT_BINARY).absolute()


def time_run(binary: Path, root: str, *, expect_exit: int, cwd: Path | None = None) -> float:
    """
    Run `binary check <root>` once and return the wall-clock milliseconds.

    # Raises
    `RuntimeError` if the run exited with anything but `expect_exit`, or produced no output at all:
    either way it measured nothing.
    """
    started = time.perf_counter()
    try:
        done = subprocess.run([str(binary), "check", root], capture_output=True, cwd=cwd, check=False)
    except OSError as error:
        raise RuntimeError(f"{binary} could not be run: {error}") from error
    elapsed = (time.perf_counter() - started) * 1000

    if done.returncode != expect_exit:
        raise RuntimeError(
            f"{binary} check {root} gave exit {done.returncode}, expected {expect_exit}; "
            f"stderr: {done.stderr.decode(errors='replace').strip()[:200]}"
        )
    if not done.stdout.strip():
        raise RuntimeError(f"{binary} check {root} produced no output — nothing was measured")
    return elapsed


def verify_subject(binary: Path, name: str, root: str, runs_dir: Path, *, cwd: Path) -> None:
    """
    Check that `root` is the tree `corpus/runs/<name>.json` was recorded from, before timing it.

    A substituted, stale or dirty `CORPUS_ROOT` passes every `time_run` check. The pin, clean
    worktree and file count are verified by `corpus/run_all.sh` when it records the artifact.

    # Raises
    `RuntimeError` if the artifact is missing or unreadable, if the binary cannot be run at all, or
    if the findings differ from it.
    """
    recorded = runs_dir / f"{name}.json"
    if not recorded.is_file():
        raise RuntimeError(
            f"{recorded} does not exist; run corpus/run_all.sh first — timing a tree that has no "
            f"recorded measurement is timing an unknown tree"
        )
    # This runs before `time_run` and `main` catches only `RuntimeError`, so `OSError` is wrapped here too.
    try:
        done = subprocess.run(
            [str(binary), "check", root, "--format", "json"], capture_output=True, cwd=cwd, check=False
        )
    except OSError as error:
        raise RuntimeError(f"{binary} could not be run: {error}") from error
    try:
        measured = json.loads(done.stdout)["findings"]
    except (ValueError, KeyError) as error:
        raise RuntimeError(f"{binary} check {root} --format json did not produce a report: {error}") from error
    # A killed run leaves a truncated artifact and a schema bump one without `findings`; abort, not traceback.
    try:
        expected = json.loads(recorded.read_text(encoding="utf-8"))["findings"]
    except (OSError, ValueError, KeyError) as error:
        raise RuntimeError(
            f"{recorded.name} is not a readable run artifact ({type(error).__name__}: {error}); "
            f"re-record it with corpus/run_all.sh — timing against an unreadable measurement is "
            f"timing against nothing"
        ) from error
    if measured != expected:
        raise RuntimeError(
            f"{root} does not match {recorded.name}: {len(measured)} findings measured against "
            f"{len(expected)} recorded — this is not the tree run_all.sh verified"
        )


def main(argv: Sequence[str] | None = None) -> int:
    """Print the median/min/max per root. Returns a process exit code."""
    argv = list(argv or [])
    if argv:
        # Refused, not ignored: ignoring would time the default binary instead of the one named.
        print(
            f"error: corpus/bench.py takes no arguments; select the binary with TOOPROLIX_BIN. Got: {argv}",
            file=sys.stderr,
        )
        return 2
    corpus_root = os.environ.get("CORPUS_ROOT")
    if not corpus_root:
        print(
            "error: set CORPUS_ROOT to the checkouts directory (no ancestor .gitignore — see corpus/run_all.sh)",
            file=sys.stderr,
        )
        return 2
    binary = binary_from()

    runs_dir = Path(__file__).resolve().parent / "runs"

    print(f"{'root':<28} {'median':>10} {'min':>10} {'max':>10}")
    for name, root in ROOTS:
        try:
            verify_subject(binary, name, root, runs_dir, cwd=Path(corpus_root))
            time_run(binary, root, expect_exit=EXPECT_EXIT, cwd=Path(corpus_root))  # warm
            samples = [time_run(binary, root, expect_exit=EXPECT_EXIT, cwd=Path(corpus_root)) for _ in range(SAMPLES)]
        except RuntimeError as error:
            print(f"\nBENCHMARK ABORTED on {root}: {error}", file=sys.stderr)
            # Not `continue`: that exits 0 having measured nothing (`TestTheBenchmarkStopsWhenARunFails`).
            return 1
        print(f"{root:<28} {statistics.median(samples):9.1f}ms {min(samples):9.1f}ms {max(samples):9.1f}ms")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
