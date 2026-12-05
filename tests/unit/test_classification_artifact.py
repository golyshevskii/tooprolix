"""
Guards for `corpus/classification.py`, the AC5 baseline-verification analogue.

The artifact is auditable rather than a self-report only if it is graded against external bytes
(run hashes computed from disk), coverage is exact in both directions (no silently omitted
findings), and there are exactly two classes (`intentional` is an attribute of an FP, and a `TP`
must name its fix).

Run: make test
"""

from __future__ import annotations

import dataclasses
import json
from pathlib import Path
from typing import Any

import classification
import pytest
import sample_clusters

CORPUS = Path(__file__).resolve().parents[2] / "corpus"
ARTIFACT = CORPUS / "dry_run_classification.json"
RUNS = CORPUS / "runs"
PREREGISTRATION = CORPUS / "preregistration.json"


def profile(name: str = "dry_run") -> classification.Profile:
    return classification.load_preregistration(PREREGISTRATION).profile(name)


def _artifact_json() -> dict[str, Any]:
    return json.loads(ARTIFACT.read_text(encoding="utf-8"))


def _write(tmp_path: Path, payload: dict[str, Any]) -> Path:
    path = tmp_path / "artifact.json"
    path.write_text(json.dumps(payload), encoding="utf-8")
    return path


class TestTheShippedArtifactDescribesTheShippedRuns:
    """The committed dry run must verify against the committed runs, or it is a transcript."""

    def test_the_dry_run_artifact_verifies_against_corpus_runs(self) -> None:
        classification.verify(classification.load(ARTIFACT), RUNS, profile())

    def test_it_covers_thirty_clusters_split_twenty_exact_and_ten_near(self) -> None:
        """Weighted toward exact: 456 of 619 corpus clusters, and its precision was unmeasured."""
        artifact = classification.load(ARTIFACT)

        exact = [record for record in artifact.records if record.population == "exact"]
        near = [record for record in artifact.records if record.population == "near"]

        assert (len(exact), len(near)) == (20, 10)


class TestTheArtifactIsGradedAgainstTheRunAndNotAgainstItself:
    """Every claim the artifact makes about a finding is checked against the run's own bytes."""

    def test_a_run_whose_bytes_changed_is_fatal(self, tmp_path: Path) -> None:
        """Regenerated runs must not leave the artifact looking valid over findings that are gone."""
        payload = _artifact_json()
        payload["runs"][0]["sha256"] = "0" * 64

        with pytest.raises(classification.ClassificationError, match=payload["runs"][0]["name"]):
            classification.verify(classification.load(_write(tmp_path, payload)), RUNS, profile())

    def test_a_record_that_misstates_the_similarity_it_classified_is_fatal(self, tmp_path: Path) -> None:
        """A near/exact split the run does not support would silently move the AC8 numbers."""
        payload = _artifact_json()
        payload["records"][0]["weakest_similarity"] = 0.123

        with pytest.raises(classification.ClassificationError, match=payload["records"][0]["path"]):
            classification.verify(classification.load(_write(tmp_path, payload)), RUNS, profile())

    def test_a_record_that_misstates_its_members_is_fatal(self, tmp_path: Path) -> None:
        payload = _artifact_json()
        payload["records"][0]["members"] = ["nowhere/at/all.py:1-2"]

        with pytest.raises(classification.ClassificationError, match=payload["records"][0]["path"]):
            classification.verify(classification.load(_write(tmp_path, payload)), RUNS, profile())


