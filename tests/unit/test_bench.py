"""
Guards for `corpus/bench.py`, the AC3 benchmark harness.

A run that measured nothing (unexpected exit code, no output, missing binary) must stop the
benchmark instead of being timed: the harness this replaced reported a green 5.356 ms on an
always-failing binary.
"""

from __future__ import annotations

import stat
import subprocess
from pathlib import Path

import bench
import pytest

REPO_ROOT: Path = Path(__file__).resolve().parents[2]

#: The shell runners; a substituted binary must reach them as well as `bench.py`.
CORPUS_RUNNERS: tuple[Path, ...] = (REPO_ROOT / "corpus/run_all.sh", REPO_ROOT / "corpus/determinism_check.sh")


def fake(tmp_path: Path, name: str, body: str) -> Path:
    """Write an executable shell stub and return its path."""
    script = tmp_path / name
    script.write_text(f"#!/bin/sh\n{body}\n", encoding="utf-8")
    script.chmod(script.stat().st_mode | stat.S_IEXEC)
    return script


class TestARunThatDidNotMeasureIsFatal:
    """A run that measured nothing must stop the benchmark, not be timed into the median."""

    def test_a_working_binary_is_timed(self, tmp_path: Path) -> None:
        binary = fake(tmp_path, "ok", "echo 'a.py:1: TPX002 …'\nexit 1")
        assert bench.time_run(binary, "root", expect_exit=1) >= 0.0

    def test_an_unexpected_exit_code_aborts(self, tmp_path: Path) -> None:
        binary = fake(tmp_path, "boom", "echo 'a.py:1: TPX002 …'\nexit 2")
        with pytest.raises(RuntimeError, match="exit 2"):
            bench.time_run(binary, "root", expect_exit=1)

    def test_an_always_failing_binary_aborts(self, tmp_path: Path) -> None:
        binary = fake(tmp_path, "false", "exit 127")
        with pytest.raises(RuntimeError, match="exit 127"):
            bench.time_run(binary, "root", expect_exit=1)

    def test_empty_output_aborts(self, tmp_path: Path) -> None:
        binary = fake(tmp_path, "silent", "exit 1")
        with pytest.raises(RuntimeError, match="no output"):
            bench.time_run(binary, "root", expect_exit=1)

    def test_a_missing_binary_aborts(self, tmp_path: Path) -> None:
        with pytest.raises(RuntimeError):
            bench.time_run(tmp_path / "absent", "root", expect_exit=1)


class TestTheBenchmarkStopsWhenARunFails:
    """A raise that does not stop the benchmark is the same defect one frame up."""

    def test_main_returns_non_zero_and_prints_no_timing_row(
        self, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
    ) -> None:
        """
        Pins `main`, not `time_run`: replacing `return 1` with `continue` must turn this red.

        The header always prints, so the evidence is the absence of a data row. The binary goes through
        `TOOPROLIX_BIN`: passed positionally, `main` returns 2 early and the test passes vacuously.
        """
        binary = fake(tmp_path, "false", "exit 127")
        monkeypatch.setenv("CORPUS_ROOT", str(tmp_path))
        monkeypatch.setenv("TOOPROLIX_BIN", str(binary))

        code = bench.main([])

        assert code != 0
        out = capsys.readouterr().out
        assert "ms" not in out, out


class TestTheBenchmarkVerifiesItsSubject:
    """AC3 is a release gate; it must not pass on a tree that is not the corpus."""

    def test_a_subject_whose_findings_differ_from_the_committed_run_aborts(self, tmp_path: Path) -> None:
        """A substituted CORPUS_ROOT of trivial files, every root exit 1."""
        runs = tmp_path / "runs"
        runs.mkdir()
        (runs / "requests.json").write_text(
            '{"schema_version":"1","findings":[{"code":"TPX002","path":"requests/a.py","line":1}]}'
        )
        binary = fake(tmp_path, "other", 'echo \'{"schema_version":"1","findings":[]}\'\nexit 1')

        with pytest.raises(RuntimeError, match="does not match"):
            bench.verify_subject(binary, "requests", "requests", runs, cwd=tmp_path)

    def test_a_subject_matching_the_committed_run_passes(self, tmp_path: Path) -> None:
        document = '{"schema_version":"1","findings":[{"code":"TPX002","path":"requests/a.py"}]}'
        runs = tmp_path / "runs"
        runs.mkdir()
        (runs / "requests.json").write_text(document)
        binary = fake(tmp_path, "same", f"echo '{document}'\nexit 1")

        bench.verify_subject(binary, "requests", "requests", runs, cwd=tmp_path)

    def test_a_missing_run_artifact_aborts(self, tmp_path: Path) -> None:
        runs = tmp_path / "runs"
        runs.mkdir()
        binary = fake(tmp_path, "x", "echo '{}'\nexit 1")

        with pytest.raises(RuntimeError, match="run_all.sh"):
            bench.verify_subject(binary, "requests", "requests", runs, cwd=tmp_path)

    @pytest.mark.parametrize(
        ("recorded", "why"),
        [("{not json at all", "truncated-or-corrupt"), ('{"schema_version":"1"}', "valid-json-without-findings")],
        ids=["malformed", "no-findings-key"],
    )
    def test_an_unreadable_run_artifact_aborts_instead_of_tracebacking(
        self, tmp_path: Path, recorded: str, why: str
    ) -> None:
        """A truncated (killed run) or `findings`-less (schema bump) artifact aborts, not tracebacks."""
        runs = tmp_path / "runs"
        runs.mkdir()
        (runs / "requests.json").write_text(recorded, encoding="utf-8")
        binary = fake(tmp_path, "ok", "echo '{\"findings\":[]}'\nexit 1")

        with pytest.raises(RuntimeError, match="requests.json"):
            bench.verify_subject(binary, "requests", "requests", runs, cwd=tmp_path)


