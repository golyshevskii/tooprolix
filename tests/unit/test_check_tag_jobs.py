"""
The publish precondition: every expected job of a `v*` tag ran, and every one RAW-concluded success.

Each test names a way a weaker check passes while the guarantee is broken.
"""

from __future__ import annotations

import json
import shlex
from pathlib import Path
from typing import Any

import check_tag_jobs
import pytest
from check_tag_jobs import main

TAG_SHA: str = "a1" * 20
OTHER_SHA: str = "b2" * 20
TAG_NAME: str = "v0.4.8"

#: A tag fires two workflows; `CI` is the one most tests need.
WORKFLOW: str = "CI"

#: A tag run in which everything the manifest names ran and succeeded.
COMPLETE: tuple[tuple[str, str], ...] = (
    ("ci-python", "success"),
    ("ci-rust", "success"),
    ("cargo-doc", "success"),
    ("ci-required", "success"),
)


def concluding(name: str, conclusion: Any) -> tuple[tuple[str, Any], ...]:
    """
    Return `COMPLETE` with exactly one job's conclusion replaced, by name.

    Replacing by index would also drop a job, so the test would go red via set equality instead.
    """
    replaced = tuple((job, conclusion if job == name else result) for job, result in COMPLETE)
    assert replaced != COMPLETE, f"{name} is not in COMPLETE, so this fixture mutates nothing"
    return replaced


def payload(
    path: Path,
    jobs: tuple[tuple[str, Any], ...],
    *,
    head_sha: str | None = TAG_SHA,
    head_branch: str | None = TAG_NAME,
    workflow_name: str = WORKFLOW,
    run_id: int | None = 111,
    run_attempt: int | None = 1,
) -> Path:
    """Write a file shaped like `gh api repos/…/actions/runs/<id>/jobs` — the real field set."""
    entries: list[dict[str, Any]] = []
    for name, conclusion in jobs:
        entry: dict[str, Any] = {"name": name, "conclusion": conclusion, "workflow_name": workflow_name}
        if head_sha is not None:
            entry["head_sha"] = head_sha
        if head_branch is not None:
            entry["head_branch"] = head_branch
        if run_id is not None:
            entry["run_id"] = run_id
        if run_attempt is not None:
            entry["run_attempt"] = run_attempt
        entries.append(entry)
    path.write_text(json.dumps({"total_count": len(entries), "jobs": entries}), encoding="utf-8")
    return path


def manifest(path: Path, names: tuple[str, ...], workflow: str = WORKFLOW) -> Path:
    """Write the sectioned expectation: a `[workflow name]` header, then its job names."""
    body = f"[{workflow}]\n" + "".join(f"{name}\n" for name in names) if names else ""
    path.write_text("# the tracked expectation\n" + body, encoding="utf-8")
    return path


def grade(
    tmp_path: Path,
    jobs: tuple[tuple[str, Any], ...],
    expected: tuple[str, ...],
    *,
    tag_sha: str = TAG_SHA,
    tag_name: str = TAG_NAME,
    expected_workflow: str = WORKFLOW,
    publish_conclusions: tuple[Any, ...] = (None,),
    postupload: bool = False,
    **payload_kwargs: Any,
) -> int:
    inputs = [str(payload(tmp_path / "jobs.json", jobs, **payload_kwargs))]
    if publish_conclusions:
        publish_binding = {key: payload_kwargs[key] for key in ("head_sha", "head_branch") if key in payload_kwargs}
        inputs.append(
            str(
                payload(
                    tmp_path / "publish.json",
                    tuple(("Publish to PyPI", conclusion) for conclusion in publish_conclusions),
                    workflow_name="Build artifacts",
                    run_id=222,
                    **publish_binding,
                )
            )
        )
    argv = [
        *inputs,
        "--manifest",
        str(manifest(tmp_path / "expected.txt", expected, expected_workflow)),
        "--tag-sha",
        tag_sha,
        "--tag-name",
        tag_name,
    ]
    if postupload:
        argv.append("--postupload")
    return main(argv)


def names() -> tuple[str, ...]:
    return tuple(name for name, _ in COMPLETE)


def test_a_tag_whose_every_expected_job_succeeded_is_publishable(tmp_path: Path) -> None:
    """The baseline the mutations below break — without it, a check that always fails looks correct."""
    assert grade(tmp_path, COMPLETE, names()) == 0