class TestCoverageIsExactInBothDirections:
    """A row may not go missing and a row may not be invented."""

    def test_a_deleted_row_is_fatal_and_names_the_address_it_lost(self, tmp_path: Path) -> None:
        payload = _artifact_json()
        dropped = payload["records"].pop(0)

        with pytest.raises(classification.ClassificationError, match=dropped["path"]):
            classification.verify(classification.load(_write(tmp_path, payload)), RUNS, profile())

    def test_a_row_that_no_finding_backs_is_fatal(self, tmp_path: Path) -> None:
        payload = _artifact_json()
        invented = dict(payload["records"][0])
        invented["path"] = "invented/module.py"
        payload["records"].append(invented)

        with pytest.raises(classification.ClassificationError, match="invented/module.py"):
            classification.verify(classification.load(_write(tmp_path, payload)), RUNS, profile())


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

    def test_labelling_nothing_is_fatal_rather_than_unavailable(self, tmp_path: Path) -> None:
        """The exploit's payload: zero records against a pre-registration that draws 30."""
        payload = _artifact_json()
        payload["records"] = []

        with pytest.raises(classification.ClassificationError, match="carry no class"):
            classification.verify(classification.load(_write(tmp_path, payload)), RUNS, profile())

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


class TestTheRunItselfIsGradedBeforeItsFindingsAreRead:
    """A hash proves a file did not change, not that the run walked the whole tree."""

    def test_a_truncated_walk_is_fatal_even_though_the_run_calls_itself_complete(self, tmp_path: Path) -> None:
        """An ancestor `.gitignore` truncates the walk while the run still reports `complete: true`."""
        runs = tmp_path / "runs"
        runs.mkdir()
        for source in RUNS.iterdir():
            (runs / source.name).write_bytes(source.read_bytes())
        (runs / "crewAI.files").write_text("5\n", encoding="utf-8")

        with pytest.raises(classification.ClassificationError, match="the walk saw 5"):
            classification.verify(classification.load(ARTIFACT), runs, profile())

    def test_a_missing_walk_count_is_fatal_rather_than_skipped(self, tmp_path: Path) -> None:
        runs = tmp_path / "runs"
        runs.mkdir()
        for source in RUNS.iterdir():
            (runs / source.name).write_bytes(source.read_bytes())
        (runs / "requests.files").unlink()

        with pytest.raises(classification.ClassificationError, match="size of the walk is unknown"):
            classification.verify(classification.load(ARTIFACT), runs, profile())


