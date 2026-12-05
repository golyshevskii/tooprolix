"""
Holds the repository's own non-Python comments to the `TPX001` default of 150 words.

tooprolix parses only Python, so its Rust, TOML, YAML, shell and Makefile comments are checked here.

Run: make test
"""

from __future__ import annotations

import re
import subprocess
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
LIMIT = 150
COMMENT = {".rs": re.compile(r"^\s*//[/!]?(.*)"), "#": re.compile(r"^\s*@?#(?!!)(.*)")}
# shortcut: line prefixes only; `/* */` and `#!` comments are missed and `//` inside a raw string
# counts. None exist in the repository today; parse per language if one appears.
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


def test_comment_runs_glue_across_blank_lines_and_stop_at_code() -> None:
    lines = ["# one_two", "", "# three", "x = 1", "# four"]
    assert comment_runs(lines, COMMENT["#"]) == [(1, 3), (5, 1)]


def test_own_comments_stay_within_the_limit() -> None:
    tracked = subprocess.run(
        ["git", "ls-files", "-z"], cwd=REPO_ROOT, capture_output=True, text=True, check=True
    ).stdout.split("\0")
    over = []
    for name in filter(SOURCES.search, tracked):
        comment = COMMENT[".rs" if name.endswith(".rs") else "#"]
        lines = (REPO_ROOT / name).read_text(encoding="utf-8").splitlines()
        over += [f"{name}:{line} {words} words" for line, words in comment_runs(lines, comment) if words > LIMIT]
    assert not over, f"{len(over)} comment runs over {LIMIT} words:\n" + "\n".join(over)
