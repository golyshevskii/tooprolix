"""
Guards for `corpus/units.py`, the AC1b volume-unit comparison.

Agreement between units cannot show which is more precise, so the comparison must hold three
properties or it says nothing: equal alert volume (a louder unit trivially "finds more"), per-kind
calibration (one 200-word limit fires 26x more often on docstrings than on comments), and a blind
order that depends on block text alone (the annotator is also the calibrator).

Run: make test
"""

from __future__ import annotations

import importlib.abc
import importlib.machinery
import sys
import types
from pathlib import Path

import pytest
import units


def block(normalized: str, *, kind: str = "docstring", path: str = "a.py", line: int = 1) -> units.Block:
    return units.Block(
        repo="repo", path=path, line=line, end_line=line + 1, kind=kind, normalized=normalized, raw=normalized
    )


def words(count: int, *, first: str = "w") -> str:
    """Distinct words, so the text is also a usable identity."""
    return " ".join(f"{first}{index}" for index in range(count))


def run_all_table(script: str | None = None) -> dict[str, tuple[str, int]]:
    """
    Return `{run: (walk root, walked .py files)}` parsed out of `corpus/run_all.sh`.

    `script` lets tests feed the parser malformed input. Rows are matched by exactly ten pipes
    (`name|root|checkout|exit|files|skipped|TPX001|TPX002|TPX003|near|exact`); a new column yields an
    empty parse, which each caller's `assert table` turns into a loud failure.
    """
    if script is None:
        script = (Path(__file__).resolve().parents[2] / "corpus/run_all.sh").read_text()
    rows = [
        line.strip().strip('"').split("|")
        for line in script.splitlines()
        if line.strip().startswith('"') and line.count("|") == 10
    ]
    # A dict keeps the last write, so a duplicated row would collapse silently.
    names = [row[0] for row in rows]
    repeated = sorted({name for name in names if names.count(name) > 1})
    assert not repeated, f"run_all.sh records these runs twice: {', '.join(repeated)}"
    return {row[0]: (row[1], int(row[4])) for row in rows}


class TestEqualAlertVolume:
    """A unit compared at a different alert volume is compared on loudness, not precision."""

    def test_the_threshold_fires_on_exactly_the_requested_number_of_blocks(self) -> None:
        values = [10, 20, 30, 40, 50]
        threshold = units.threshold_for(values, alerts=2)
        assert [value for value in values if value > threshold] == [40, 50]

    def test_asking_for_more_alerts_than_blocks_aborts(self) -> None:
        with pytest.raises(units.CalibrationError, match="3"):
            units.threshold_for([1, 2, 3], alerts=99)

    def test_a_tie_that_makes_the_exact_count_impossible_aborts(self) -> None:
        """Four blocks tied at 50: no threshold fires on exactly two of them."""
        with pytest.raises(units.CalibrationError, match="4"):
            units.threshold_for([50, 50, 50, 50, 10], alerts=2)


class TestPerKind:
    """Docstrings and comments are calibrated separately."""

    def test_calibration_is_computed_per_kind(self) -> None:
        blocks = [
            block(words(300), kind="docstring", path="d1.py"),
            block(words(100), kind="docstring", path="d2.py"),
            block(words(90), kind="comment", path="c1.py"),
            block(words(10), kind="comment", path="c2.py"),
        ]
        calibrated = units.calibrate(blocks, unit=units.count_words, alerts_by_kind={"docstring": 1, "comment": 1})
        assert set(calibrated) == {"docstring", "comment"}
        assert calibrated["docstring"] == 100
        assert calibrated["comment"] == 10

    def test_a_kind_with_no_blocks_is_absent_rather_than_zero(self) -> None:
        """A zero threshold would fire on everything of a kind that was never measured."""
        blocks = [block(words(300), kind="docstring")]
        calibrated = units.calibrate(blocks, unit=units.count_words, alerts_by_kind={"docstring": 1, "comment": 4})
        assert "comment" not in calibrated


