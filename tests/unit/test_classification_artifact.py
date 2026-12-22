"""
Guards for `corpus/classification.py`, the AC5 baseline-verification analogue.

The artifact is auditable rather than a self-report only if it is graded against external bytes
(run hashes computed from disk), coverage is exact in both directions (no silently omitted
findings), and there are exactly two classes (`intentional` is an attribute of an FP, and a `TP`
must name its fix).

The guards of `verify` are exercised on holdout round 1, whose runs come from git history (the
`holdout_runs` fixture); the dry run is verified against regenerated runs by `make corpus.verify`.

Run: make test
"""

from __future__ import annotations

import json
import shutil
from collections.abc import Callable
from pathlib import Path
from typing import Any

import bench
import classification
import pytest
import sample_clusters

CORPUS = Path(__file__).resolve().parents[2] / "corpus"
ARTIFACT = CORPUS / "dry_run_classification.json"
HOLDOUT = CORPUS / "holdout_classification.json"
PREREGISTRATION = CORPUS / "preregistration.json"


def profile(name: str = "dry_run") -> classification.Profile:
    return classification.load_preregistration(PREREGISTRATION).profile(name)


def holdout_profile() -> classification.Profile:
    return profile("holdout")


def _artifact_json(path: Path = ARTIFACT) -> dict[str, Any]:
    return json.loads(path.read_text(encoding="utf-8"))


def _holdout_json() -> dict[str, Any]:
    return _artifact_json(HOLDOUT)


def _write(tmp_path: Path, payload: dict[str, Any]) -> Path:
    path = tmp_path / "artifact.json"
    path.write_text(json.dumps(payload), encoding="utf-8")
    return path


def _copy(runs: Path, tmp_path: Path) -> Path:
    copy = tmp_path / "runs"
    shutil.copytree(runs, copy)
    return copy


def _probe(tmp_path: Path, base: str = "holdout", **fields: Any) -> classification.Profile:
    """Return a profile derived from `base` in a temporary pre-registration; `fields` replace its keys."""
    payload = json.loads(PREREGISTRATION.read_text(encoding="utf-8"))
    probe = json.loads(json.dumps(payload["profiles"][base]))
    probe.update(fields)
    payload["profiles"]["probe"] = probe
    path = tmp_path / "preregistration.json"
    path.write_text(json.dumps(payload), encoding="utf-8")
    return classification.load_preregistration(path).profile("probe")


def _unpinned(tmp_path: Path) -> classification.Profile:
    """Return the holdout profile without its hash pins, so the artifact is the authority for run bytes."""
    return _probe(
        tmp_path,
        runs={
            name: {
                "schema_version": run.schema_version,
                "complete": run.complete,
                "skipped": run.skipped,
                "excluded": run.excluded,
                "files_walked": run.files_walked,
            }
            for name, run in holdout_profile().runs.items()
        },
    )


def _rewrite_run(runs: Path, name: str, payload: dict[str, Any], mutate: Callable[[dict[str, Any]], None]) -> None:
    """Mutate one run and re-pin its hash in `payload`, so a later guard, not the hash, has to object."""
    target = runs / f"{name}.json"
    document = json.loads(target.read_text(encoding="utf-8"))
    mutate(document)
    target.write_text(json.dumps(document), encoding="utf-8")
    for run in payload["runs"]:
        if run["name"] == name:
            run["sha256"] = classification.digest(target)


class TestTheShippedArtifactDescribesTheShippedRuns:
    """The dry run must name the bytes `run_all.sh` pins; `make corpus.verify` checks it against them."""

    def test_the_dry_run_artifact_names_the_runs_run_all_sh_pins(self) -> None:
        pins = bench.run_pins()
        runs = {run.name: run.sha256 for run in classification.load(ARTIFACT).runs}

        assert runs == {name: pins.get(name) for name in runs}

    def test_it_covers_thirty_clusters_split_twenty_exact_and_ten_near(self) -> None:
        """Weighted toward exact: 456 of 619 corpus clusters, and its precision was unmeasured."""
        artifact = classification.load(ARTIFACT)

        exact = [record for record in artifact.records if record.population == "exact"]
        near = [record for record in artifact.records if record.population == "near"]

        assert (len(exact), len(near)) == (20, 10)