def test_a_cancelled_job_blocks_publication(tmp_path: Path) -> None:
    """`cancelled` is not a failure, and still not a pass."""
    assert grade(tmp_path, concluding("ci-python", "cancelled"), names()) == 1


def test_a_skipped_job_blocks_publication(tmp_path: Path) -> None:
    """A path filter or job `if:` yields a non-failure over work that never ran."""
    assert grade(tmp_path, concluding("ci-rust", "skipped"), names()) == 1


def test_an_expected_job_that_never_ran_blocks_publication(tmp_path: Path) -> None:
    """Set equality, never "contains": a job deleted from CI leaves the rest green."""
    assert grade(tmp_path, COMPLETE[1:], names()) == 1


def test_an_empty_expectation_blocks_publication(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    """
    Set equality over nothing verifies nothing. The message is asserted because the payload reader
    also refuses a run with no jobs.
    """
    assert grade(tmp_path, (), ()) == 1
    assert "expects no jobs at all" in capsys.readouterr().err


def test_an_unexpected_job_blocks_publication(tmp_path: Path) -> None:
    """A superset fails like a subset: an undeclared job means a stale manifest or a foreign workflow."""
    assert grade(tmp_path, (*COMPLETE, ("mystery", "success")), names()) == 1


def test_a_duplicate_prerequisite_job_blocks_publication(tmp_path: Path) -> None:
    """Set equality must not collapse two observations of the same job into one."""
    assert grade(tmp_path, (*COMPLETE, ("ci-python", "success")), names()) == 1


@pytest.mark.parametrize("conclusion", ["success", "failure", "cancelled"])
def test_preapproval_requires_exactly_one_pending_publish_job(tmp_path: Path, conclusion: str) -> None:
    assert grade(tmp_path, COMPLETE, names(), publish_conclusions=(conclusion,)) == 1


@pytest.mark.parametrize("postupload", [False, True])
def test_each_phase_refuses_an_absent_publish_job(tmp_path: Path, postupload: bool) -> None:
    assert grade(tmp_path, COMPLETE, names(), publish_conclusions=(), postupload=postupload) == 1


@pytest.mark.parametrize(("conclusion", "postupload"), [(None, False), ("success", True)])
def test_each_phase_refuses_duplicate_publish_jobs(tmp_path: Path, conclusion: Any, postupload: bool) -> None:
    assert grade(tmp_path, COMPLETE, names(), publish_conclusions=(conclusion, conclusion), postupload=postupload) == 1


def test_postupload_requires_the_same_publish_job_to_have_succeeded(tmp_path: Path) -> None:
    assert grade(tmp_path, COMPLETE, names(), publish_conclusions=("success",), postupload=True) == 0


@pytest.mark.parametrize("conclusion", [None, "failure", "cancelled"])
def test_postupload_refuses_a_publish_job_without_raw_success(tmp_path: Path, conclusion: Any) -> None:
    assert grade(tmp_path, COMPLETE, names(), publish_conclusions=(conclusion,), postupload=True) == 1


def test_the_environment_gated_publish_job_is_not_a_circular_preapproval_requirement(tmp_path: Path) -> None:
    """The manifest can be approved while Publish is waiting and therefore has no conclusion."""
    ci = payload(tmp_path / "ci.json", COMPLETE, run_id=111)
    artifact_names = (
        "sdist (+ the wheel built from it)",
        "wheel linux-x86_64",
        "wheel macos-arm64",
        "wheel windows-x86_64",
        "PyPI release manifest",
    )
    artifacts = payload(
        tmp_path / "artifacts.json",
        (*((name, "success") for name in artifact_names), ("Publish to PyPI", None)),
        workflow_name="Build artifacts",
        run_id=222,
    )
    expectation = tmp_path / "expected.txt"
    expectation.write_text(
        "[CI]\n"
        + "".join(f"{name}\n" for name in names())
        + "[Build artifacts]\n"
        + "".join(f"{name}\n" for name in artifact_names),
        encoding="utf-8",
    )

    assert (
        main([str(ci), str(artifacts), "--manifest", str(expectation), "--tag-sha", TAG_SHA, "--tag-name", TAG_NAME])
        == 0
    )


def test_only_the_named_publish_job_is_exempt_from_preapproval_success(tmp_path: Path) -> None:
    """Any other pending or unexpected job still fails closed."""
    assert grade(tmp_path, (*COMPLETE, ("publish-lookalike", None)), names()) == 1


def test_a_job_that_has_not_finished_blocks_publication(tmp_path: Path) -> None:
    """A running job reports `conclusion: null`, and "not yet failed" is not "succeeded"."""
    assert grade(tmp_path, concluding("ci-python", None), names()) == 1


# ---------------------------------------------------------------------------------------------
# The binding to the tag. Without it the check grades a shape any green run has.
# ---------------------------------------------------------------------------------------------


def test_a_run_of_another_commit_blocks_publication(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    """Every expected job succeeded, but in a run of another commit."""
    assert grade(tmp_path, COMPLETE, names(), head_sha=OTHER_SHA) == 1
    assert OTHER_SHA in capsys.readouterr().err


def test_a_payload_that_names_no_commit_at_all_blocks_publication(tmp_path: Path) -> None:
    """A missing `head_sha` is "not the tag", never "nothing to object to"."""
    assert grade(tmp_path, COMPLETE, names(), head_sha=None) == 1


def test_a_payload_stitched_from_two_runs_blocks_publication(tmp_path: Path) -> None:
    """Pooling runs would let a green job from another run stand in for a missing one."""

    def job(name: str, run_id: int) -> dict[str, Any]:
        return {
            "name": name,
            "conclusion": "success",
            "workflow_name": WORKFLOW,
            "head_sha": TAG_SHA,
            "head_branch": TAG_NAME,
            "run_id": run_id,
            "run_attempt": 1,
        }

    stitched = tmp_path / "jobs.json"
    stitched.write_text(json.dumps({"jobs": [job("ci-python", 111), job("ci-rust", 222)]}), encoding="utf-8")
    expectation = manifest(tmp_path / "e.txt", ("ci-python", "ci-rust"))

    assert main([str(stitched), "--manifest", str(expectation), "--tag-sha", TAG_SHA, "--tag-name", TAG_NAME]) == 1


def test_a_run_of_another_workflow_blocks_publication(tmp_path: Path) -> None:
    """The right commit and job names do not establish that the tag-push workflows ran."""
    assert grade(tmp_path, COMPLETE, names(), workflow_name="Some other workflow") == 1


def test_a_run_of_a_branch_at_the_same_commit_blocks_publication(tmp_path: Path) -> None:
    """On a real tag-push run `head_branch` is the tag; a branch at the same commit is not."""
    assert grade(tmp_path, COMPLETE, names(), head_branch="main") == 1


@pytest.mark.parametrize("given", ["", "0.4.8", "release-v0.4.8"])
def test_a_tag_name_that_is_not_a_v_tag_is_refused(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], given: str
) -> None:
    """`v*` is the pattern both workflows trigger on, so anything else is not a tag they ran for."""
    assert grade(tmp_path, COMPLETE, names(), tag_name=given) == 1
    assert "--tag-name" in capsys.readouterr().err


def test_a_manifest_listing_a_job_before_any_workflow_header_is_refused(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """
    An orphan job must not attach to the next section. The message is asserted because set
    equality would fail anyway.
    """
    broken = tmp_path / "expected.txt"
    broken.write_text("ci-python\n[CI]\nci-rust\n", encoding="utf-8")
    jobs = payload(tmp_path / "jobs.json", COMPLETE)

    assert main([str(jobs), "--manifest", str(broken), "--tag-sha", TAG_SHA, "--tag-name", TAG_NAME]) == 1
    assert "before any [workflow name] header" in capsys.readouterr().err


def test_a_payload_that_names_no_run_blocks_publication(tmp_path: Path) -> None:
    """A job that cannot be tied to a run cannot be tied to the tag's run either."""
    assert grade(tmp_path, COMPLETE, names(), run_id=None) == 1


@pytest.mark.parametrize("given", ["", "a1a1a1a", "not-a-sha", "A1" * 20])
def test_a_tag_sha_that_is_not_a_full_commit_is_refused(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], given: str
) -> None:
    """
    The message is asserted: without the shape check the `head_sha` comparison fails instead,
    blaming the run for a fault in the argument.
    """
    assert grade(tmp_path, COMPLETE, names(), tag_sha=given) == 1
    assert "--tag-sha" in capsys.readouterr().err


def test_the_documented_runbook_command_parses(tmp_path: Path) -> None:
    """
    The module docstring is the runbook. Exit 1 means argparse accepted the documented arguments and
    the missing payloads were refused; exit 2 would mean the arguments are wrong.
    """
    documented = next(
        line.strip() for line in (check_tag_jobs.__doc__ or "").splitlines() if "check_tag_jobs.py --" in line
    )
    argv = [
        TAG_SHA if token.startswith("$(") else token
        for token in shlex.split(documented.replace("$(git rev-parse v0.4.8^{commit})", "$(sha)"))
    ][2:]

    assert main(argv) == 1, "the documented command must be refused on its missing payloads, not on its arguments"


def test_the_documented_postupload_command_uses_the_same_verifier() -> None:
    documented = [
        line.strip() for line in (check_tag_jobs.__doc__ or "").splitlines() if "check_tag_jobs.py --" in line
    ]

    assert len(documented) == 2
    assert "--postupload" not in documented[0]
    assert "--postupload" in documented[1]


def test_a_missing_manifest_blocks_publication(tmp_path: Path) -> None:
    """A guard that cannot find its expectation must refuse, not default to expecting nothing."""
    jobs = payload(tmp_path / "jobs.json", COMPLETE)
    assert (
        main([str(jobs), "--manifest", str(tmp_path / "absent.txt"), "--tag-sha", TAG_SHA, "--tag-name", TAG_NAME]) == 1
    )


@pytest.mark.parametrize(
    ("document", "diagnosis"),
    [
        ('{"message": "Not Found"}', "is not an"),
        ('{"jobs": null}', "is not an"),
        ("[1, 2]", "is not an"),
        ('{"jobs": ["ci-python"]}', "not an object"),
        ("[]", "no job was read"),
    ],
)
def test_a_payload_that_is_not_a_jobs_response_blocks_publication(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], document: str, diagnosis: str
) -> None:
    """
    An API error body (`{"message": "Not Found"}`) or empty document is not "no jobs, nothing wrong".
    The message is asserted because set equality would fail anyway.
    """
    broken = tmp_path / "jobs.json"
    broken.write_text(document, encoding="utf-8")

    argv = [
        str(broken),
        "--manifest",
        str(manifest(tmp_path / "expected.txt", ("ci-python",))),
        "--tag-sha",
        TAG_SHA,
        "--tag-name",
        TAG_NAME,
    ]
    assert main(argv) == 1
    assert diagnosis in capsys.readouterr().err


