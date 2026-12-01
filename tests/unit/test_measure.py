"""
Hand-counted regression tests for `corpus/measure.py`.

Every expected number was counted by eye on `corpus/fixtures/sample.py` (19 lines) before
`measure.py` computed anything: the fixture is the oracle. Downstream constants are read off this
script's output, so these pin where a prose counter is easiest to get wrong: module and class
docstrings are prose, a trailing comment is not a block, and the prose-share denominator is all
physical lines.

The fixture is excluded from ruff/ty: its byte layout is test data, and `ruff format` once changed
its line count.
"""

from __future__ import annotations

import logging
import re
import sys
import tomllib
from pathlib import Path

import measure
import pytest

FIXTURE: Path = Path(__file__).parents[2] / "corpus" / "fixtures" / "sample.py"
#: The only oracle that tells the interpreters apart (PEP 701).
FSTRING_FIXTURE: Path = Path(__file__).parents[2] / "corpus" / "fixtures" / "fstring_identifiers.py"
PYPROJECT: Path = Path(__file__).parents[2] / "pyproject.toml"
CI_WORKFLOW: Path = Path(__file__).parents[2] / ".github" / "workflows" / "ci.yml"

# --- hand counts on corpus/fixtures/sample.py ------------------------------------------
# docstrings: lines 1-4 (module), 12 (class), 15-17 (method)
EXPECTED_DOCSTRING_SIZES: list[int] = [1, 3, 4]
# comment blocks: lines 6-7 glue into one 2-line block; line 18 is a 1-line block
EXPECTED_COMMENT_BLOCK_SIZES: list[int] = [1, 2]
EXPECTED_TRAILING_COMMENTS: int = 1  # line 19: `# trailing comment, not a block`
EXPECTED_PROSE_LINES: int = 11  # 4 + 1 + 3 docstring lines, 2 + 1 comment lines
EXPECTED_BLANK_LINES: int = 4  # lines 5, 9, 10, 13 — 2 and 16 are blank INSIDE docstrings
EXPECTED_CODE_LINES: int = 4  # lines 8, 11, 14, 19
EXPECTED_TOTAL_LINES: int = 19
EXPECTED_BLOCK_COUNT: int = 5  # 3 docstrings + 2 comment blocks


def test_the_corpus_floor_stays_above_the_floor_the_distribution_promises() -> None:
    """
    `requires-python` and `MIN_INTERPRETER` are separate contracts and must not be collapsed.

    `requires-python` is the installer floor (the wheel carries no Python); `MIN_INTERPRETER` is this
    script's measured floor (PEP 701). The exact `>=3.11` spelling is pinned so the parse below is total.
    """
    declared: str = tomllib.loads(PYPROJECT.read_text(encoding="utf-8"))["project"]["requires-python"]

    assert declared == ">=3.11"
    distribution_floor: tuple[int, ...] = tuple(int(part) for part in declared.removeprefix(">=").split("."))
    assert distribution_floor < measure.MIN_INTERPRETER


def test_ci_runs_above_the_corpus_floor_so_the_open_upper_bound_is_exercised() -> None:
    """
    CI must run strictly above the corpus floor, so the open upper bound is exercised.

    Every `python-version:` must route through `${{ env.PYTHON_VERSION }}`, declared exactly once, so a
    job-level pin cannot run on the floor unnoticed. `build-artifacts.yml` pins the distribution floor
    on purpose and is not covered.
    """
    text: str = CI_WORKFLOW.read_text(encoding="utf-8")

    # Quote-agnostic: YAML accepts "3.12", '3.12' and bare 3.12 alike.
    pattern = r"""^\s*PYTHON_VERSION:\s*["']?([^"'\s#]+)["']?\s*(?:#.*)?$"""
    declared: list[str] = re.findall(pattern, text, re.MULTILINE)
    assert len(declared) == 1, f"ci.yml must declare PYTHON_VERSION exactly once, found {declared}"

    literal: list[str] = [
        value
        for value in re.findall(r"^\s*python-version:\s*(.+?)\s*$", text, re.MULTILINE)
        if value != "${{ env.PYTHON_VERSION }}"
    ]
    assert literal == [], f"ci.yml pins python-version outside PYTHON_VERSION: {literal}"

    ci_interpreter: tuple[int, ...] = tuple(int(part) for part in declared[0].split("."))
    assert ci_interpreter > measure.MIN_INTERPRETER


def test_the_corpus_tool_refuses_an_interpreter_below_its_own_floor(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture, tmp_path: Path
) -> None:
    """
    On 3.11 the script must REFUSE before measuring, and say which floor it wants.

    The message is asserted because every early failure in `main` returns 2. The lock is absent, so a
    run past the guard would report `cannot read` instead.
    """
    monkeypatch.setattr(sys, "version_info", (3, 11, 9, "final", 0))

    with caplog.at_level(logging.ERROR, logger="measure"):
        code = measure.main(["--lock", str(tmp_path / "corpus.lock")])

    assert code == 2
    assert "need CPython >= 3.12, got 3.11" in caplog.text