class TestTheArtifactIsGradedAgainstTheRunAndNotAgainstItself:
    """Every claim the artifact makes about a finding is checked against the run's own bytes."""

    def test_a_run_whose_bytes_changed_is_fatal(self, tmp_path: Path, holdout_runs: Path) -> None:
        """Regenerated runs must not leave the artifact looking valid over findings that are gone."""
        payload = _holdout_json()
        payload["runs"][0]["sha256"] = "0" * 64

        with pytest.raises(classification.ClassificationError, match="the artifact pins 0{64}"):
            classification.verify(classification.load(_write(tmp_path, payload)), holdout_runs, _unpinned(tmp_path))

    def test_a_record_that_misstates_the_similarity_it_classified_is_fatal(
        self, tmp_path: Path, holdout_runs: Path
    ) -> None:
        """A near/exact split the run does not support would silently move the AC8 numbers."""
        payload = _holdout_json()
        payload["records"][0]["weakest_similarity"] = 0.123

        with pytest.raises(classification.ClassificationError, match="recorded similarity 0.123"):
            classification.verify(classification.load(_write(tmp_path, payload)), holdout_runs, holdout_profile())

    def test_a_record_that_misstates_its_members_is_fatal(self, tmp_path: Path, holdout_runs: Path) -> None:
        """Two members, so the load-time floor of two cannot answer for the comparison."""
        payload = _holdout_json()
        payload["records"][0]["members"] = ["nowhere/at/all.py:1-2", "nowhere/else.py:3-4"]

        with pytest.raises(classification.ClassificationError, match="recorded members"):
            classification.verify(classification.load(_write(tmp_path, payload)), holdout_runs, holdout_profile())

    def test_a_record_in_the_wrong_population_is_fatal(self, tmp_path: Path, holdout_runs: Path) -> None:
        payload = _holdout_json()
        record = payload["records"][0]
        record["population"] = "near" if record["population"] == "exact" else "exact"

        with pytest.raises(classification.ClassificationError, match="recorded as"):
            classification.verify(classification.load(_write(tmp_path, payload)), holdout_runs, holdout_profile())

    def test_two_records_for_one_finding_are_fatal(self, tmp_path: Path, holdout_runs: Path) -> None:
        payload = _holdout_json()
        payload["records"].append(dict(payload["records"][0]))

        with pytest.raises(classification.ClassificationError, match="share one address"):
            classification.verify(classification.load(_write(tmp_path, payload)), holdout_runs, holdout_profile())

    def test_an_artifact_that_drops_a_pre_registered_run_is_fatal(self, tmp_path: Path, holdout_runs: Path) -> None:
        payload = _holdout_json()
        payload["runs"] = payload["runs"][1:]

        with pytest.raises(classification.ClassificationError, match="may not add or drop a run"):
            classification.verify(classification.load(_write(tmp_path, payload)), holdout_runs, holdout_profile())


class TestCoverageIsExactInBothDirections:
    """A row may not go missing and a row may not be invented."""

    def test_a_deleted_row_is_fatal_and_names_the_address_it_lost(self, tmp_path: Path, holdout_runs: Path) -> None:
        payload = _holdout_json()
        dropped = payload["records"].pop(0)

        with pytest.raises(classification.ClassificationError, match=dropped["path"]):
            classification.verify(classification.load(_write(tmp_path, payload)), holdout_runs, holdout_profile())

    def test_a_row_that_no_finding_backs_is_fatal(self, tmp_path: Path, holdout_runs: Path) -> None:
        payload = _holdout_json()
        invented = dict(payload["records"][0])
        invented["path"] = "invented/module.py"
        payload["records"].append(invented)

        with pytest.raises(classification.ClassificationError, match="invented/module.py"):
            classification.verify(classification.load(_write(tmp_path, payload)), holdout_runs, holdout_profile())


def _first(payload: dict[str, Any], klass: str) -> dict[str, Any]:
    return next(record for record in payload["records"] if record["classification"] == klass)


