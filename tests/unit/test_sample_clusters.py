"""
Guards for `corpus/sample_clusters.py`, the sampling rule.

Precision over the annotated sample is worth only as much as how it is drawn. Three ways to draw it
wrong, one test group each:

  1. **Exact clusters.** Identical text says nothing about the 0.75 near threshold, so the default
     is near only. The exact population is reachable by name (`TestTheExactPopulationIsReachable`),
     and an unknown population is fatal.
  2. **A global prefix over `(repo, path, line)`** never leaves `OpenHands`; sampling is round-robin.
  3. **A sample that depends on input order can be tuned.** Order must be a function of the addresses.

Fixtures differ only in `weakest.similarity`, and repository names sort one entirely before the other.
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

import pytest
import sample_clusters


def finding(path: str, line: int, similarity: float, *, code: str = "TPX003") -> dict[str, Any]:
    """One JSON finding as `--format json` renders it, trimmed to the fields the sampler reads."""
    locations = [
        {"path": path, "line": line, "end_line": line + 3, "prose_kind": "docstring"},
        {"path": path, "line": line + 100, "end_line": line + 103, "prose_kind": "docstring"},
    ]
    return {
        "code": code,
        "path": path,
        "line": line,
        "end_line": line + 3,
        "prose_kind": "docstring",
        "message": f"{path}:{line}: {code}",
        "locations": locations,
        "weakest": {"first": locations[0], "second": locations[1], "similarity": similarity},
    }


class TestNearOnly:
    """Only clusters carrying a demonstrably inexact edge belong in the blocking number."""

    def test_a_cluster_whose_weakest_edge_is_exact_is_not_sampled(self) -> None:
        report = {"findings": [finding("a.py", 1, 1.0)]}
        assert sample_clusters.tpx003_clusters("repo", report) == []

    def test_a_cluster_with_an_inexact_edge_is_sampled(self) -> None:
        report = {"findings": [finding("a.py", 1, 0.871)]}
        sampled = sample_clusters.tpx003_clusters("repo", report)
        assert [cluster.weakest for cluster in sampled] == [0.871]

    def test_volume_findings_never_enter_the_pool(self) -> None:
        """`TPX001`/`TPX002` carry no `weakest` at all; a sampler that assumed one would crash."""
        report = {
            "findings": [
                {"code": "TPX002", "path": "a.py", "line": 1, "end_line": 4, "message": "long"},
                finding("b.py", 7, 0.9),
            ]
        }
        sampled = sample_clusters.tpx003_clusters("repo", report)
        assert [cluster.path for cluster in sampled] == ["b.py"]


class TestRoundRobin:
    """Coverage of the corpus, not of whichever repository sorts first."""

    def test_every_repository_is_represented_even_when_one_sorts_entirely_first(self) -> None:
        """A global `(repo, path, line)` prefix of size 2 would return two `AAA` clusters only."""
        pools = {
            "AAA": sample_clusters.tpx003_clusters("AAA", {"findings": [finding("a.py", i, 0.8) for i in (1, 2, 3)]}),
            "zzz": sample_clusters.tpx003_clusters("zzz", {"findings": [finding("z.py", i, 0.8) for i in (1, 2, 3)]}),
        }
        sampled = sample_clusters.round_robin(pools, per_repo=1, minimum=0)
        assert sorted(cluster.repo for cluster in sampled) == ["AAA", "zzz"]

    def test_a_repository_with_fewer_clusters_than_asked_contributes_all_it_has(self) -> None:
        pools = {
            "small": sample_clusters.tpx003_clusters("small", {"findings": [finding("a.py", 1, 0.8)]}),
            "large": sample_clusters.tpx003_clusters(
                "large", {"findings": [finding("b.py", i, 0.8) for i in (1, 2, 3, 4, 5)]}
            ),
        }
        sampled = sample_clusters.round_robin(pools, per_repo=4, minimum=0)
        assert len([c for c in sampled if c.repo == "small"]) == 1
        assert len([c for c in sampled if c.repo == "large"]) == 4


class TestDeterminism:
    """The sample must be a function of the addresses, never of the order they arrived in."""

    @pytest.mark.parametrize("lines", [(1, 2, 3), (3, 1, 2), (2, 3, 1)])
    def test_the_first_two_clusters_are_the_same_whatever_order_the_input_is_in(self, lines: tuple[int, ...]) -> None:
        report = {"findings": [finding("a.py", line, 0.8) for line in lines]}
        sampled = sample_clusters.round_robin(
            {"repo": sample_clusters.tpx003_clusters("repo", report)}, per_repo=2, minimum=0
        )
        assert [cluster.line for cluster in sampled] == [1, 2]

    @pytest.mark.parametrize("arrival", [("z.py", "a.py"), ("a.py", "z.py")], ids=["reversed", "in-order"])
    def test_two_clusters_on_the_same_line_of_different_files_are_ordered_by_path(
        self, arrival: tuple[str, str]
    ) -> None:
        """
        The PATH half of the ordering key (claim 3); every other fixture uses a single file.

        Only the reversed arrival can fail: a stable sort on an equal key keeps the input order.
        """
        report = {"findings": [finding(path, 5, 0.8) for path in arrival]}

        sampled = sample_clusters.tpx003_clusters("repo", report)

        assert [cluster.path for cluster in sampled] == ["a.py", "z.py"]


class TestASeededDraw:
    """
    From round 6 a pre-registered seed shuffles each repository's pool before the round-robin, so a
    large repository is not represented by the directory that sorts first.
    """

    @staticmethod
    def pools(*repos: str) -> dict[str, list[sample_clusters.Cluster]]:
        return {
            repo: sample_clusters.tpx003_clusters(
                repo, {"findings": [finding(f"{repo}.py", line, 0.8) for line in range(1, 51)]}
            )
            for repo in repos
        }

    def test_a_seed_draws_past_the_first_addresses(self) -> None:
        sampled = sample_clusters.round_robin(self.pools("repo"), per_repo=5, minimum=0, seed=20261212)
        assert [cluster.line for cluster in sampled] != [1, 2, 3, 4, 5]

    def test_the_seed_decides_the_draw(self) -> None:
        one, two = (
            sample_clusters.round_robin(self.pools("repo"), per_repo=5, minimum=0, seed=seed) for seed in (1, 2)
        )
        assert one != two

    def test_a_repository_draws_the_same_clusters_whatever_other_repositories_exist(self) -> None:
        alone = sample_clusters.round_robin(self.pools("repo"), per_repo=5, minimum=0, seed=7)
        beside = sample_clusters.round_robin(self.pools("other", "repo"), per_repo=5, minimum=0, seed=7)
        assert [cluster for cluster in beside if cluster.repo == "repo"] == alone

    def test_a_seeded_draw_is_a_function_of_the_addresses_not_of_their_arrival(self) -> None:
        findings = [finding("a.py", line, 0.8) for line in range(1, 51)]
        drawn = [
            sample_clusters.round_robin(
                {"repo": sample_clusters.tpx003_clusters("repo", {"findings": order})}, per_repo=5, minimum=0, seed=3
            )
            for order in (findings, findings[::-1])
        ]
        assert drawn[0] == drawn[1]

    def test_the_entry_point_draws_what_the_seeded_function_draws(
        self, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
    ) -> None:
        """A reviewer re-drawing a registered round from the command line gets the same clusters."""
        runs = tmp_path / "runs"
        runs.mkdir()
        report = {"schema_version": "1", "complete": True, "skipped": [], "excluded": [], "findings": []}
        report["findings"] = [finding("repo.py", line, 0.8) for line in range(1, 51)]
        (runs / "repo.json").write_text(json.dumps(report), encoding="utf-8")
        (tmp_path / "repo.py").write_text("x = 1\n" * 160, encoding="utf-8")
        monkeypatch.setenv("CORPUS_ROOT", str(tmp_path))
        expected = sample_clusters.round_robin(
            sample_clusters.load_runs(runs), per_repo=5, minimum=0, limit=5, seed=20261212
        )

        status = sample_clusters.main(["--runs", str(runs), "--per-repo", "5", "--limit", "5", "--seed", "20261212"])

        assert status == 0
        printed = [line for line in capsys.readouterr().out.splitlines() if line.startswith("`repo.py:")]
        assert printed[::2] == [f"`repo.py:{cluster.line}-{cluster.line + 3}`" for cluster in expected]


class TestTheSampleHasAFloor:
    """AC1 requires at least 20 findings; the tool must have a red path when it cannot reach it."""

    def test_a_sample_below_the_floor_is_fatal(self) -> None:
        """Pools smaller than `--per-repo` would otherwise shrink the sample silently below AC1's 20."""
        pools = {"one": sample_clusters.tpx003_clusters("one", {"findings": [finding("a.py", 1, 0.8)]})}
        with pytest.raises(sample_clusters.SampleTooSmall, match="1"):
            sample_clusters.round_robin(pools, per_repo=4, minimum=20)

    def test_a_sample_at_the_floor_passes(self) -> None:
        pools = {
            f"repo{index}": sample_clusters.tpx003_clusters(
                f"repo{index}", {"findings": [finding("a.py", line, 0.8) for line in range(1, 6)]}
            )
            for index in range(4)
        }
        assert len(sample_clusters.round_robin(pools, per_repo=5, minimum=20)) == 20