def test_identifiers_interpolated_in_an_fstring_are_seen_by_the_restatement_probe() -> None:
    """
    The PEP 701 difference itself, designed to go red on 3.11.

    Before 3.12 an f-string is one STRING token, so `counter` and `limit` inside it are invisible; no
    other test here differs between interpreters. The block on line 5 is the one hit, targeting the
    f-string on line 6.
    """
    stats: measure.FileStats = measure.measure_file(FSTRING_FIXTURE)

    assert [hit.line for hit in stats.restatement_hits] == [5]
    assert stats.restatement_hits[0].code_line == 'message = f"{counter} of {limit}"'


def test_no_corpus_number_can_be_born_below_the_floor(monkeypatch: pytest.MonkeyPatch) -> None:
    """One guard on `measure_file`, where every corpus number is born, so every consumer inherits it."""
    monkeypatch.setattr(sys, "version_info", (3, 11, 9, "final", 0))

    with pytest.raises(RuntimeError, match=r"3\.12"):
        measure.measure_file(FSTRING_FIXTURE)


@pytest.fixture
def stats() -> measure.FileStats:
    """Measure the hand-counted fixture once per test."""
    return measure.measure_file(FIXTURE)


def test_docstring_sizes_include_module_and_class_docstrings(stats: measure.FileStats) -> None:
    """Module (4 lines), class (1) and method (3) docstrings must all be counted."""
    assert sorted(stats.docstring_sizes) == EXPECTED_DOCSTRING_SIZES


def test_comment_blocks_glue_runs_and_exclude_trailing_comments(stats: measure.FileStats) -> None:
    """Adjacent own-line comments form one block; a comment beside code is not a block."""
    assert sorted(stats.comment_block_sizes) == EXPECTED_COMMENT_BLOCK_SIZES
    assert stats.trailing_comments == EXPECTED_TRAILING_COMMENTS


def test_line_buckets_partition_the_file_exactly(stats: measure.FileStats) -> None:
    """Prose + blank + code must equal every physical line: the denominator of every REPORT.md ratio."""
    assert stats.prose_lines == EXPECTED_PROSE_LINES
    assert stats.blank_lines == EXPECTED_BLANK_LINES
    assert stats.code_lines == EXPECTED_CODE_LINES
    assert stats.total_lines == EXPECTED_TOTAL_LINES
    assert stats.prose_lines + stats.blank_lines + stats.code_lines == EXPECTED_TOTAL_LINES


def test_prose_share_uses_all_physical_lines_as_denominator(stats: measure.FileStats) -> None:
    """`prose_share` is 11/19, not 11/15: the denominator that reproduces the issue's published figures."""
    assert stats.prose_share == pytest.approx(11 / 19)
    assert stats.prose_share_nonblank == pytest.approx(11 / 15)


def test_blocks_are_sorted_by_position_and_normalised(stats: measure.FileStats) -> None:
    """Block order is a sorted function of position (AC4), and text is normalised."""
    assert [b.start_line for b in stats.blocks] == sorted(b.start_line for b in stats.blocks)
    assert len(stats.blocks) == EXPECTED_BLOCK_COUNT

    module_doc: measure.ProseBlock = stats.blocks[0]
    assert module_doc.kind == "docstring"
    assert module_doc.size_lines == 4
    # lowercased, whitespace collapsed, quotes and punctuation gone
    assert module_doc.normalised == "module docstring line one line three still the module docstring"
    assert module_doc.size_words == 10


@pytest.mark.parametrize(
    "series,percent,expected",
    [
        # Nearest-rank: p90 of 1..10 is 9, not 10 and not numpy's interpolated 9.1.
        ([1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 50, 5),
        ([1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 90, 9),
        ([1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 99, 10),
        ([7], 90, 7),
        ([], 90, 0),
    ],
)
def test_percentile_uses_nearest_rank(series: list[int], percent: int, expected: int) -> None:
    assert measure.percentile(series, percent) == expected


@pytest.mark.parametrize(
    "raw,expected",
    [
        # Commented-out code: ruff ERA001's territory, so false positives for detector 2.
        (" print(df, file_path)", True),
        (" return filtered_defs", True),
        (" x = 1", True),
        (" if lock:", True),
        # A bare attribute access is a disabled statement, not prose.
        (" config.retry_limit", True),
        (" lock.acquired", True),
        # Prose that fails to parse: exercises only the SyntaxError path.
        (" increment counter", False),
        (" release lock", False),
        (" sorted, not set: compared across processes", False),
        ("", False),
        # Prose that parses: guards the exemption branch.
        (" counter", False),
        (" TODO", False),
        (" 42", False),
        # An operator-joined phrase parses as an expression but is prose.
        (" source / destination", False),
        (" first - second", False),
        (" width * height", False),
        # Prose containing a bracket: catches a `"(" in body -> True` loosening, which would move
        # the no-ship verdict in `tests/unit/test_restatement_verdict.py`.
        (" release the lock (the caller owns it)", False),
        (" retry up to MAX_RETRIES (see the table above)", False),
        (" the rows [and their headers] are copied verbatim", False),
        # A parenthesised name parses but is still a phrase: reaches the exemption branch.
        (" (deprecated)", False),
    ],
)
def test_looks_like_code_separates_commented_out_code_from_prose(raw: str, expected: bool) -> None:
    """Disabled statements must be told apart from prose that merely parses."""
    assert measure.looks_like_code(raw) is expected