class TestTheArtifactIsParsedStrictly:
    """A field the parser lets slide is a guard nobody runs."""

    @pytest.mark.parametrize(
        ("mutate", "message"),
        [
            (lambda p: p["records"][0].__setitem__("population", "sideways"), "population 'sideways'"),
            (lambda p: p["records"][0].__setitem__("reason", " "), "reason is empty"),
            (lambda p: p["records"][0].__setitem__("reason", None), "reason is empty"),
            (lambda p: _first(p, "TP").__setitem__("proposed_fix", None), "must name its proposed_fix"),
            (lambda p: _first(p, "FP").__setitem__("shape", None), "must name its shape"),
            (lambda p: _first(p, "TP").__setitem__("shape", "a shape"), "a TP has no false-positive shape"),
            (lambda p: _first(p, "FP").__setitem__("proposed_fix", "a fix"), "an FP has no proposed_fix"),
            (lambda p: p["records"][0].__setitem__("members", p["records"][0]["members"][:1]), "at least two"),
            (lambda p: p.__setitem__("detector_tag", ""), "detector_tag is required"),
            (lambda p: p.__setitem__("runs", []), "at least one run"),
            (lambda p: p.__setitem__("detector_commit", ""), "detector_commit is required"),
            (lambda p: p.__setitem__("binary_sha256", ""), "binary_sha256 is required"),
        ],
        ids=[
            "population",
            "reason",
            "null-reason",
            "null-fix",
            "null-shape",
            "tp-shape",
            "fp-fix",
            "one-member",
            "tag",
            "runs",
            "commit",
            "binary",
        ],
    )
    def test_a_malformed_artifact_is_refused_at_load(
        self, tmp_path: Path, mutate: Callable[[dict[str, Any]], None], message: str
    ) -> None:
        payload = _artifact_json()
        mutate(payload)

        with pytest.raises(classification.ClassificationError, match=message):
            classification.load(_write(tmp_path, payload))

    def test_a_profile_with_no_draws_is_refused(self, tmp_path: Path) -> None:
        with pytest.raises(classification.ClassificationError, match="declares no draws"):
            _probe(tmp_path, draws=[])

    def test_a_pre_registration_with_no_profiles_is_refused(self, tmp_path: Path) -> None:
        path = tmp_path / "preregistration.json"
        path.write_text('{"profiles": {}}', encoding="utf-8")

        with pytest.raises(classification.ClassificationError, match="no profiles declared"):
            classification.load_preregistration(path)


class TestThereAreExactlyTwoClasses:
    """Decisions #17, enforced by the parser rather than promised by the prose."""

    def test_intentional_is_rejected_as_a_class(self, tmp_path: Path) -> None:
        """As a class, `intentional` would leave the numerator and pass any gate by renaming."""
        payload = _artifact_json()
        payload["records"][0]["classification"] = "intentional"

        with pytest.raises(classification.ClassificationError, match="intentional"):
            classification.load(_write(tmp_path, payload))

    def test_a_true_positive_with_no_named_fix_is_rejected(self, tmp_path: Path) -> None:
        payload = _artifact_json()
        true_positive = next(r for r in payload["records"] if r["classification"] == "TP")
        true_positive["proposed_fix"] = ""

        with pytest.raises(classification.ClassificationError, match="proposed_fix"):
            classification.load(_write(tmp_path, payload))

    def test_a_false_positive_with_no_named_shape_is_rejected(self, tmp_path: Path) -> None:
        payload = _artifact_json()
        false_positive = next(r for r in payload["records"] if r["classification"] == "FP")
        false_positive["shape"] = ""

        with pytest.raises(classification.ClassificationError, match="shape"):
            classification.load(_write(tmp_path, payload))

    def test_an_intentional_attribute_keeps_the_record_a_false_positive(self, tmp_path: Path) -> None:
        """`intentional` as an attribute must stay allowed, and the record stays in the numerator."""
        payload = _artifact_json()
        false_positive = next(r for r in payload["records"] if r["classification"] == "FP")
        false_positive["attributes"]["intentional"] = True

        artifact = classification.load(_write(tmp_path, payload))

        assert artifact.false_positive_count("all") == classification.load(ARTIFACT).false_positive_count("all")


class TestTheRatesAreComputedFromTheRecordsAndNotStored:
    """A stored rate is a self-report; the three AC8 numbers are derived on every read."""

    @pytest.mark.parametrize(("population", "expected"), [("exact", 20), ("near", 10), ("all", 30)])
    def test_the_denominator_is_the_clusters_emitted_in_that_population(self, population: str, expected: int) -> None:
        assert classification.load(ARTIFACT).denominator(population) == expected

    def test_an_unknown_population_is_fatal_rather_than_an_empty_denominator(self) -> None:
        with pytest.raises(ValueError, match="sideways"):
            classification.load(ARTIFACT).denominator("sideways")


