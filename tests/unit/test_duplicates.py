"""
Guards for the duplicate machinery in `corpus/measure.py`.

Two of the four constants in `corpus/REPORT.md` (the similarity threshold and the
min-block-size conjunction) are read off `duplicate_stats()`. Each expected value below is
hand-computed from the block literals, never recomputed the way the code computes it.

Run: make test
"""

from __future__ import annotations

import measure
import pytest


def block(text: str, *, lines: int = 1, path: str = "a.py", start: int = 1) -> measure.ProseBlock:
    return measure.ProseBlock("comment", path, start, start + lines - 1, text, text)


# 8 words, so it clears the decided 8-word half of the cutoff on its own.
EIGHT_WORDS: str = "alpha beta gamma delta epsilon zeta eta theta"


class TestExactGrouping:
    """Exact-duplicate grouping is the uncapped, precise half of the pass."""

    def test_three_identical_blocks_form_one_group_of_three_pairs(self) -> None:
        stats = measure.duplicate_stats([block(EIGHT_WORDS, path=f"f{i}.py") for i in range(3)])
        assert stats.exact_groups == 1
        assert stats.exact_pairs == 3

    def test_distinct_texts_produce_no_exact_group(self) -> None:
        stats = measure.duplicate_stats([block("alpha beta gamma"), block("delta epsilon zeta")])
        assert stats.exact_groups == 0
        assert stats.exact_pairs == 0

    def test_exact_pairs_are_bucketed_by_the_duplicated_block_size(self) -> None:
        """REPORT.md's "one-line blocks are where the noise lives" table is this dict."""
        stats = measure.duplicate_stats([block(EIGHT_WORDS, lines=2, path=f"f{i}.py") for i in range(2)])
        assert stats.exact_pairs_by_size == {2: 1}


class TestCandidateGeneration:
    """Near-duplicate candidates come from the inverted shingle index."""

    def test_blocks_sharing_a_shingle_become_a_candidate_pair(self) -> None:
        stats = measure.duplicate_stats([block("alpha beta gamma delta"), block("alpha beta gamma epsilon")])
        assert stats.candidate_pairs == 1

    def test_blocks_sharing_no_shingle_are_never_paired(self) -> None:
        stats = measure.duplicate_stats([block("alpha beta gamma"), block("delta epsilon zeta")])
        assert stats.candidate_pairs == 0


class TestJaccard:
    """The similarity metric the 0.75 decision is stated in."""

    def test_jaccard_on_a_hand_computed_pair(self) -> None:
        """
        A = {(alpha,beta,gamma), (beta,gamma,delta)}
        B = {(alpha,beta,gamma), (beta,gamma,epsilon)}
        intersection 1, union 3 -> 1/3.
        """
        a = measure.shingles("alpha beta gamma delta")
        b = measure.shingles("alpha beta gamma epsilon")
        assert measure.jaccard(a, b) == pytest.approx(1 / 3)

    def test_identical_texts_score_exactly_one(self) -> None:
        """An exact copy must be 1.0, or no threshold in the grid means what it says."""
        a = measure.shingles(EIGHT_WORDS)
        assert measure.jaccard(a, a) == pytest.approx(1.0)

    def test_empty_side_scores_zero_rather_than_dividing_by_zero(self) -> None:
        assert measure.jaccard(frozenset(), measure.shingles(EIGHT_WORDS)) == 0.0


class TestConjunctionCutoff:
    """The decided min-block-size: >= 2 physical lines AND >= 8 normalised words."""

    def test_pair_meeting_both_halves_is_counted(self) -> None:
        stats = measure.duplicate_stats([block(EIGHT_WORDS, lines=2, path=f"f{i}.py") for i in range(2)])
        assert stats.conjunction[(2, 8, 1.0)] == 1

    def test_one_line_pair_is_excluded_however_many_words(self) -> None:
        """The line half must bite: 8 words on ONE line is the copy-paste noise class."""
        stats = measure.duplicate_stats([block(EIGHT_WORDS, lines=1, path=f"f{i}.py") for i in range(2)])
        assert stats.conjunction[(2, 8, 1.0)] == 0
        assert stats.conjunction[(1, 1, 1.0)] == 1

    def test_short_pair_is_excluded_however_many_lines(self) -> None:
        """The word half must bite: this is the `Init API instance.` class, 3 words / 3 lines."""
        stats = measure.duplicate_stats([block("init api instance", lines=3, path=f"f{i}.py") for i in range(2)])
        assert stats.conjunction[(2, 8, 1.0)] == 0
        assert stats.conjunction[(1, 1, 1.0)] == 1