def test_one_workflow_stitched_from_the_files_of_two_runs_blocks_publication(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """One file per run is not enough: a green job of an older run could come in a file of its own."""
    older = payload(tmp_path / "older.json", (("ci-python", "success"),), run_id=111)
    newer = payload(tmp_path / "newer.json", (("ci-rust", "success"),), run_id=333)
    publish = payload(
        tmp_path / "publish.json", (("Publish to PyPI", None),), workflow_name="Build artifacts", run_id=222
    )
    expectation = manifest(tmp_path / "e.txt", ("ci-python", "ci-rust"))
    files = [str(older), str(newer), str(publish)]

    assert main([*files, "--manifest", str(expectation), "--tag-sha", TAG_SHA, "--tag-name", TAG_NAME]) == 1
    assert "CI mixes 2 different run/attempt pairs" in capsys.readouterr().err


def test_the_two_workflows_a_tag_fires_are_graded_together(tmp_path: Path) -> None:
    """The expectation spans both runs, so both payloads must be given at once."""
    ci = payload(tmp_path / "ci.json", COMPLETE, run_id=111)
    artifacts = payload(
        tmp_path / "artifacts.json",
        (("wheel macos-arm64", "success"), ("Publish to PyPI", None)),
        workflow_name="Build artifacts",
        run_id=222,
    )
    expectation = tmp_path / "expected.txt"
    expectation.write_text(
        "[CI]\n" + "".join(f"{name}\n" for name in names()) + "[Build artifacts]\nwheel macos-arm64\n", encoding="utf-8"
    )

    assert (
        main([str(ci), str(artifacts), "--manifest", str(expectation), "--tag-sha", TAG_SHA, "--tag-name", TAG_NAME])
        == 0
    )