class TestTheArtifactCannotDefineWhatItIsGradedAgainst:
    """An artifact choosing its own draws could clear the gate with nothing labelled."""

    def test_an_artifact_that_declares_its_own_draws_is_refused(self, tmp_path: Path) -> None:
        payload = _artifact_json()
        payload["draws"] = [{"population": "exact", "per_repo": 20, "limit": 0}]

        with pytest.raises(classification.ClassificationError, match="own draws"):
            classification.load(_write(tmp_path, payload))

    def test_labelling_nothing_is_fatal_rather_than_unavailable(self, tmp_path: Path, holdout_runs: Path) -> None:
        """The exploit's payload: zero records against a pre-registration that draws 40."""
        payload = _holdout_json()
        payload["records"] = []

        with pytest.raises(classification.ClassificationError, match="carry no class"):
            classification.verify(classification.load(_write(tmp_path, payload)), holdout_runs, holdout_profile())

    def test_a_draw_that_selects_nothing_is_fatal_rather_than_an_empty_population(self, tmp_path: Path) -> None:
        """
        Called directly: `verify` hashes runs before drawing, so it cannot reach this guard. It backs
        up `round_robin`, which a pre-registered `minimum: 0` slips past.
        """
        empty_runs = tmp_path / "runs"
        empty_runs.mkdir()
        permissive = classification.Profile(
            name="probe",
            purpose="a draw that asks for nothing and is allowed to get nothing",
            is_gate=False,
            threshold=None,
            draws=(classification.Draw(population="exact", per_repo=20, limit=20, minimum=0),),
            runs={},
        )

        with pytest.raises(classification.ClassificationError, match="drew no findings"):
            classification._expected(permissive, empty_runs)

    def test_the_profile_comes_from_the_caller_and_an_unknown_one_fails_closed(self) -> None:
        with pytest.raises(classification.ClassificationError, match="no pre-registered profile"):
            classification.load_preregistration(PREREGISTRATION).profile("whatever-passes")

    def test_a_gate_profile_with_no_numeric_threshold_refuses_to_be_used(self, tmp_path: Path) -> None:
        """The placeholder is constructed, not read, so the test pins the guarantee, not today's file."""
        payload = json.loads(PREREGISTRATION.read_text())
        payload["profiles"]["holdout"]["threshold"] = "<<THRESHOLD - not yet set>>"
        placeholder = tmp_path / "preregistration.json"
        placeholder.write_text(json.dumps(payload))

        with pytest.raises(classification.ClassificationError, match="cannot\n?\\s*be failed|gate"):
            classification.load_preregistration(placeholder).profile("holdout")

    def test_the_holdout_threshold_is_frozen_as_a_number_before_the_gate_runs(self) -> None:
        """A later edit of `preregistration.json` must not move the bar quietly."""
        holdout = classification.load_preregistration(PREREGISTRATION).profile("holdout")

        assert holdout.is_gate is True
        assert holdout.threshold == 0.40


class TestRoundSixDrawsInSeededOrder:
    """`PREREGISTRATION.md` §4: each repository's pool is shuffled by the pre-registered seed."""

    def test_round_6_is_frozen_with_its_seed_before_any_run_exists(self) -> None:
        holdout6 = profile("holdout6")

        assert (holdout6.is_gate, holdout6.threshold, holdout6.criterion) == (True, 0.40, "wilson_upper")
        assert [(draw.population, draw.limit, draw.seed) for draw in holdout6.draws] == [
            ("exact", 90, 20261212),
            ("near", 30, 20261212),
        ]

    def test_round_7_is_frozen_and_cannot_pass_on_a_short_draw(self) -> None:
        holdout7 = profile("holdout7")

        assert (holdout7.is_gate, holdout7.threshold, holdout7.criterion) == (True, 0.40, "wilson_upper")
        assert [(draw.population, draw.limit, draw.minimum, draw.seed) for draw in holdout7.draws] == [
            ("exact", 90, 90, 20261222),
            ("near", 30, 30, 20261222),
        ]

    def test_the_seed_reaches_the_draw(self, tmp_path: Path, holdout_runs: Path) -> None:
        seeded = _probe(
            tmp_path,
            draws=[
                {**draw, "seed": 1} for draw in json.loads(PREREGISTRATION.read_text())["profiles"]["holdout"]["draws"]
            ],
        )

        assert (
            classification._expected(seeded, holdout_runs).keys()
            != classification._expected(holdout_profile(), holdout_runs).keys()
        )