class TestTheExactPopulationIsReachable:
    """
    AC8 of `close-anti-fp-gate-with-public-reference`: the gate's population includes exact clusters,
    the majority of what a user sees. Near stays the default.
    """

    def test_the_exact_population_selects_only_clusters_whose_weakest_edge_is_one(self) -> None:
        report = {"findings": [finding("a.py", 1, 1.0), finding("b.py", 2, 0.8)]}

        sampled = sample_clusters.tpx003_clusters("repo", report, population="exact")

        assert [cluster.path for cluster in sampled] == ["a.py"]

    def test_the_combined_population_selects_both_kinds(self) -> None:
        report = {"findings": [finding("a.py", 1, 1.0), finding("b.py", 2, 0.8)]}

        sampled = sample_clusters.tpx003_clusters("repo", report, population="all")

        assert [(cluster.path, cluster.is_exact) for cluster in sampled] == [("a.py", True), ("b.py", False)]

    def test_an_unknown_population_is_fatal_rather_than_silently_near(self) -> None:
        """
        Fails closed: a fallback to near would report a near-only number under an `exact` heading.

        The runtime guard serves untyped callers (`--population`, artifact fields), hence the `ty` suppression.
        """
        with pytest.raises(ValueError, match="sideways"):
            sample_clusters.tpx003_clusters("repo", {"findings": []}, population="sideways")  # ty: ignore[invalid-argument-type]


