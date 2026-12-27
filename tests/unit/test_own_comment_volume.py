"""
Holds the repository's own Rust to the `[tool.tooprolix]` limits, rustdoc (`///`, `//!`) being the Rust
docstring, and its TOML, YAML, shell and Makefile comments to the `TPX001` default of 100 words.

tooprolix parses only Python, which `this_repository_passes_its_own_check` in `tests/cli.rs` covers.

Run: make test
"""

from __future__ import annotations

import re
import subprocess
import tomllib
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
OWN = tomllib.loads((REPO_ROOT / "pyproject.toml").read_text(encoding="utf-8"))["tool"]["tooprolix"]
LIMIT = {"rustdoc": OWN["docstring-max-volume"], ".rs": OWN["comment-max-volume"], "#": 100}
COMMENT = {
    "rustdoc": re.compile(r"^\s*//(?:/(?!/)|!)(.*)"),
    ".rs": re.compile(r"^\s*//(?!/(?!/)|!)(.*)"),
    "#": re.compile(r"^\s*@?#(?!!)(.*)"),
}
# shortcut: line prefixes only; trailing, `/* */` and `#!` comments are missed and `//` inside a raw string
# counts. No long one exists in the repository today; parse per language if one appears.
SOURCES = re.compile(r"(\.rs|\.toml|\.ya?ml|\.sh|(^|/)Makefile)$")


def comment_runs(lines: list[str], comment: re.Pattern[str]) -> list[tuple[int, int]]:
    """(first line, words) of each own-line comment run; blank lines do not end a run, as in TPX001."""
    runs: list[tuple[int, int]] = []
    start, words = 0, 0
    for number, line in enumerate(lines, 1):
        match = comment.match(line)
        if match:
            start = start or number
            words += len(re.sub(r"[\W_]+", " ", match.group(1)).split())
        elif start and line.strip():
            runs.append((start, words))
            start, words = 0, 0
    if start:
        runs.append((start, words))
    return runs


def test_nothing_loosens_the_decided_limits() -> None:
    assert OWN == {"exclude": ["tests/fixtures"], "comment-max-volume": 50, "docstring-max-volume": 150}


def test_comment_runs_glue_across_blank_lines_and_stop_at_code() -> None:
    lines = ["# one_two", "", "# three", "x = 1", "# four"]
    assert comment_runs(lines, COMMENT["#"]) == [(1, 3), (5, 1)]


def test_own_comments_stay_within_the_limit() -> None:
    tracked = subprocess.run(
        ["git", "ls-files", "-z"], cwd=REPO_ROOT, capture_output=True, text=True, check=True
    ).stdout.split("\0")
    over = []
    for name in filter(SOURCES.search, tracked):
        lines = (REPO_ROOT / name).read_text(encoding="utf-8").splitlines()
        for syntax in ("rustdoc", ".rs") if name.endswith(".rs") else ("#",):
            over += [
                f"{name}:{line} {syntax} {words} words > {LIMIT[syntax]}"
                for line, words in comment_runs(lines, COMMENT[syntax])
                if words > LIMIT[syntax]
            ]
    assert not over, f"{len(over)} runs over the limit:\n" + "\n".join(over)


def test_rustdoc_and_plain_comments_are_separate_runs() -> None:
    lines = ["/// one two", "// three four five", "//// six seven", "/// eight"]
    assert comment_runs(lines, COMMENT["rustdoc"]) == [(1, 2), (4, 1)]
    assert comment_runs(lines, COMMENT[".rs"]) == [(2, 5)]