class TestTheRunItselfIsGradedBeforeItsFindingsAreRead:
    """A hash proves a file did not change, not that the run walked the whole tree."""

    def test_a_truncated_walk_is_fatal_even_though_the_run_calls_itself_complete(
        self, tmp_path: Path, holdout_runs: Path
    ) -> None:
        """An ancestor `.gitignore` truncates the walk while the run still reports `complete: true`."""
        runs = _copy(holdout_runs, tmp_path)
        (runs / "03-graphify.files").write_text("5\n", encoding="utf-8")

        with pytest.raises(classification.ClassificationError, match="the walk saw 5"):
            classification.verify(classification.load(HOLDOUT), runs, holdout_profile())

    def test_a_missing_walk_count_is_fatal_rather_than_skipped(self, tmp_path: Path, holdout_runs: Path) -> None:
        runs = _copy(holdout_runs, tmp_path)
        (runs / "01-Raven.files").unlink()

        with pytest.raises(classification.ClassificationError, match="size of the walk is unknown"):
            classification.verify(classification.load(HOLDOUT), runs, holdout_profile())

    def test_a_run_that_calls_itself_complete_against_its_pin_is_fatal(
        self, tmp_path: Path, holdout_runs: Path
    ) -> None:
        runs = _copy(holdout_runs, tmp_path)
        payload = _holdout_json()
        _rewrite_run(runs, "09-PraisonAI", payload, lambda d: d.__setitem__("complete", True))

        with pytest.raises(classification.ClassificationError, match="complete is True"):
            classification.verify(classification.load(_write(tmp_path, payload)), runs, _unpinned(tmp_path))

    def test_a_run_missing_a_skipped_file_is_fatal(self, tmp_path: Path, holdout_runs: Path) -> None:
        runs = _copy(holdout_runs, tmp_path)
        payload = _holdout_json()
        _rewrite_run(runs, "09-PraisonAI", payload, lambda d: d["skipped"].pop())

        with pytest.raises(classification.ClassificationError, match="4 skipped entr"):
            classification.verify(classification.load(_write(tmp_path, payload)), runs, _unpinned(tmp_path))


class TestDetectorProvenanceIsCheckedAgainstSomethingReal:
    """Rules out a nonexistent commit, an unstated dirty tree and a mismatched binary; not more."""

    def test_a_commit_that_does_not_resolve_is_fatal(self, tmp_path: Path, holdout_runs: Path) -> None:
        payload = _holdout_json()
        payload["detector_commit"] = "0" * 40

        with pytest.raises(classification.ClassificationError, match="does not resolve"):
            classification.verify(classification.load(_write(tmp_path, payload)), holdout_runs, holdout_profile())

    def test_a_binary_that_does_not_match_its_recorded_hash_is_fatal(self, tmp_path: Path, holdout_runs: Path) -> None:
        impostor = tmp_path / "tooprolix"
        impostor.write_bytes(b"not the detector")

        with pytest.raises(classification.ClassificationError, match="hashes"):
            classification.verify(classification.load(HOLDOUT), holdout_runs, holdout_profile(), binary=impostor)

    def test_a_binary_that_does_not_exist_is_fatal(self, tmp_path: Path, holdout_runs: Path) -> None:
        with pytest.raises(classification.ClassificationError, match="does not exist"):
            classification.verify(
                classification.load(HOLDOUT), holdout_runs, holdout_profile(), binary=tmp_path / "absent"
            )

    def test_the_dirty_flag_must_be_stated_and_not_omitted(self, tmp_path: Path) -> None:
        payload = _artifact_json()
        del payload["detector_dirty"]

        with pytest.raises(classification.ClassificationError, match="detector_dirty"):
            classification.load(_write(tmp_path, payload))