class TestDetectorProvenanceIsCheckedAgainstSomethingReal:
    """Rules out a nonexistent commit, an unstated dirty tree and a mismatched binary; not more."""

    def test_a_commit_that_does_not_resolve_is_fatal(self, tmp_path: Path) -> None:
        payload = _artifact_json()
        payload["detector_commit"] = "0" * 40

        with pytest.raises(classification.ClassificationError, match="does not resolve"):
            classification.verify(classification.load(_write(tmp_path, payload)), RUNS, profile())

    def test_a_binary_that_does_not_match_its_recorded_hash_is_fatal(self, tmp_path: Path) -> None:
        payload = _artifact_json()
        payload["binary_sha256"] = "0" * 64
        impostor = tmp_path / "tooprolix"
        impostor.write_bytes(b"not the detector")

        with pytest.raises(classification.ClassificationError, match="hashes"):
            classification.verify(classification.load(_write(tmp_path, payload)), RUNS, profile(), binary=impostor)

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
        passed, explanation = classification.gate(classification.load(ARTIFACT), self._probe(tmp_path, 0.20))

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
        """The dry run is 11/30 = 0.367 with a Wilson upper bound of 0.545."""
        artifact = classification.load(ARTIFACT)

        point, _ = classification.gate(artifact, self._probe(tmp_path, threshold=0.50))
        upper, explanation = classification.gate(
            artifact, self._probe(tmp_path, threshold=0.50, criterion="wilson_upper")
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


class TestPoolingAddsSamplesOfOneDetectorOnly:
    """Two rounds are one sample only if one detector produced both."""

    def test_a_round_pooled_with_itself_is_refused(self) -> None:
        """Counting one sample twice narrows the interval with no new observation."""
        artifact = classification.load(HOLDOUT)

        with pytest.raises(classification.ClassificationError, match="twice"):
            classification.pool(artifact, artifact)

    def test_rounds_measured_on_different_detectors_are_refused(self, tmp_path: Path) -> None:
        payload = _artifact_json()
        payload["detector_commit"] = "0" * 40

        with pytest.raises(classification.ClassificationError, match="detector"):
            classification.pool(classification.load(ARTIFACT), classification.load(_write(tmp_path, payload)))


class TestHoldoutAndCalibrationRunsMayNotShareADirectory:
    """`load_runs` globs the directory, so a stray run silently joins the population."""

    def test_an_extra_run_in_the_directory_is_fatal(self, tmp_path: Path) -> None:
        runs = tmp_path / "runs"
        runs.mkdir()
        for source in RUNS.iterdir():
            (runs / source.name).write_bytes(source.read_bytes())
        (runs / "Raven.json").write_text(
            json.dumps({"schema_version": "2", "complete": True, "skipped": [], "excluded": [], "findings": []}),
            encoding="utf-8",
        )

        with pytest.raises(classification.ClassificationError, match="never share a directory"):
            classification.verify(classification.load(ARTIFACT), runs, profile())

    def test_a_run_the_sampler_excludes_is_not_counted_as_an_intruder(self) -> None:
        assert "crewAI-full" in sample_clusters.EXCLUDED_RUNS
        assert (RUNS / "crewAI-full.json").exists()

        classification.verify(classification.load(ARTIFACT), RUNS, profile())


class TestARunWithNothingPinnedIsAHoleAndNotADefault:
    """A profile with neither run pins nor requirements must not pass every run by default."""

    def test_a_profile_pinning_neither_is_fatal(self, tmp_path: Path) -> None:
        payload = json.loads(PREREGISTRATION.read_text(encoding="utf-8"))
        probe = json.loads(json.dumps(payload["profiles"]["dry_run"]))
        probe["runs"] = {}
        probe.pop("run_requirements", None)
        payload["profiles"]["probe"] = probe
        path = tmp_path / "preregistration.json"
        path.write_text(json.dumps(payload), encoding="utf-8")

        with pytest.raises(classification.ClassificationError, match="neither per-run expectations"):
            classification.verify(
                classification.load(ARTIFACT), RUNS, classification.load_preregistration(path).profile("probe")
            )


class TestTheScanSizeIsFixedBeforeTheData:
    """A short stratum is reportable; a short scan is not, its size was fixed in advance."""

    def test_covering_fewer_repositories_than_pre_registered_is_fatal(self, tmp_path: Path) -> None:
        payload = json.loads(PREREGISTRATION.read_text(encoding="utf-8"))
        probe = json.loads(json.dumps(payload["profiles"]["dry_run"]))
        probe["repositories"] = 10  # the artifact covers six
        payload["profiles"]["probe"] = probe
        path = tmp_path / "preregistration.json"
        path.write_text(json.dumps(payload), encoding="utf-8")

        with pytest.raises(classification.ClassificationError, match="fixes 10 repositories"):
            classification.verify(
                classification.load(ARTIFACT), RUNS, classification.load_preregistration(path).profile("probe")
            )


HOLDOUT = CORPUS / "holdout_classification.json"
HOLDOUT_RUNS = CORPUS / "holdout_runs"


def holdout_profile() -> classification.Profile:
    return classification.load_preregistration(PREREGISTRATION).profile("holdout")


class TestTheGateResultIsPinned:
    """Every number §7 of `corpus/annotations.md` publishes."""

    def test_the_holdout_artifact_verifies_against_its_pre_registered_runs(self) -> None:
        classification.verify(classification.load(HOLDOUT), HOLDOUT_RUNS, holdout_profile())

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
        """Pins the red half of the band that `annotations.md` §7.5 discloses."""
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
            ("02-Vision-Agents", 4, 27),
            ("03-graphify", 3, 20),
            ("04-DeepTutor", 3, 6),
            ("05-nanobot", 0, 3),
            ("06-claude-scientific-writer", 1, 31),
            ("07-klavis", 9, 77),
            ("08-MemMachine", 6, 24),
            ("09-PraisonAI", 53, 283),
            ("10-skills", 6, 15),
        ],
    )
    def test_each_run_emits_the_population_the_gate_was_drawn_from(self, run: str, near: int, exact: int) -> None:
        report = json.loads((HOLDOUT_RUNS / f"{run}.json").read_text(encoding="utf-8"))

        similarities = [f["weakest"]["similarity"] for f in report["findings"] if f["code"] == "TPX003"]

        assert (sum(1 for s in similarities if s < 1.0), sum(1 for s in similarities if s >= 1.0)) == (near, exact)

    def test_the_ten_runs_total_five_hundred_and_eighty_three_clusters(self) -> None:
        pools = sample_clusters.load_runs(HOLDOUT_RUNS, "all")

        assert sum(len(pool) for pool in pools.values()) == 583
        assert len(pools) == 10