class TestDisagreement:
    """Only the blocks the two units decide differently about carry information."""

    def test_blocks_both_units_fire_on_are_not_in_the_disagreement_set(self) -> None:
        agreed = block(words(300), path="both.py")
        only_a = block(words(200), path="a_only.py")
        assert units.disagreement({agreed, only_a}, {agreed}) == {only_a}

    def test_the_set_is_symmetric(self) -> None:
        left, right = block(words(10), path="l.py"), block(words(10), path="r.py")
        assert units.disagreement({left}, {right}) == {left, right}


class TestBlindOrder:
    """Blindness is a mechanism: order must be a function of the text and of nothing else."""

    def test_the_order_does_not_change_when_the_input_order_does(self) -> None:
        blocks = [block(words(5, first=letter), path=f"{letter}.py") for letter in "abcdef"]
        assert units.blind_order(blocks) == units.blind_order(list(reversed(blocks)))

    def test_the_order_is_not_the_input_order(self) -> None:
        """If the hash order coincided with insertion order the mechanism would prove nothing."""
        blocks = [block(words(5, first=letter), path=f"{letter}.py") for letter in "abcdef"]
        assert units.blind_order(blocks) != blocks

    def test_identical_prose_at_two_addresses_gets_two_distinct_keys(self) -> None:
        """Why `blind_order` needs no address tie-break: `digest` hashes the address too."""
        here, there = block(words(5), path="a.py", line=1), block(words(5), path="z.py", line=9)
        assert here.normalized == there.normalized
        assert here.digest != there.digest
        assert units.blind_order([there, here]) == units.blind_order([here, there])


class TestTheLabelRoundTrip:
    """`--emit` and `--join` must use the same identifier."""

    def test_the_emitted_identifier_is_the_key_join_looks_up(self) -> None:
        one, two = block(words(9), path="a.py"), block(words(9), path="b.py")
        emitted = [block.label for block in units.blind_order([one, two])]
        verdicts = dict.fromkeys(emitted, "yes")

        table = units.precision_table({one, two}, {"words": {one}}, verdicts)

        assert table["words"] == (1, 1)

    def test_only_the_labelled_blocks_count_as_true(self) -> None:
        one, two = block(words(9), path="a.py"), block(words(9), path="b.py")
        verdicts = {one.label: "yes", two.label: "no"}

        table = units.precision_table({one, two}, {"words": {one, two}}, verdicts)

        assert table["words"] == (2, 1)


class TestTheJoinFailsClosed:
    """A label set that does not describe the disagreement set is an error, never a silent zero."""

    def test_a_missing_label_is_named_and_fatal(self) -> None:
        one, two = block(words(9), path="a.py"), block(words(9), path="b.py")
        with pytest.raises(units.LabelError, match=two.label):
            units.precision_table({one, two}, {"words": {one}}, {one.label: "yes"})

    def test_an_extra_label_is_named_and_fatal(self) -> None:
        """A digest that matches nothing is a typo in the label file, or a stale label set."""
        one = block(words(9), path="a.py")
        with pytest.raises(units.LabelError, match="deadbeefdead"):
            units.precision_table({one}, {"words": {one}}, {one.label: "yes", "deadbeefdead": "no"})

    def test_a_verdict_that_is_neither_yes_nor_no_is_named_and_fatal(self) -> None:
        """`yes`/`no` are the protocol; anything else silently counted as `no` moves a number."""
        one = block(words(9), path="a.py")
        with pytest.raises(units.LabelError, match="maybe"):
            units.precision_table({one}, {"words": {one}}, {one.label: "maybe"})