class TestTheLimitTruncatesAfterInterleaving:
    """
    Truncating each pool before interleaving is the single-repository prefix bug again; truncating the
    interleaved sequence keeps every repository represented.
    """

    def test_the_limit_cuts_the_interleaved_sequence_not_each_pool(self) -> None:
        pools = {
            "AAA": sample_clusters.tpx003_clusters("AAA", {"findings": [finding("a.py", i, 0.8) for i in (1, 2, 3)]}),
            "zzz": sample_clusters.tpx003_clusters("zzz", {"findings": [finding("z.py", i, 0.8) for i in (1, 2, 3)]}),
        }

        sampled = sample_clusters.round_robin(pools, per_repo=3, minimum=0, limit=3)

        assert [(cluster.repo, cluster.line) for cluster in sampled] == [("AAA", 1), ("zzz", 1), ("AAA", 2)]

    def test_a_limit_that_cannot_be_filled_is_fatal(self) -> None:
        """The floor is checked on what came out, not on what was asked for."""
        pools = {"one": sample_clusters.tpx003_clusters("one", {"findings": [finding("a.py", 1, 0.8)]})}

        with pytest.raises(sample_clusters.SampleTooSmall, match="1"):
            sample_clusters.round_robin(pools, per_repo=20, minimum=20, limit=20)


class TestTheEntryPointRefusesRatherThanSampleNothing:
    """
    `main`'s two pre-flight refusals: exit 2 ("could not start"), distinct from `SampleTooSmall`'s exit 1,
    so no empty sample is printed for a human to page past.
    """

    def test_an_unset_corpus_root_exits_two(
        self, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
    ) -> None:
        monkeypatch.delenv("CORPUS_ROOT", raising=False)

        assert sample_clusters.main([]) == 2
        assert "CORPUS_ROOT" in capsys.readouterr().err

    def test_a_runs_directory_holding_no_near_clusters_exits_two(
        self, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
    ) -> None:
        """An empty pool must name `run_all.sh`, not print a zero-cluster sample."""
        monkeypatch.setenv("CORPUS_ROOT", str(tmp_path))
        empty_runs = tmp_path / "runs"
        empty_runs.mkdir()

        assert sample_clusters.main(["--runs", str(empty_runs)]) == 2
        assert "run_all.sh" in capsys.readouterr().err