class TestAllThreeRunnersSelectTheBinaryTheSameWay:
    """One mechanism for "which binary is being measured", or a substitution proves nothing."""

    def test_tooprolix_bin_selects_the_binary_when_no_argument_is_given(
        self, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
    ) -> None:
        monkeypatch.setenv("TOOPROLIX_BIN", str(tmp_path / "substituted"))

        assert bench.binary_from() == tmp_path / "substituted"

    def test_the_release_build_is_the_default_when_the_variable_is_unset(self, monkeypatch: pytest.MonkeyPatch) -> None:
        """The fallback is the shell scripts' fallback, so an unset variable means the same tree."""
        monkeypatch.delenv("TOOPROLIX_BIN", raising=False)

        assert bench.binary_from() == REPO_ROOT / "target/release/tooprolix"

    def test_a_relative_tooprolix_bin_is_resolved_against_the_callers_directory(
        self, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
    ) -> None:
        """
        `main` runs with `cwd=CORPUS_ROOT`, so an unresolved relative path would name a different file than
        the shells' `-x` guard judged.
        """
        monkeypatch.chdir(tmp_path)
        monkeypatch.setenv("TOOPROLIX_BIN", "bin/tooprolix")

        assert bench.binary_from() == tmp_path / "bin/tooprolix"

    def test_there_is_no_second_channel_for_choosing_the_binary(
        self, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
    ) -> None:
        """
        A positional argument is REFUSED, so `TOOPROLIX_BIN` is the only way to choose the binary.

        Refused, not ignored: ignoring it would time the default while the operator believed they chose
        another. `CORPUS_ROOT` is set so the exit 2 cannot come from its absence.
        """
        monkeypatch.setenv("CORPUS_ROOT", str(tmp_path))
        monkeypatch.setenv("TOOPROLIX_BIN", str(tmp_path / "from-the-environment"))

        assert bench.main([str(tmp_path / "from-the-argument")]) == 2
        error = capsys.readouterr().err
        assert "takes no arguments" in error, "the refusal must say the positional is not accepted"
        assert "TOOPROLIX_BIN" in error, "the refusal must name the one channel that does work"

    def test_main_itself_measures_the_substituted_binary(
        self, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
    ) -> None:
        """
        Grades the call site, not `binary_from`: the abort must name the substituted path.

        The stub returns no JSON report, which `verify_subject` refuses; no checkouts are involved.
        """
        stub = fake(tmp_path, "substituted", "exit 9")
        monkeypatch.setenv("CORPUS_ROOT", str(tmp_path))
        monkeypatch.setenv("TOOPROLIX_BIN", str(stub))

        assert bench.main([]) != 0
        assert str(stub) in capsys.readouterr().err

    def test_a_tooprolix_bin_that_does_not_exist_aborts_legibly(
        self, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
    ) -> None:
        """
        A typo in `TOOPROLIX_BIN` must produce the harness's own abort, not a traceback.

        `verify_subject` touches the binary before `time_run` does, so it needs its own `OSError` handling.
        """
        monkeypatch.setenv("CORPUS_ROOT", str(tmp_path))
        monkeypatch.setenv("TOOPROLIX_BIN", str(tmp_path / "typo-in-the-path"))

        assert bench.main([]) != 0
        error = capsys.readouterr().err
        assert "BENCHMARK ABORTED" in error
        assert "typo-in-the-path" in error

    @pytest.mark.parametrize("script", CORPUS_RUNNERS, ids=lambda path: path.name)
    def test_the_shell_runners_read_the_same_variable_with_the_same_fallback(self, script: Path) -> None:
        """
        Pins the FALLBACK, which no execution test reaches without a release binary at that path.

        Not sufficient alone: see `TestTheShellRunnersAreProvedByRunningThem`.
        """
        assert 'BINARY="${TOOPROLIX_BIN:-$REPO_ROOT/target/release/tooprolix}"' in script.read_text(encoding="utf-8")

    @pytest.mark.parametrize("script", CORPUS_RUNNERS, ids=lambda path: path.name)
    def test_the_shell_runners_still_parse(self, script: Path) -> None:
        """`bash -n` on two scripts CI never runs (they need the 773 MB corpus), so syntax errors surface now."""
        assert subprocess.run(["bash", "-n", str(script)], capture_output=True, check=False).returncode == 0