class TestOneOwnerForTheRunTable:
    """`corpus/run_all.sh` owns the run table; the Python copies are checked against it."""

    def test_the_run_table_agrees_with_run_all_sh(self) -> None:
        import bench

        table = run_all_table()
        assert table, "the EXPECTED table in run_all.sh could not be parsed"

        for name, (root, files) in units.RUNS.items():
            assert table[name] == (root, files), f"units.RUNS disagrees with run_all.sh for {name}"
        for name, root in bench.ROOTS:
            assert table[name][0] == root, f"bench.ROOTS disagrees with run_all.sh for {name}"

    def test_a_duplicated_row_is_refused_rather_than_collapsed(self) -> None:
        script = (Path(__file__).resolve().parents[2] / "corpus/run_all.sh").read_text()
        rows = [line for line in script.splitlines() if line.strip().startswith('"') and line.count("|") == 10]

        with pytest.raises(AssertionError, match="twice"):
            run_all_table("\n".join([*rows, rows[0]]))

    def test_every_run_all_sh_row_has_a_byte_pin(self) -> None:
        """Counts alone stayed green while crewAI's weakest edge moved (annotations.md §13)."""
        import bench

        table = run_all_table()
        assert table, "the EXPECTED table in run_all.sh could not be parsed"

        assert set(bench.run_pins()) == set(table)

    def test_every_run_all_sh_row_is_benchmarked_or_excluded_on_the_record(self) -> None:
        """Compared by name set: a check that iterates `bench.ROOTS` cannot see a missing row."""
        import bench

        table = run_all_table()
        assert table, "the EXPECTED table in run_all.sh could not be parsed"

        assert {name for name, _ in bench.ROOTS} == set(table) - units.EXCLUDED_RUNS

    def test_every_run_all_sh_row_is_either_measured_or_excluded_on_the_record(self) -> None:
        """
        The reverse of the drift check: `load_blocks` skips runs missing from `RUNS`, so a dropped
        row would vanish from every number with the suite green.
        """
        table = run_all_table()
        assert table, "the EXPECTED table in run_all.sh could not be parsed"

        assert set(table) == set(units.RUNS) | units.EXCLUDED_RUNS


class TestThePopulationIsPinned:
    """`--verify` compares finding addresses, which leaves 97% of the blocks unconstrained."""

    def test_a_walk_that_lost_a_finding_free_file_is_caught(self) -> None:
        with pytest.raises(units.PopulationError, match="requests"):
            units.check_population({"requests": 36})

    def test_the_population_run_all_sh_recorded_is_accepted(self) -> None:
        """Positive control fed from `run_all.sh`, not `units.RUNS`, so it cannot pass by construction."""
        table = run_all_table()
        assert table, "the EXPECTED table in run_all.sh could not be parsed"

        units.check_population({name: files for name, (_, files) in table.items()})


class TestCalibrationTolerance:
    """
    Exact match preferred; a one-alert drift only when ties make exact impossible (`tokens_raw` on
    the corpus steps 164 -> 166 around 165), ties toward fewer alerts.
    """

    def test_an_exact_match_is_preferred_over_a_tolerated_one(self) -> None:
        blocks = [block(words(size), path=f"{size}.py") for size in (10, 20, 30, 40, 50)]
        assert units.calibrate(blocks, units.count_words, {"docstring": 2}) == {"docstring": 30}

    def test_a_one_alert_drift_is_tolerated_when_ties_make_exact_impossible(self) -> None:
        """Counts reachable on 10/20/20/30 are {0, 1, 3, 4}; 2 is not, and 1 is the nearest below."""
        blocks = [block(words(size), path=f"{index}.py") for index, size in enumerate((10, 20, 20, 30))]
        assert units.calibrate(blocks, units.count_words, {"docstring": 2}) == {"docstring": 20}

    def test_a_drift_larger_than_the_cap_still_aborts(self) -> None:
        """Four blocks tied at 50: the nearest reachable counts to 2 are 0 and 4, a drift of two."""
        blocks = [block(words(50), path=f"{index}.py") for index in range(4)]
        blocks.append(block(words(10), path="small.py"))
        with pytest.raises(units.CalibrationError):
            units.calibrate(blocks, units.count_words, {"docstring": 2})