class TestAMalformedFindingIsNeverSkipped:
    """
    Guards fail closed: a similarity finding that cannot state its similarity stops the run.

    A skip-on-missing guard once let a renamed `weakest` key shrink the population silently.
    """

    def test_a_tpx003_finding_without_a_weakest_is_fatal_and_names_the_address(self) -> None:
        report = {"findings": [finding("a.py", 7, 0.8)]}
        del report["findings"][0]["weakest"]

        with pytest.raises(sample_clusters.MalformedFinding, match="a.py:7"):
            sample_clusters.tpx003_clusters("repo", report, population="all")

    def test_a_renamed_weakest_key_is_fatal_rather_than_a_smaller_population(self) -> None:
        """The exploit verbatim: the key is present under a new name, so `.get` returns nothing."""
        report = {"findings": [finding("a.py", 1, 0.8), finding("b.py", 2, 0.9)]}
        report["findings"][1]["weakest_v2"] = report["findings"][1].pop("weakest")

        with pytest.raises(sample_clusters.MalformedFinding, match="b.py:2"):
            sample_clusters.tpx003_clusters("repo", report, population="all")

    def test_a_volume_finding_is_still_not_in_the_population(self) -> None:
        """The other direction: `TPX001`/`TPX002` legitimately carry no similarity and are not errors."""
        report = {
            "findings": [
                {"code": "TPX002", "path": "a.py", "line": 1, "end_line": 4, "message": "long"},
                finding("b.py", 7, 0.9),
            ]
        }

        assert [c.path for c in sample_clusters.tpx003_clusters("repo", report, population="all")] == ["b.py"]


@pytest.mark.parametrize("population", sample_clusters.POPULATIONS)
@pytest.mark.parametrize("similarity", ["NaN", float("nan"), float("inf"), -0.25, 1.25, True, "0.8", None])
def test_invalid_similarity_is_rejected_before_population_selection(similarity: Any, population: Any) -> None:
    report = {"findings": [finding("a.py", 7, similarity)]}
    with pytest.raises(sample_clusters.MalformedFinding, match=r"repo:.*a.py:7.*similarity"):
        sample_clusters.tpx003_clusters("repo", report, population)


@pytest.mark.parametrize("population", sample_clusters.POPULATIONS)
@pytest.mark.parametrize(
    "locations",
    [
        [],
        [{}],
        None,
        "bad",
        [None, None],
        [{"path": "a.py", "line": 1, "end_line": 2}] * 2,
        [{"path": "a.py", "line": 0, "end_line": 2}, {"path": "b.py", "line": 1, "end_line": 2}],
        [{"path": "a.py", "line": 3, "end_line": 2}, {"path": "b.py", "line": 1, "end_line": 2}],
        [{"path": "a.py", "line": True, "end_line": 2}, {"path": "b.py", "line": 1, "end_line": 2}],
        [{"path": "", "line": 1, "end_line": 2}, {"path": "b.py", "line": 1, "end_line": 2}],
    ],
)
def test_invalid_members_are_rejected_even_outside_the_selected_population(locations: Any, population: Any) -> None:
    raw = finding("a.py", 7, 1.0)
    raw["locations"] = locations
    with pytest.raises(sample_clusters.MalformedFinding, match=r"repo:.*a.py:7.*locations"):
        sample_clusters.tpx003_clusters("repo", {"findings": [raw]}, population)


@pytest.mark.parametrize("field", ["path", "line", "end_line"])
def test_invalid_finding_address_is_not_coerced(field: str) -> None:
    raw = finding("a.py", 7, 0.8)
    raw[field] = None
    with pytest.raises(sample_clusters.MalformedFinding, match="invalid address"):
        sample_clusters.tpx003_clusters("repo", {"findings": [raw]}, "all")


def test_non_object_finding_is_reported_as_a_malformed_run() -> None:
    with pytest.raises(sample_clusters.MalformedRun, match="repo:.*finding"):
        sample_clusters.tpx003_clusters("repo", {"findings": [None]}, "all")