class TestThePreRegistrationIsTheAuthorityForRunBytes:
    """A run forged together with the artifact's hash must still fail against the pushed pin."""

    def _runs_copy(self, tmp_path: Path) -> Path:
        runs = tmp_path / "holdout_runs"
        runs.mkdir()
        for source in HOLDOUT_RUNS.iterdir():
            (runs / source.name).write_bytes(source.read_bytes())
        return runs

    def test_a_rewritten_run_is_fatal_even_when_the_artifact_agrees_with_it(self, tmp_path: Path) -> None:
        runs = self._runs_copy(tmp_path)
        target = runs / "03-graphify.json"
        target.write_text(json.dumps(json.loads(target.read_text(encoding="utf-8")), indent=4), encoding="utf-8")
        payload = json.loads(HOLDOUT.read_text(encoding="utf-8"))
        for run in payload["runs"]:
            if run["name"] == "03-graphify":
                run["sha256"] = classification.digest(target)

        with pytest.raises(classification.ClassificationError, match="PRE-REGISTRATION pins"):
            classification.verify(classification.load(_write(tmp_path, payload)), runs, holdout_profile())

    def test_an_artifact_that_restates_a_pinned_hash_differently_is_fatal(self, tmp_path: Path) -> None:
        payload = json.loads(HOLDOUT.read_text(encoding="utf-8"))
        for run in payload["runs"]:
            if run["name"] == "03-graphify":
                run["sha256"] = "0" * 64

        with pytest.raises(classification.ClassificationError, match="may not restate a pinned fact"):
            classification.verify(classification.load(_write(tmp_path, payload)), HOLDOUT_RUNS, holdout_profile())


class TestTheRunDocumentIsValidatedNotJustOneOfItsKeys:
    """A renamed top-level key must not silently drop a run from the population."""

    def _mangled(self, tmp_path: Path, mutate) -> Path:
        runs = tmp_path / "runs"
        runs.mkdir()
        for source in HOLDOUT_RUNS.glob("*.json"):
            (runs / source.name).write_bytes(source.read_bytes())
        target = runs / "07-klavis.json"
        document = json.loads(target.read_text(encoding="utf-8"))
        mutate(document)
        target.write_text(json.dumps(document), encoding="utf-8")
        return runs

    def test_a_renamed_findings_key_is_fatal_rather_than_a_smaller_population(self, tmp_path: Path) -> None:
        runs = self._mangled(tmp_path, lambda d: d.__setitem__("findings_v2", d.pop("findings")))

        with pytest.raises(sample_clusters.MalformedRun, match="07-klavis"):
            sample_clusters.load_runs(runs, "all")

    def test_an_unknown_top_level_key_is_refused(self, tmp_path: Path) -> None:
        runs = self._mangled(tmp_path, lambda d: d.__setitem__("findings_v2", []))

        with pytest.raises(sample_clusters.MalformedRun, match="unknown top-level key"):
            sample_clusters.load_runs(runs, "all")

    def test_a_findings_key_of_the_wrong_type_is_refused(self, tmp_path: Path) -> None:
        runs = self._mangled(tmp_path, lambda d: d.__setitem__("findings", {"code": "TPX003"}))

        with pytest.raises(sample_clusters.MalformedRun, match="expected list"):
            sample_clusters.load_runs(runs, "all")