class TestAStaleExtensionMayNotProduceNumbers:
    """
    `import tooprolix` succeeding is itself the defect: the pyo3 module no longer ships, so whatever
    answers is stale, and `--verify` cannot catch it.
    """

    def _stale(self, monkeypatch: pytest.MonkeyPatch) -> list[str]:
        """Install a fake pre-removal extension; return the paths it is asked about."""
        consulted: list[str] = []
        extension = types.ModuleType("tooprolix")
        extension.__file__ = "/stale/tooprolix.so"

        def prose_blocks(path: str, source: str) -> list[tuple[str, int, int, str]]:
            """Answer in the shape the removed export had: `(kind, start, end, normalised)`."""
            consulted.append(path)
            return [("docstring", 1, 2, "stale prose from an extractor that no longer ships")]

        extension.prose_blocks = prose_blocks  # ty: ignore[unresolved-attribute]
        monkeypatch.setitem(sys.modules, "tooprolix", extension)
        return consulted

    def test_an_importable_tooprolix_is_refused_instead_of_measured(
        self, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
    ) -> None:
        """Without the refusal this returns blocks — old numbers, reported as today's."""
        consulted = self._stale(monkeypatch)
        monkeypatch.setattr(units, "RUNS", {"r": ("r", 1)})
        monkeypatch.setattr(units, "walked_files", lambda corpus_root, root: ["r/a.py"])
        (tmp_path / "r").mkdir()
        (tmp_path / "r/a.py").write_text('"""d"""\n', encoding="utf-8")
        runs = tmp_path / "runs"
        runs.mkdir()
        (runs / "r.json").write_text("{}", encoding="utf-8")

        with pytest.raises(units.StaleExtensionError):
            units.load_blocks(tmp_path, runs)

        assert consulted == [], "the stale extractor was asked for blocks before the run was refused"

    def test_the_refusal_names_the_file_to_delete(self, monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
        """A machine-level residue needs the path, or the reader cannot act on the message."""
        self._stale(monkeypatch)
        runs = tmp_path / "runs"
        runs.mkdir()

        with pytest.raises(units.StaleExtensionError, match="/stale/tooprolix.so"):
            units.load_blocks(tmp_path, runs)

    def test_a_module_that_only_appears_at_import_time_is_still_refused(
        self, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
    ) -> None:
        """
        The guard must grade the import, not a `find_spec` forecast: a stateful finder can answer
        the two differently, so the name must be resolved exactly once.
        """
        consulted: list[str] = []

        class Loader(importlib.abc.Loader):
            def create_module(self, spec: importlib.machinery.ModuleSpec) -> types.ModuleType:
                module = types.ModuleType("tooprolix")
                module.__file__ = "/stale/tooprolix.so"
                module.prose_blocks = lambda path, source: (  # ty: ignore[unresolved-attribute]
                    consulted.append(path),
                    [("docstring", 1, 2, "STALE OUTPUT")],
                )[1]
                return module

            def exec_module(self, module: types.ModuleType) -> None:
                """Nothing to execute: `create_module` already produced the whole fake."""

        class AnswersDifferentlyTheSecondTime(importlib.abc.MetaPathFinder):
            """`None` for the first question asked, a real spec for every one after it."""

            asked = 0

            def find_spec(
                self, name: str, path: object = None, target: object = None
            ) -> importlib.machinery.ModuleSpec | None:
                if name != "tooprolix":
                    return None
                type(self).asked += 1
                if type(self).asked == 1:
                    return None
                return importlib.machinery.ModuleSpec("tooprolix", Loader(), origin="/stale/tooprolix.so")

        finder = AnswersDifferentlyTheSecondTime()
        AnswersDifferentlyTheSecondTime.asked = 0
        monkeypatch.setattr(sys, "meta_path", [finder, *sys.meta_path])
        monkeypatch.setattr(units, "RUNS", {"r": ("r", 1)})
        monkeypatch.setattr(units, "walked_files", lambda corpus_root, root: ["r/a.py"])
        (tmp_path / "r").mkdir()
        (tmp_path / "r/a.py").write_text('"""d"""\n', encoding="utf-8")
        runs = tmp_path / "runs"
        runs.mkdir()
        (runs / "r.json").write_text("{}", encoding="utf-8")

        with pytest.raises((units.StaleExtensionError, ModuleNotFoundError)):
            units.load_blocks(tmp_path, runs)

        assert AnswersDifferentlyTheSecondTime.asked == 1, "the name was resolved more than once"
        assert consulted == [], "the stale extractor produced blocks before the run was refused"

    def test_a_module_with_no_file_is_reported_for_what_it_is(
        self, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
    ) -> None:
        """The repo directory is named `tooprolix`, so a namespace package (no `__file__`) can resolve."""
        package = types.ModuleType("tooprolix")
        package.__path__ = ["/somewhere/on/sys/path/tooprolix"]
        monkeypatch.setitem(sys.modules, "tooprolix", package)
        runs = tmp_path / "runs"
        runs.mkdir()

        with pytest.raises(units.StaleExtensionError, match=r"/somewhere/on/sys/path/tooprolix"):
            units.load_blocks(tmp_path, runs)

    def test_the_entry_point_turns_the_refusal_into_an_exit_code(
        self, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str], tmp_path: Path
    ) -> None:
        self._stale(monkeypatch)
        monkeypatch.setenv("CORPUS_ROOT", str(tmp_path))
        runs = tmp_path / "runs"
        runs.mkdir()

        code = units.main(["--verify", "--runs", str(runs)])

        assert code == 1
        captured = capsys.readouterr()
        assert "/stale/tooprolix.so" in captured.err
        assert captured.out == "", "a table was printed for a run that never loaded a block"

    @pytest.mark.parametrize(
        ("body", "why"),
        [
            ("import sys\nsys.exit(0)\n", "SystemExit is not an Exception, so this exited 0 in silence"),
            ('raise ImportError("dynamic module does not define module export function")\n', "the ABI mismatch"),
            ('raise RuntimeError("libpython not found")\n', "any other init failure"),
        ],
    )
    def test_a_module_that_fails_while_initialising_is_still_something_that_answered(
        self, monkeypatch: pytest.MonkeyPatch, tmp_path: Path, body: str, why: str
    ) -> None:
        """Only `ModuleNotFoundError` for this name means nothing answered; `SystemExit` included."""
        site = tmp_path / "site"
        site.mkdir()
        (site / "tooprolix.py").write_text(body, encoding="utf-8")
        monkeypatch.syspath_prepend(str(site))
        runs = tmp_path / "runs"
        runs.mkdir()

        with pytest.raises(units.StaleExtensionError, match="failed while initialising"):
            units.load_blocks(tmp_path, runs)

    def test_a_missing_dependency_of_a_stale_module_is_not_read_as_a_clean_machine(
        self, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
    ) -> None:
        """A stale module's missing dependency raises `ModuleNotFoundError` too, for another name."""
        site = tmp_path / "site"
        site.mkdir()
        (site / "tooprolix.py").write_text("import a_dependency_that_is_not_installed\n", encoding="utf-8")
        monkeypatch.syspath_prepend(str(site))
        runs = tmp_path / "runs"
        runs.mkdir()

        with pytest.raises(units.StaleExtensionError, match="a_dependency_that_is_not_installed"):
            units.load_blocks(tmp_path, runs)

    def test_with_no_extension_present_the_honest_failure_survives(self, tmp_path: Path) -> None:
        runs = tmp_path / "runs"
        runs.mkdir()

        with pytest.raises(ModuleNotFoundError):
            units.load_blocks(tmp_path, runs)


class TestTheEntryPointRefusesWithoutASubject:
    """The only part of `main` reachable without the extension and the corpus checkouts."""

    def test_an_unset_corpus_root_exits_two_before_anything_is_loaded(
        self, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
    ) -> None:
        monkeypatch.delenv("CORPUS_ROOT", raising=False)

        assert units.main([]) == 2
        captured = capsys.readouterr()
        assert "CORPUS_ROOT" in captured.err
        assert captured.out == "", "a calibration table was printed for a run with no population"
