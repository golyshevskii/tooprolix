"""
Guards for `scripts/coverage_report.py`, which reads a coverage report and refuses to believe it if
it did not measure what it claims.

Three ways it can lie, each tested: overstating (truncation, never rounding up), disagreeing with
the tool (fields read from captured real reports), and a true number over the wrong denominator
(the expected file set is walked, never listed).

Run: make test
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path
from typing import Any

import pytest
from coverage_report import (
    PYTHON_REPORT_FORMAT,
    RUST_REPORT_FORMAT,
    _defines_functions,
    format_percent,
    measurable_source_files,
    percent_from_report,
    verify_report_measured_the_source_tree,
)

REPO_ROOT = Path(__file__).resolve().parents[2]


def python_report(files: set[str], *, branch: bool = True) -> dict[str, Any]:
    """Build a coverage.py report shell that claims to have measured exactly `files`."""
    return {
        "meta": {"version": "7.15.2", "branch_coverage": branch},
        "files": {name: {} for name in sorted(files)},
        "totals": {"percent_covered": 52.37203495630462},
    }


def rust_report(files: set[str], root: Path = REPO_ROOT) -> dict[str, Any]:
    """Build a cargo-llvm-cov report shell that claims to have measured exactly `files`."""
    return {
        "data": [
            {
                "files": [{"filename": str(root / name)} for name in sorted(files)],
                "totals": {"lines": {"percent": 98.07146908678389}},
            }
        ],
        "type": "llvm.coverage.json.export",
        "version": "3.1.0",
    }


def instrumentable_rust_sources(root: Path = REPO_ROOT) -> set[str]:
    """Rust sources an honest llvm-cov report lists: the walked set minus files with no function."""
    return {name for name in measurable_source_files(root, RUST_REPORT_FORMAT) if _defines_functions(root, name)}


def fake_crate(root: Path, sources: dict[str, str]) -> None:
    """Lay out a throwaway `src/` tree."""
    for name, body in sources.items():
        path = root / "src" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(body, encoding="utf-8")


class TestThePercentageIsNeverRoundedUp:
    """Truncation toward zero at one decimal."""

    @pytest.mark.parametrize(
        "measured,printed",
        [
            # Half-up agrees here; the rows below catch a rounding change.
            (98.07, "98.0%"),
            # Half-up would print `83.9%`.
            (83.87096774193549, "83.8%"),
            # Only genuine full coverage may print `100.0%`.
            (99.96, "99.9%"),
            (100.0, "100.0%"),
            # 83.9 * 10 == 838.9999999999999, so int(pct * 10) would print `83.8%`.
            (83.9, "83.9%"),
            (0.0, "0.0%"),
        ],
    )
    def test_the_printed_percentage(self, measured: float, printed: str) -> None:
        assert format_percent(measured) == printed


class TestThePercentageComesFromTheCoverageTool:
    """Fed fragments captured from the real tools, so reading the wrong field fails."""

    def test_it_reads_total_line_coverage_from_a_cargo_llvm_cov_report(self, tmp_path: Path) -> None:
        # Totals block of `cargo llvm-cov --summary-only --json`, verbatim. Every sibling of
        # `lines.percent` is a plausible wrong answer with a different value.
        report = tmp_path / "llvm-cov.json"
        report.write_text(
            json.dumps(
                {
                    "data": [
                        {
                            "totals": {
                                "branches": {"count": 0, "covered": 0, "notcovered": 0, "percent": 0},
                                "functions": {"count": 354, "covered": 341, "percent": 96.32768361581921},
                                "instantiations": {"count": 555, "covered": 461, "percent": 83.06306306306305},
                                "lines": {"count": 3526, "covered": 3458, "percent": 98.07146908678389},
                                "mcdc": {"count": 0, "covered": 0, "notcovered": 0, "percent": 0},
                                "regions": {
                                    "count": 5612,
                                    "covered": 5497,
                                    "notcovered": 115,
                                    "percent": 97.95081967213115,
                                },
                            }
                        }
                    ],
                    "type": "llvm.coverage.json.export",
                    "version": "3.1.0",
                }
            ),
            encoding="utf-8",
        )

        assert percent_from_report(report, RUST_REPORT_FORMAT) == pytest.approx(98.07146908678389)

    def test_it_reads_the_total_percentage_from_a_coverage_py_report(self, tmp_path: Path) -> None:
        # Totals block of `coverage json`, verbatim. Only `percent_covered` is 52.37: the rest are
        # pre-rounded strings or statement-only / branch-only figures.
        report = tmp_path / "coverage.json"
        report.write_text(
            json.dumps(
                {
                    "meta": {"version": "7.15.2", "branch_coverage": True},
                    "files": {},
                    "totals": {
                        "covered_lines": 615,
                        "num_statements": 1156,
                        "percent_covered": 52.37203495630462,
                        "percent_covered_display": "52",
                        "missing_lines": 541,
                        "excluded_lines": 0,
                        "percent_statements_covered": 53.200692041522494,
                        "percent_statements_covered_display": "53",
                        "num_branches": 446,
                        "num_partial_branches": 20,
                        "covered_branches": 224,
                        "missing_branches": 222,
                        "percent_branches_covered": 50.224215246636774,
                        "percent_branches_covered_display": "50",
                    },
                }
            ),
            encoding="utf-8",
        )

        assert percent_from_report(report, PYTHON_REPORT_FORMAT) == pytest.approx(52.37203495630462)

    def test_a_report_without_the_totals_it_needs_is_fatal(self, tmp_path: Path) -> None:
        # A schema change must fail, not read as 0% coverage.
        report = tmp_path / "coverage.json"
        report.write_text(json.dumps({"totals": {}}), encoding="utf-8")

        with pytest.raises(KeyError):
            percent_from_report(report, PYTHON_REPORT_FORMAT)


class TestTheReportIsGradedNotJustRead:
    """Each case is a plausible report over the wrong denominator. The expected set is walked, not listed."""

    def test_the_walked_set_is_the_corpus_sources_and_excludes_the_data_trees(self) -> None:
        walked = measurable_source_files(REPO_ROOT, PYTHON_REPORT_FORMAT)

        # Properties, not names, so a new source file does not break it.
        assert walked, "walked no Python sources at all"
        for name in walked:
            assert (REPO_ROOT / name).is_file()
            assert name.startswith(("corpus/", "scripts/"))
            assert not name.startswith(("corpus/checkouts/", "corpus/fixtures/"))
        # It exists, so its absence proves the exclusion, not an empty walk.
        assert (REPO_ROOT / "corpus/fixtures/sample.py").is_file()
        assert "corpus/fixtures/sample.py" not in walked

    def test_the_release_scripts_are_in_the_denominator(self) -> None:
        """`scripts/` is release-critical Python and has in-process unit tests, so it is attributable."""
        walked = measurable_source_files(REPO_ROOT, PYTHON_REPORT_FORMAT)
        on_disk = {path.name for path in (REPO_ROOT / "scripts").glob("*.py")}

        assert on_disk, "scripts/ holds no Python at all"
        assert {f"scripts/{name}" for name in on_disk} <= walked

    def test_a_report_that_measured_the_whole_tree_is_accepted(self) -> None:
        walked = measurable_source_files(REPO_ROOT, PYTHON_REPORT_FORMAT)

        verify_report_measured_the_source_tree(python_report(walked), PYTHON_REPORT_FORMAT, REPO_ROOT)

    def test_a_source_file_missing_from_the_report_is_fatal(self) -> None:
        # A file coverage.py never discovered leaves the denominator and the percentage rises.
        walked = measurable_source_files(REPO_ROOT, PYTHON_REPORT_FORMAT)
        dropped = min(walked)

        with pytest.raises(ValueError, match=r"never measured.*" + dropped):
            verify_report_measured_the_source_tree(python_report(walked - {dropped}), PYTHON_REPORT_FORMAT, REPO_ROOT)

    def test_a_report_measuring_the_tests_themselves_is_fatal(self) -> None:
        # Otherwise the figure climbs whenever test code is written.
        walked = measurable_source_files(REPO_ROOT, PYTHON_REPORT_FORMAT)

        with pytest.raises(ValueError, match=r"measured files outside.*tests/unit/test_measure\.py"):
            verify_report_measured_the_source_tree(
                python_report(walked | {"tests/unit/test_measure.py"}), PYTHON_REPORT_FORMAT, REPO_ROOT
            )

    def test_branch_coverage_switched_off_is_fatal(self) -> None:
        # Statement-only coverage measures less and reports more.
        walked = measurable_source_files(REPO_ROOT, PYTHON_REPORT_FORMAT)

        with pytest.raises(ValueError, match="branch coverage"):
            verify_report_measured_the_source_tree(python_report(walked, branch=False), PYTHON_REPORT_FORMAT, REPO_ROOT)

    def test_a_rust_report_measuring_something_outside_src_is_fatal(self) -> None:
        measured = instrumentable_rust_sources()

        assert measured, "walked no Rust sources at all"
        verify_report_measured_the_source_tree(rust_report(measured), RUST_REPORT_FORMAT, REPO_ROOT)

        with pytest.raises(ValueError, match=r"measured files outside.*tests/cli\.rs"):
            verify_report_measured_the_source_tree(
                rust_report(measured | {"tests/cli.rs"}), RUST_REPORT_FORMAT, REPO_ROOT
            )

    def test_a_rust_source_file_with_no_instrumentable_code_may_be_absent(self) -> None:
        """
        llvm-cov emits no entry for a file with nothing to instrument (`src/detect.rs` is only
        `pub mod` lines). coverage.py reports unexecuted files at 0%, so there every file stays
        required.
        """
        detect = (REPO_ROOT / "src/detect.rs").read_text(encoding="utf-8")

        assert "pub mod " in detect
        # The guard's own predicate, not a substring that could disagree with it.
        assert not _defines_functions(REPO_ROOT, "src/detect.rs")

        walked = measurable_source_files(REPO_ROOT, RUST_REPORT_FORMAT)
        assert "src/detect.rs" in walked
        assert "src/detect.rs" not in instrumentable_rust_sources()

        verify_report_measured_the_source_tree(
            rust_report(instrumentable_rust_sources()), RUST_REPORT_FORMAT, REPO_ROOT
        )


class TestAMissingRustFileIsOnlyExcusedWhenThereIsNothingToInstrument:
    """
    A missing `.rs` that defines functions is orphaned or feature-gated, which no cargo tool
    notices. A throwaway crate keeps the case independent of this repository's sources.
    """

    @pytest.mark.parametrize(
        "body",
        [
            "pub fn one() {}\n",
            # `cargo fmt` does not walk an orphaned file, so it may stay unformatted.
            "pub fn\nrelease_gate() {}\n",
            "pub fn\trelease_gate() {}\n",
        ],
        ids=["space", "newline", "tab"],
    )
    def test_the_separator_after_fn_is_any_whitespace(self, tmp_path: Path, body: str) -> None:
        fake_crate(tmp_path, {"lib.rs": "pub fn go() {}\n", "orphan.rs": body})

        with pytest.raises(ValueError, match=r"never measured.*src/orphan\.rs"):
            verify_report_measured_the_source_tree(
                rust_report({"src/lib.rs"}, root=tmp_path), RUST_REPORT_FORMAT, tmp_path
            )

    def test_a_file_with_no_functions_may_be_absent(self, tmp_path: Path) -> None:
        fake_crate(tmp_path, {"lib.rs": "pub mod wiring;\npub fn go() {}\n", "wiring.rs": "pub mod a;\npub mod b;\n"})
        walked = measurable_source_files(tmp_path, RUST_REPORT_FORMAT)

        assert walked == {"src/lib.rs", "src/wiring.rs"}

        verify_report_measured_the_source_tree(rust_report({"src/lib.rs"}, root=tmp_path), RUST_REPORT_FORMAT, tmp_path)

    def test_a_file_that_defines_functions_may_not_be_absent(self, tmp_path: Path) -> None:
        fake_crate(tmp_path, {"lib.rs": "pub fn go() {}\n", "orphan.rs": "pub fn one() {}\npub fn two() {}\n"})

        with pytest.raises(ValueError, match=r"never measured.*src/orphan\.rs"):
            verify_report_measured_the_source_tree(
                rust_report({"src/lib.rs"}, root=tmp_path), RUST_REPORT_FORMAT, tmp_path
            )

    def test_a_file_with_no_functions_may_not_be_measured_either(self, tmp_path: Path) -> None:
        """
        A stale object can add phantom records under a real filename with no function in it.

        Closes that instance only: a phantom under a function-bearing file still passes (see the
        comment on the check in `scripts/coverage_report.py`).
        """
        fake_crate(tmp_path, {"lib.rs": "pub mod wiring;\n", "wiring.rs": "pub fn one() {}\n"})

        with pytest.raises(ValueError, match=r"no function.*src/lib\.rs"):
            verify_report_measured_the_source_tree(
                rust_report({"src/lib.rs", "src/wiring.rs"}, root=tmp_path), RUST_REPORT_FORMAT, tmp_path
            )


class TestTheGuardIsWiredIntoTheEntryPoint:
    """
    Runs the script as the Makefile does, so `main` must still call the guard, and before printing:
    a non-zero exit does not un-print a number.
    """

    def run_script(self, report: dict[str, Any], tmp_path: Path) -> subprocess.CompletedProcess[str]:
        report_path = tmp_path / "report.json"
        report_path.write_text(json.dumps(report), encoding="utf-8")
        return subprocess.run(
            [
                sys.executable,
                str(REPO_ROOT / "scripts" / "coverage_report.py"),
                "--report",
                str(report_path),
                "--format",
                PYTHON_REPORT_FORMAT,
            ],
            capture_output=True,
            text=True,
            cwd=REPO_ROOT,
            check=False,
        )

    def test_an_honest_report_is_accepted_and_the_percentage_is_printed(self, tmp_path: Path) -> None:
        walked = measurable_source_files(REPO_ROOT, PYTHON_REPORT_FORMAT)

        result = self.run_script(python_report(walked), tmp_path)

        assert result.returncode == 0, result.stderr
        assert result.stdout.strip() == "python coverage: 52.3%"

    def test_a_rejected_report_exits_non_zero_and_prints_nothing(self, tmp_path: Path) -> None:
        walked = measurable_source_files(REPO_ROOT, PYTHON_REPORT_FORMAT)

        result = self.run_script(python_report(walked, branch=False), tmp_path)

        assert result.returncode != 0
        assert "branch coverage" in result.stderr
        assert result.stdout == "", "a percentage was printed from a report the guard rejected"


class TestTheTwoStatementsOfTheExclusionContractHaveTheSameShape:
    """
    `omit` in pyproject excludes only the top-level `corpus/checkouts/*` and `corpus/fixtures/*`;
    the walker must match, or a nested `fixtures/` of production code is refused as test data.
    """

    def test_only_the_top_level_data_trees_are_excluded(self, tmp_path: Path) -> None:
        corpus = tmp_path / "corpus"
        for name in ["real.py", "fixtures/oracle.py", "checkouts/vendor/mod.py", "pkg/fixtures/helper.py"]:
            path = corpus / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("x = 1\n", encoding="utf-8")

        walked = measurable_source_files(tmp_path, PYTHON_REPORT_FORMAT)

        assert walked == {"corpus/real.py", "corpus/pkg/fixtures/helper.py"}