HOLDOUT2 = CORPUS / "holdout2_classification.json"
HOLDOUT2_RUNS = CORPUS / "holdout2_runs"


class TestTheRoundTwoGateResultIsPinned:
    """Every number `corpus/annotations.md` §10 publishes."""

    def test_the_profile_is_frozen_as_an_upper_bound_gate_pooled_with_round_one(self) -> None:
        profile = classification.load_preregistration(PREREGISTRATION).profile("holdout2")

        assert (profile.is_gate, profile.threshold, profile.criterion) == (True, 0.40, "wilson_upper")
        assert profile.pool_with is not None
        assert (profile.pool_with.profile, profile.pool_with.runs.name) == ("holdout", "holdout_runs")

    def test_round_two_verifies_against_its_pre_registered_runs(self) -> None:
        profile = classification.load_preregistration(PREREGISTRATION).profile("holdout2")

        classification.verify(classification.load(HOLDOUT2), HOLDOUT2_RUNS, profile)

    @pytest.mark.parametrize(("population", "false_positives", "total"), [("exact", 13, 30), ("near", 5, 10)])
    def test_the_round_two_rates(self, population: str, false_positives: int, total: int) -> None:
        artifact = classification.load(HOLDOUT2)

        assert (artifact.false_positive_count(population), artifact.denominator(population)) == (false_positives, total)

    def test_the_pooled_gate_is_red_on_its_upper_bound(self) -> None:
        pooled = classification.pool(classification.load(HOLDOUT2), classification.load(HOLDOUT))
        profile = classification.load_preregistration(PREREGISTRATION).profile("holdout2")

        passed, explanation = classification.gate(pooled, profile)

        assert (pooled.false_positive_count("all"), pooled.denominator("all")) == (29, 80)
        assert not passed
        assert "upper bound 0.472" in explanation

    def test_it_is_red_even_on_the_codex_reading_of_every_record(self) -> None:
        """The disagreements the owner settled cannot be what turned the gate red."""
        round_two = classification.load(HOLDOUT2)
        codex = dataclasses.replace(
            round_two,
            records=tuple(
                dataclasses.replace(record, classification=record.attributes["codex_reading"])
                for record in round_two.records
            ),
        )
        pooled = classification.pool(codex, classification.load(HOLDOUT))

        passed, explanation = classification.gate(
            pooled, classification.load_preregistration(PREREGISTRATION).profile("holdout2")
        )

        assert (pooled.false_positive_count("all"), pooled.denominator("all")) == (25, 80)
        assert not passed, explanation

    def test_the_command_line_exits_one_on_the_red_pooled_gate(self, capsys: pytest.CaptureFixture[str]) -> None:
        code = classification.main(["--artifact", str(HOLDOUT2), "--runs", str(HOLDOUT2_RUNS), "--profile", "holdout2"])

        out = capsys.readouterr().out
        assert code == 1
        assert "29 FP / 80 clusters" in out
        assert "upper bound 0.472" in out

    @pytest.mark.parametrize("name", ["holdout", "holdout2"])
    def test_no_pinned_run_skipped_more_than_one_file_in_a_hundred(self, name: str) -> None:
        """Amendments 3 and 4: a run that lost more than 1% of its files is not a measurement."""
        runs = classification.load_preregistration(PREREGISTRATION).profile(name).runs

        assert runs
        assert all(run.skipped * 100 <= run.files_walked for run in runs.values())