class TestTheShellRunnersAreProvedByRunningThem:
    """
    AC3 asks for proof by RUNNING with a substituted binary: a byte assertion survives a rewrite that
    routes the call sites through another variable. The `-x` guard is reached before any corpus work.
    """

    @staticmethod
    def run_script(script: Path, cwd: Path, **env: str) -> subprocess.CompletedProcess[str]:
        """Execute a runner with a minimal environment; `PWD` is left for bash to derive from cwd."""
        return subprocess.run(
            ["bash", str(script)],
            capture_output=True,
            text=True,
            cwd=cwd,
            env={"PATH": "/usr/bin:/bin", **env},
            check=False,
        )

    @pytest.mark.parametrize("script", CORPUS_RUNNERS, ids=lambda path: path.name)
    def test_a_relative_tooprolix_bin_is_resolved_before_it_is_judged(self, script: Path, tmp_path: Path) -> None:
        """
        The guard must judge the SAME file the run executes.

        The guard runs in the caller's cwd and the run inside `cd "$CORPUS_ROOT"`, so a relative path names
        two files. A refusal naming an ABSOLUTE path proves resolution happened before the guard.
        """
        result = self.run_script(script, cwd=tmp_path, CORPUS_ROOT=str(tmp_path), TOOPROLIX_BIN="bin/tooprolix")

        assert result.returncode == 2, result.stderr
        assert str(tmp_path / "bin/tooprolix") in result.stderr, result.stderr

    @pytest.mark.parametrize("script", CORPUS_RUNNERS, ids=lambda path: path.name)
    def test_a_substituted_binary_that_does_not_exist_is_refused_by_name(self, script: Path, tmp_path: Path) -> None:
        """Executing the script proves the variable reaches the guard, not merely that a line exists."""
        absent = tmp_path / "no-such-tooprolix"

        result = self.run_script(script, cwd=tmp_path, CORPUS_ROOT=str(tmp_path), TOOPROLIX_BIN=str(absent))

        assert result.returncode == 2, result.stderr
        assert str(absent) in result.stderr, result.stderr

    def test_determinism_check_executes_the_substituted_binary_and_not_another_one(self, tmp_path: Path) -> None:
        """
        The variable reaches the RUN, not just the guard.

        Only `determinism_check.sh` can be proved this far without the corpus. `run_all.sh` verifies every
        pin first, so its proof stops at the guard: an accepted residual.
        """
        marker = tmp_path / "the-substituted-binary-ran"
        stub = fake(tmp_path, "stub", f'touch "{marker}"\nexit 1')

        self.run_script(
            REPO_ROOT / "corpus/determinism_check.sh", cwd=tmp_path, CORPUS_ROOT=str(tmp_path), TOOPROLIX_BIN=str(stub)
        )

        assert marker.is_file(), "the script got past the guard without ever running TOOPROLIX_BIN"


class TestTheHarnessRefusesToRunWithoutASubject:
    """
    An unset `CORPUS_ROOT` is refused with exit 2, not defaulted to the working directory.

    `CORPUS_ROOT` must sit outside any ancestor `.gitignore`: under this repository's parent, `lib/` is
    ignored and the walk sees 5 of crewAI's 1269 files yet still exits 1 with plausible output.
    """

    def test_an_unset_corpus_root_exits_two_and_times_nothing(
        self, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
    ) -> None:
        monkeypatch.delenv("CORPUS_ROOT", raising=False)

        assert bench.main([]) == 2
        captured = capsys.readouterr()
        assert "CORPUS_ROOT" in captured.err
        assert captured.out == "", "a timing table was printed for a run that never had a subject"