class TestTheBaselineIsDerivedFromTheLabels:
    """A baseline taken before annotation would decide what gets annotated."""

    def test_the_baseline_is_exactly_the_false_positives(self) -> None:
        artifact = classification.load(ARTIFACT)

        baseline = classification.baseline_from(artifact)

        assert len(baseline) == artifact.false_positive_count("all")
        assert list(baseline) == sorted(baseline), "a baseline must be ordered, or its diff is noise"

    def test_a_true_positive_is_never_suppressed(self) -> None:
        artifact = classification.load(ARTIFACT)
        true_positives = {r.members[0] for r in artifact.records if r.classification == "TP"}

        assert not (set(classification.baseline_from(artifact)) & true_positives)


class TestTheGateCanActuallyFail:
    """A gate must be able to say no."""

    def _probe(self, tmp_path: Path, threshold: float) -> classification.Profile:
        payload = json.loads(PREREGISTRATION.read_text(encoding="utf-8"))
        probe = json.loads(json.dumps(payload["profiles"]["dry_run"]))
        probe["is_gate"] = True
        probe["threshold"] = threshold
        payload["profiles"]["probe"] = probe
        path = tmp_path / "preregistration.json"
        path.write_text(json.dumps(payload), encoding="utf-8")
        return classification.load_preregistration(path).profile("probe")

    def test_a_threshold_below_the_measured_share_is_red(self, tmp_path: Path) -> None:
        passed, explanation = classification.gate(classification.load(ARTIFACT), self._probe(tmp_path, 0.10))

        assert not passed
        assert "RED" in explanation

    def test_a_threshold_above_the_measured_share_passes(self, tmp_path: Path) -> None:
        passed, explanation = classification.gate(classification.load(ARTIFACT), self._probe(tmp_path, 0.50))

        assert passed
        assert "PASS" in explanation

    def test_an_unevaluated_threshold_is_not_a_pass(self) -> None:
        passed, explanation = classification.gate(classification.load(ARTIFACT), profile())

        assert not passed
        assert "not a pass" in explanation


class TestTheIntervalGateJudgesTheUpperBound:
    """Amendment 4: a sample too small to rule out the threshold is not a pass."""

    def _probe(self, tmp_path: Path, **fields: Any) -> classification.Profile:
        payload = json.loads(PREREGISTRATION.read_text(encoding="utf-8"))
        probe = json.loads(json.dumps(payload["profiles"]["dry_run"]))
        probe.update(is_gate=True, **fields)
        payload["profiles"]["probe"] = probe
        path = tmp_path / "preregistration.json"
        path.write_text(json.dumps(payload), encoding="utf-8")
        return classification.load_preregistration(path).profile("probe")

    def test_the_upper_bound_is_red_where_the_point_estimate_passes(self, tmp_path: Path) -> None:
        """The dry run is 5/30 = 0.167 with a Wilson upper bound of 0.336."""
        artifact = classification.load(ARTIFACT)

        point, _ = classification.gate(artifact, self._probe(tmp_path, threshold=0.20))
        upper, explanation = classification.gate(
            artifact, self._probe(tmp_path, threshold=0.20, criterion="wilson_upper")
        )

        assert point
        assert not upper
        assert "RED" in explanation
        assert "upper" in explanation

    def test_an_upper_bound_under_the_threshold_passes(self, tmp_path: Path) -> None:
        passed, explanation = classification.gate(
            classification.load(ARTIFACT), self._probe(tmp_path, threshold=0.55, criterion="wilson_upper")
        )

        assert passed, explanation

    def test_an_unknown_criterion_is_refused(self, tmp_path: Path) -> None:
        with pytest.raises(classification.ClassificationError, match="criterion"):
            self._probe(tmp_path, threshold=0.40, criterion="vibes")


class TestHoldoutAndCalibrationRunsMayNotShareADirectory:
    """`load_runs` globs the directory, so a stray run silently joins the population."""

    def test_an_extra_run_in_the_directory_is_fatal(self, tmp_path: Path, holdout_runs: Path) -> None:
        runs = _copy(holdout_runs, tmp_path)
        (runs / "Raven.json").write_text(
            json.dumps({"schema_version": "2", "complete": True, "skipped": [], "excluded": [], "findings": []}),
            encoding="utf-8",
        )

        with pytest.raises(classification.ClassificationError, match="never share a directory"):
            classification.verify(classification.load(HOLDOUT), runs, holdout_profile())

    def test_a_run_the_sampler_excludes_is_not_counted_as_an_intruder(self, tmp_path: Path, holdout_runs: Path) -> None:
        assert "crewAI-full" in sample_clusters.EXCLUDED_RUNS
        runs = _copy(holdout_runs, tmp_path)
        shutil.copy(runs / "01-Raven.json", runs / "crewAI-full.json")

        classification.verify(classification.load(HOLDOUT), runs, holdout_profile())