class TestDocumentFrequencyCapDoesNotHideDuplicates:
    """
    41 identical blocks overflow the cap of 40 in every shingle bucket; exact groups must still
    reach the tables, or the most-duplicated content vanishes.
    """

    def test_forty_one_identical_blocks_reach_the_threshold_tables(self) -> None:
        """C(41,2) = 820 pairs."""
        blocks = [block(EIGHT_WORDS, lines=2, path=f"f{i}.py") for i in range(41)]
        stats = measure.duplicate_stats(blocks)
        assert stats.exact_pairs == 820
        assert stats.conjunction[(2, 8, 1.0)] == 820
        assert stats.conjunction[(2, 8, 0.75)] == 820

    def test_capped_buckets_and_their_block_mass_are_reported(self) -> None:
        """Whatever the cap still drops has to be visible next to the tables."""
        blocks = [block(EIGHT_WORDS, lines=2, path=f"f{i}.py") for i in range(41)]
        stats = measure.duplicate_stats(blocks)
        assert stats.capped_shingles > 0
        assert stats.capped_blocks == 41

    def test_exact_pairs_are_not_double_counted_when_under_the_cap(self) -> None:
        """Two identical blocks are ONE pair, not two: the analytic and index paths must not overlap."""
        stats = measure.duplicate_stats([block(EIGHT_WORDS, lines=2, path=f"f{i}.py") for i in range(2)])
        assert stats.exact_pairs == 1
        assert stats.conjunction[(2, 8, 1.0)] == 1
        assert stats.jaccard_grid[(2, 1.0)] == 1


class TestDifflibSampleIsUniform:
    """The metric-agreement sample must not be a lexicographic prefix."""

    def test_the_sample_spans_the_whole_sorted_pair_list(self) -> None:
        """
        3 groups of 40 blocks (group = index % 3), each on the cap: 3 * C(40,2) = 2340 pairs, above
        DIFFLIB_SAMPLE = 2000. Group 2 (indices 2, 5, ... 119) gives the largest left, 116; a prefix
        sample cannot reach it.
        """
        blocks = [
            block(f"phrase{i % 3} alpha beta gamma tail {i}", lines=2, path=f"{i:03d}_mod.py") for i in range(120)
        ]
        stats = measure.duplicate_stats(blocks)
        assert stats.candidate_pairs == 2340
        assert stats.difflib_sampled == measure.DIFFLIB_SAMPLE
        assert stats.sampled_max_left == 116


# Differ in the last word only: J = 7/9, strictly between the 0.75 cutoff and 1.0.
NEAR_A: str = "alpha beta gamma delta epsilon zeta eta theta iota kappa"
NEAR_B: str = "alpha beta gamma delta epsilon zeta eta theta iota lambda"

# Different texts with identical shingle sets (J = 1.0): the only way a short block scores high,
# since one changed word in 5 costs too many shingles.
SHORT_A: str = "alpha beta gamma alpha beta gamma"
SHORT_B: str = "alpha beta gamma alpha beta"


class TestNearDuplicateConjunction:
    """
    The conjunction on the near-duplicate path; identical blocks elsewhere take the exact path.

    `exact_groups == 0` in each test proves the pair went through the near-duplicate loop.
    """

    def test_the_pair_really_is_a_near_duplicate(self) -> None:
        """Guard the guard: equal fixtures would silently move the tests below to the exact path."""
        assert NEAR_A != NEAR_B
        score = measure.jaccard(measure.shingles(NEAR_A), measure.shingles(NEAR_B))
        assert score == pytest.approx(7 / 9)
        assert measure.CALIBRATION_THRESHOLD < score < 1.0
        assert SHORT_A != SHORT_B
        assert measure.jaccard(measure.shingles(SHORT_A), measure.shingles(SHORT_B)) == pytest.approx(1.0)

    def test_near_duplicate_meeting_both_halves_is_counted(self) -> None:
        stats = measure.duplicate_stats([block(NEAR_A, lines=2, path="a.py"), block(NEAR_B, lines=2, path="b.py")])
        assert stats.exact_groups == 0
        assert stats.conjunction[(2, 8, 0.75)] == 1

    def test_near_duplicate_on_one_line_is_excluded_despite_having_the_words(self) -> None:
        """The word half passes, the line half fails: only `and`, not `or`, rejects it."""
        stats = measure.duplicate_stats([block(NEAR_A, lines=1, path="a.py"), block(NEAR_B, lines=1, path="b.py")])
        assert stats.exact_groups == 0
        assert stats.conjunction[(2, 8, 0.75)] == 0
        assert stats.conjunction[(1, 1, 0.75)] == 1

    def test_near_duplicate_that_is_too_short_is_excluded_despite_having_the_lines(self) -> None:
        """The mirror case: the line half passes, the word half fails."""
        stats = measure.duplicate_stats([block(SHORT_A, lines=3, path="a.py"), block(SHORT_B, lines=3, path="b.py")])
        assert stats.exact_groups == 0
        assert stats.conjunction[(2, 8, 0.75)] == 0
        assert stats.conjunction[(1, 1, 0.75)] == 1

    def test_near_duplicate_below_the_threshold_is_not_counted_at_all(self) -> None:
        """The near-duplicate loop must read the threshold too, not only the size cutoffs."""
        stats = measure.duplicate_stats([block(NEAR_A, lines=2, path="a.py"), block(NEAR_B, lines=2, path="b.py")])
        assert stats.conjunction[(2, 8, 0.75)] == 1
        assert stats.conjunction[(2, 8, 0.9)] == 0
