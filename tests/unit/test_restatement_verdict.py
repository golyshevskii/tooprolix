"""
The evidence behind the no-ship verdict on detector 2 (code restatement).

Both mandatory fixtures pass, yet the setting that passes them fires 117 times on a repository every
shipped detector must be silent on. The positive fixture sits exactly on the shipped threshold and
minimum token count, so tightening, the only way 117 falls, loses it.

These tests pin the fixture verdicts, both constants, the stemmer and the `looks_like_code` middle
case, i.e. every knob known to move the count. They do not pin the 117 itself, which needs the
git-ignored `corpus/checkouts/`; `make corpus.measure` reproduces it (restate=137, commented=20, see
`corpus/REPORT.md`).

Run: make test
"""

from __future__ import annotations

from pathlib import Path

import measure
import pytest

# The issue's ToDo 3 positive fixture.
POSITIVE = "# increment counter\ncounter += 1\n"

# The issue's red-team fixture: a comment quoting the identifiers it argues against.
RED_TEAM = "def key(payload):\n    # sorted, not set: сравнивается между процессами\n    return sorted(set(payload))\n"

# English twin: tells whether the skip comes from the score or from the Cyrillic.
RED_TEAM_ENGLISH = (
    "def key(payload):\n    # sorted, not set: compared across processes\n    return sorted(set(payload))\n"
)

# Out of scope: a Russian restatement cannot overlap English identifiers.
RUSSIAN = "# увеличиваем счётчик\ncounter += 1\n"

# `ERA001`'s territory, out of scope; 420 of pydantic's 514 candidates are this class.
COMMENTED_OUT_CODE = "# print(df, file_path)\nprint(df, file_path)\n"

# A prose restatement with a parenthesis: where a shape-based code filter goes wrong.
PROSE_WITH_PARENTHESES = "# release the lock (see above)\nlock.release()\n"


def hits(tmp_path: Path, source: str) -> list[measure.RestatementHit]:
    path = tmp_path / "fixture.py"
    path.write_text(source, encoding="utf-8")
    return measure.measure_file(path, rel_path="fixture.py").restatement_hits


def test_the_verdict_rests_on_these_exact_constants() -> None:
    """No fixture pins these, yet lowering either moves the 117."""
    assert measure.RESTATEMENT_OVERLAP == 0.5
    assert measure.RESTATEMENT_MIN_TOKENS == 2


@pytest.mark.parametrize(
    ("word", "stem"),
    [
        ("sorted", "sort"),
        ("compared", "compar"),
        ("processes", "process"),
        ("across", "acros"),
        ("counter", "counter"),
        ("increment", "increment"),
    ],
)
def test_the_stemmer_is_part_of_the_setting_the_count_was_measured_at(word: str, stem: str) -> None:
    """
    No fixture reaches the stemmer, yet an identity `_stem` moves 117 to 100. `across -> acros` is
    the crude strip a real stemmer would not do.
    """
    assert measure._stem(word) == stem


def test_the_positive_fixture_is_flagged(tmp_path: Path) -> None:
    found = hits(tmp_path, POSITIVE)

    assert len(found) == 1
    assert found[0].code_line == "counter += 1"
    assert found[0].code_like is False


def test_the_positive_fixture_scores_exactly_the_shipped_threshold(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Raising the threshold by any amount loses it: 1 of 2 tokens, `increment` is absent."""
    monkeypatch.setattr(measure, "RESTATEMENT_OVERLAP", 0.51)

    assert hits(tmp_path, POSITIVE) == []


def test_the_positive_fixture_carries_exactly_the_minimum_token_count(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(measure, "RESTATEMENT_MIN_TOKENS", 3)

    assert hits(tmp_path, POSITIVE) == []


@pytest.mark.parametrize("source", [RED_TEAM, RED_TEAM_ENGLISH], ids=["cyrillic", "english"])
def test_the_red_team_fixture_is_skipped(tmp_path: Path, source: str) -> None:
    """Both spellings skip, so the metric did it, not a non-ASCII bail-out."""
    assert hits(tmp_path, source) == []


@pytest.mark.parametrize(
    ("source", "threshold"),
    [(RED_TEAM, 0.4), (RED_TEAM_ENGLISH, 0.4), (RUSSIAN, 0.0)],
    ids=["cyrillic", "english", "russian-blindness"],
)
def test_every_skipped_fixture_is_reachable_at_its_own_score(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, source: str, threshold: float
) -> None:
    """Each `== []` above would also pass for a probe that extracts nothing."""
    monkeypatch.setattr(measure, "RESTATEMENT_OVERLAP", threshold)

    assert len(hits(tmp_path, source)) == 1


def test_the_red_team_score_is_bracketed_below_the_threshold(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """
    Dividing by the comment's tokens scores 0.40; by the code's, 0.50. Present at 0.40 and absent at
    0.41 tells them apart.
    """
    monkeypatch.setattr(measure, "RESTATEMENT_OVERLAP", 0.41)

    assert hits(tmp_path, RED_TEAM_ENGLISH) == []


def test_the_russian_restatement_is_invisible(tmp_path: Path) -> None:
    assert hits(tmp_path, RUSSIAN) == []


def test_commented_out_code_is_flagged_and_carries_its_own_marker(tmp_path: Path) -> None:
    """A disabled statement scores 1.0; only the parse in `looks_like_code` separates it."""
    found = hits(tmp_path, COMMENTED_OUT_CODE)

    assert len(found) == 1
    assert found[0].code_like is True


def test_a_prose_restatement_carrying_parentheses_stays_in_the_117(tmp_path: Path) -> None:
    """
    The middle case for `looks_like_code`: loosening it to `or "(" in raw` moves 117 to 111 while
    both extreme fixtures stay green.
    """
    found = hits(tmp_path, PROSE_WITH_PARENTHESES)

    assert len(found) == 1
    assert found[0].code_like is False