class TestARunWithNothingPinnedIsAHoleAndNotADefault:
    """A profile with neither run pins nor requirements must not pass every run by default."""

    def test_a_profile_pinning_neither_is_fatal(self, tmp_path: Path, holdout_runs: Path) -> None:
        probe = _probe(tmp_path, runs={}, run_requirements=None)

        with pytest.raises(classification.ClassificationError, match="neither per-run expectations"):
            classification.verify(classification.load(HOLDOUT), holdout_runs, probe)


class TestTheScanSizeIsFixedBeforeTheData:
    """A short stratum is reportable; a short scan is not, its size was fixed in advance."""

    def test_covering_fewer_repositories_than_pre_registered_is_fatal(self, tmp_path: Path, holdout_runs: Path) -> None:
        probe = _probe(tmp_path, repositories=11)  # the artifact covers ten

        with pytest.raises(classification.ClassificationError, match="fixes 11 repositories"):
            classification.verify(classification.load(HOLDOUT), holdout_runs, probe)


class TestTheGateResultIsPinned:
    """Round 1, the first row of `corpus/annotations.md` §4."""

    def test_the_holdout_artifact_verifies_against_its_pre_registered_runs(self, holdout_runs: Path) -> None:
        classification.verify(classification.load(HOLDOUT), holdout_runs, holdout_profile())

    def test_it_covers_forty_clusters_split_thirty_exact_and_ten_near(self) -> None:
        artifact = classification.load(HOLDOUT)

        exact = [record for record in artifact.records if record.population == "exact"]
        near = [record for record in artifact.records if record.population == "near"]

        assert (len(artifact.records), len(exact), len(near)) == (40, 30, 10)

    def test_the_classes_are_twenty_nine_true_and_eleven_false(self) -> None:
        artifact = classification.load(HOLDOUT)

        false_positives = artifact.false_positive_count("all")

        assert (len(artifact.records) - false_positives, false_positives) == (29, 11)

    @pytest.mark.parametrize(
        ("population", "false_positives", "total"), [("exact", 7, 30), ("near", 4, 10), ("all", 11, 40)]
    )
    def test_the_published_rates(self, population: str, false_positives: int, total: int) -> None:
        artifact = classification.load(HOLDOUT)

        assert artifact.false_positive_count(population) == false_positives
        assert artifact.denominator(population) == total

    def test_the_gate_passes_against_the_pre_registered_threshold(self) -> None:
        artifact = classification.load(HOLDOUT)
        profile = holdout_profile()

        passed, explanation = classification.gate(artifact, profile)

        assert profile.threshold == 0.40
        assert artifact.false_positive_rate("all") == pytest.approx(0.275)
        assert passed, explanation

    def test_the_strict_reading_is_eighteen_of_forty_and_would_be_red(self) -> None:
        """Pins the red half of the band of round 1, `annotations.md` §4."""
        artifact = classification.load(HOLDOUT)

        strict = sum(1 for record in artifact.records if record.attributes["strict_reading"] == "FP")

        threshold = holdout_profile().threshold
        assert threshold is not None, "the gate profile must carry a number"
        assert strict == 18
        assert strict / len(artifact.records) == pytest.approx(0.450)
        assert strict / len(artifact.records) > threshold, "the band's red half"

    def test_every_record_carries_a_strict_reading_of_one_of_the_two_classes(self) -> None:
        artifact = classification.load(HOLDOUT)

        readings = {record.attributes.get("strict_reading") for record in artifact.records}

        assert readings
        assert readings <= {"TP", "FP"}

    def test_the_baseline_is_the_eleven_false_positives(self) -> None:
        artifact = classification.load(HOLDOUT)

        assert len(classification.baseline_from(artifact)) == 11


class TestTheHoldoutPopulationIsPinned:
    """A detector change that alters the holdout population must redden here, not stale 0.275."""

    @pytest.mark.parametrize(
        ("run", "near", "exact"),
        [
            ("01-Raven", 4, 8),
            ("02-Vision-Agents", 3, 27),
            ("03-graphify", 3, 20),
            ("04-DeepTutor", 3, 6),
            ("05-nanobot", 0, 3),
            ("06-claude-scientific-writer", 1, 31),
            ("07-klavis", 9, 76),
            ("08-MemMachine", 6, 24),
            ("09-PraisonAI", 53, 288),
            ("10-skills", 5, 16),
        ],
    )
    def test_each_run_emits_the_population_the_gate_was_drawn_from(
        self, holdout_runs: Path, run: str, near: int, exact: int
    ) -> None:
        report = json.loads((holdout_runs / f"{run}.json").read_text(encoding="utf-8"))

        similarities = [f["weakest"]["similarity"] for f in report["findings"] if f["code"] == "TPX003"]

        assert (sum(1 for s in similarities if s < 1.0), sum(1 for s in similarities if s >= 1.0)) == (near, exact)

    def test_the_ten_runs_total_five_hundred_and_eighty_six_clusters(self, holdout_runs: Path) -> None:
        pools = sample_clusters.load_runs(holdout_runs, "all")

        assert sum(len(pool) for pool in pools.values()) == 586
        assert len(pools) == 10


class TestThePreRegistrationIsTheAuthorityForRunBytes:
    """A run forged together with the artifact's hash must still fail against the pushed pin."""

    def test_a_rewritten_run_is_fatal_even_when_the_artifact_agrees_with_it(
        self, tmp_path: Path, holdout_runs: Path
    ) -> None:
        runs = _copy(holdout_runs, tmp_path)
        payload = _holdout_json()
        _rewrite_run(runs, "03-graphify", payload, lambda d: None)

        with pytest.raises(classification.ClassificationError, match="PRE-REGISTRATION pins"):
            classification.verify(classification.load(_write(tmp_path, payload)), runs, holdout_profile())

    def test_an_artifact_that_restates_a_pinned_hash_differently_is_fatal(
        self, tmp_path: Path, holdout_runs: Path
    ) -> None:
        payload = _holdout_json()
        for run in payload["runs"]:
            if run["name"] == "03-graphify":
                run["sha256"] = "0" * 64

        with pytest.raises(classification.ClassificationError, match="may not restate a pinned fact"):
            classification.verify(classification.load(_write(tmp_path, payload)), holdout_runs, holdout_profile())


class TestTheRunDocumentIsValidatedNotJustOneOfItsKeys:
    """A renamed top-level key must not silently drop a run from the population."""

    def _mangled(self, tmp_path: Path, runs: Path, mutate: Callable[[dict[str, Any]], None]) -> Path:
        copy = _copy(runs, tmp_path)
        target = copy / "07-klavis.json"
        document = json.loads(target.read_text(encoding="utf-8"))
        mutate(document)
        target.write_text(json.dumps(document), encoding="utf-8")
        return copy

    def test_a_renamed_findings_key_is_fatal_rather_than_a_smaller_population(
        self, tmp_path: Path, holdout_runs: Path
    ) -> None:
        runs = self._mangled(tmp_path, holdout_runs, lambda d: d.__setitem__("findings_v2", d.pop("findings")))

        with pytest.raises(sample_clusters.MalformedRun, match="07-klavis"):
            sample_clusters.load_runs(runs, "all")

    def test_an_unknown_top_level_key_is_refused(self, tmp_path: Path, holdout_runs: Path) -> None:
        runs = self._mangled(tmp_path, holdout_runs, lambda d: d.__setitem__("findings_v2", []))

        with pytest.raises(sample_clusters.MalformedRun, match="unknown top-level key"):
            sample_clusters.load_runs(runs, "all")

    def test_a_findings_key_of_the_wrong_type_is_refused(self, tmp_path: Path, holdout_runs: Path) -> None:
        runs = self._mangled(tmp_path, holdout_runs, lambda d: d.__setitem__("findings", {"code": "TPX003"}))

        with pytest.raises(sample_clusters.MalformedRun, match="expected list"):
            sample_clusters.load_runs(runs, "all")
