"""
Refuse to approve publication of a `v*` tag unless every expected job of that tag raw-concluded
`success`.

Jobs are compared by set equality with `.github/expected-tag-jobs.txt`; each must report the tag's
SHA and name, from one run attempt. `Build artifacts / Publish to PyPI` is required once: pending
before approval, `success` with `--postupload`. Not established: what checkout materialised, the
run's event, the payload's authenticity.

Usage, once per tag, before approving the `pypi` environment (a test parses these lines):

    gh api repos/golyshevskii/tooprolix/actions/runs/<ci-run>/jobs --paginate > ci.json
    gh api repos/golyshevskii/tooprolix/actions/runs/<artifact-run>/jobs --paginate > artifacts.json
    python scripts/check_tag_jobs.py --tag-sha $(git rev-parse v0.4.8^{commit}) --tag-name v0.4.8 ci.json artifacts.json

After upload, regrade in postupload mode:

    gh api repos/golyshevskii/tooprolix/actions/runs/<artifact-run>/jobs --paginate > artifacts-after.json
    python scripts/check_tag_jobs.py --postupload --tag-sha $(git rev-parse v0.4.8^{commit}) --tag-name v0.4.8 ci.json artifacts-after.json
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections import Counter
from pathlib import Path
from typing import Any

#: A data file, not a constant here, so shrinking it shows up as a reviewable diff.
DEFAULT_MANIFEST: Path = Path(__file__).parents[1] / ".github" / "expected-tag-jobs.txt"

#: Anything else, including `cancelled`, `skipped` and null (still running), blocks.
SUCCESS: str = "success"

#: Waits on the approval this script informs, so requiring its success before approval would be circular.
PUBLISH_JOB: tuple[str, str] = ("Build artifacts", "Publish to PyPI")


class TagJobsError(AssertionError):
    """The tag's jobs are not the jobs that were promised, or did not all succeed."""


def read_manifest(path: Path) -> set[tuple[str, str]]:
    """
    Read the expected `(workflow name, job name)` pairs, ignoring blank lines and `#` comments.

    The workflow half stops a foreign workflow with the same job names from satisfying it. An empty
    manifest is refused, since set equality against nothing verifies nothing.
    """
    if not path.is_file():
        raise TagJobsError(f"no expected-job manifest at {path}")
    expected: set[tuple[str, str]] = set()
    workflow: str | None = None
    for line in path.read_text(encoding="utf-8").splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if section := re.fullmatch(r"\[(?P<workflow>.+)\]", stripped):
            workflow = section.group("workflow")
            continue
        if workflow is None:
            raise TagJobsError(f"{path} lists {stripped!r} before any [workflow name] header")
        expected.add((workflow, stripped))
    if not expected:
        raise TagJobsError(f"{path} expects no jobs at all, so it would be satisfied by a run that did nothing")
    return expected


def read_jobs(paths: list[Path]) -> list[dict[str, Any]]:
    """
    Collect the job objects out of one or more `actions/runs/<id>/jobs` payloads.

    Accepts the two shapes `gh api` produces: one response object, or a list from `--paginate --slurp`.
    Anything else (e.g. `{"message": "Not Found"}` for a wrong run id) is refused.
    """
    if not paths:
        raise TagJobsError("no run payloads given, so there is nothing to grade")
    collected: list[dict[str, Any]] = []
    for path in paths:
        if not path.is_file():
            raise TagJobsError(f"no such run payload: {path}")
        document: Any = json.loads(path.read_text(encoding="utf-8"))
        pages: list[Any] = document if isinstance(document, list) else [document]
        from_this_file: list[dict[str, Any]] = []
        for page in pages:
            if not isinstance(page, dict) or not isinstance(page.get("jobs"), list):
                raise TagJobsError(f"{path} is not an `actions/runs/<id>/jobs` response")
            for job in page["jobs"]:
                if not isinstance(job, dict):
                    raise TagJobsError(f"{path} holds a job entry that is not an object: {job!r}")
                from_this_file.append(job)
        # One file is one run attempt: a stitched file would let a green job from another run stand in.
        identities = {(job.get("run_id"), job.get("run_attempt")) for job in from_this_file}
        if len(identities) > 1:
            raise TagJobsError(f"{path} mixes {len(identities)} different run/attempt pairs: {sorted(identities)}")
        if identities and None in next(iter(identities)):
            raise TagJobsError(f"{path} reports no run_id/run_attempt, so its jobs cannot be tied to one run")
        collected.extend(from_this_file)
    if not collected:
        raise TagJobsError(f"no job was read from {[str(path) for path in paths]}")
    return collected


def failures(
    expected: set[tuple[str, str]], observed: list[dict[str, Any]], tag_sha: str, tag_name: str, *, postupload: bool
) -> list[str]:
    """Return every reason the tag must not be published, or an empty list when there is none."""
    reasons: list[str] = []

    # The SHA says which commit; the ref says the run was of the tag, not a branch at the same commit.
    strangers = sorted({str(job.get("head_sha")) for job in observed if job.get("head_sha") != tag_sha})
    if strangers:
        reasons.append(f"job(s) belong to a run of {strangers}, not of the tag {tag_sha}")

    elsewhere = sorted({str(job.get("head_branch")) for job in observed if job.get("head_branch") != tag_name})
    if elsewhere:
        reasons.append(f"job(s) belong to a run of ref {elsewhere}, not of {tag_name}")

    pairs = [(str(job.get("workflow_name")), str(job.get("name"))) for job in observed]
    duplicates = sorted(pair for pair, count in Counter(pairs).items() if count != 1)
    if duplicates:
        reasons.append(f"duplicate (workflow, job) pair(s): {duplicates}")

    # One tag push is one run of each workflow, however many files its jobs came in.
    for workflow in sorted({workflow for workflow, _ in pairs}):
        runs = {
            (job.get("run_id"), job.get("run_attempt"))
            for job, (of, _) in zip(observed, pairs, strict=True)
            if of == workflow
        }
        if len(runs) > 1:
            reasons.append(f"{workflow} mixes {len(runs)} different run/attempt pairs: {sorted(runs)}")

    publish = [job for job, pair in zip(observed, pairs, strict=True) if pair == PUBLISH_JOB]
    expected_publish_conclusion: str | None = SUCCESS if postupload else None
    if len(publish) != 1:
        reasons.append(f"expected exactly one {PUBLISH_JOB}, observed {len(publish)}")
    elif "conclusion" not in publish[0] or publish[0]["conclusion"] != expected_publish_conclusion:
        reasons.append(
            f"{PUBLISH_JOB} must have conclusion {expected_publish_conclusion!r} "
            f"in {'postupload' if postupload else 'preapproval'} mode, observed {publish[0].get('conclusion')!r}"
        )

    prerequisites = [job for job, pair in zip(observed, pairs, strict=True) if pair != PUBLISH_JOB]
    malformed = [
        job
        for job in prerequisites
        if not isinstance(job.get("name"), str) or not isinstance(job.get("conclusion"), str)
    ]
    if malformed:
        reasons.append(
            f"{len(malformed)} job(s) report no name or no conclusion (a job still running has a null "
            f"conclusion, and 'not yet failed' is not 'succeeded')"
        )

    ran = {(str(job.get("workflow_name")), job["name"]) for job in prerequisites if isinstance(job.get("name"), str)}
    if missing := sorted(expected - ran):
        reasons.append(f"expected job(s) that did not run at all: {missing}")
    if unexpected := sorted(ran - expected):
        reasons.append(f"job(s) the manifest does not expect: {unexpected}")

    unsuccessful = sorted(
        f"{job['name']}={job['conclusion']}"
        for job in prerequisites
        if isinstance(job.get("name"), str) and isinstance(job.get("conclusion"), str) and job["conclusion"] != SUCCESS
    )
    if unsuccessful:
        reasons.append(f"job(s) that did not conclude {SUCCESS}: {unsuccessful}")

    return reasons


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("payload", nargs="+", type=Path, help="`gh api .../actions/runs/<id>/jobs` output")
    parser.add_argument("--manifest", type=Path, default=DEFAULT_MANIFEST, help="the tracked expected-job list")
    parser.add_argument("--tag-sha", required=True, help="the tag's target commit, `git rev-parse 'v0.4.8^{commit}'`")
    parser.add_argument("--tag-name", required=True, help="the tag itself, e.g. v0.4.8")
    parser.add_argument(
        "--postupload", action="store_true", help="require the unique Publish to PyPI job to have raw-concluded success"
    )
    parsed = parser.parse_args(argv)

    try:
        # An abbreviated SHA matches no `head_sha`, and many if the comparison were loosened.
        if not re.fullmatch(r"[0-9a-f]{40}", parsed.tag_sha):
            raise TagJobsError(f"--tag-sha {parsed.tag_sha!r} is not a full 40-character commit SHA")
        # `v*` is the pattern both workflows trigger on, so anything else is not a tag they ran for.
        if not re.fullmatch(r"v\S+", parsed.tag_name):
            raise TagJobsError(f"--tag-name {parsed.tag_name!r} is not a v* tag")
        expected = read_manifest(parsed.manifest)
        observed = read_jobs(parsed.payload)
    except TagJobsError as error:
        print(f"FAIL: {error}", file=sys.stderr)
        return 1

    if reasons := failures(expected, observed, parsed.tag_sha, parsed.tag_name, postupload=parsed.postupload):
        for reason in reasons:
            print(f"FAIL: {reason}", file=sys.stderr)
        return 1

    runs = sorted({str(job.get("run_id")) for job in observed})
    print(
        f"OK: all {len(expected)} prerequisite job(s) of {parsed.tag_name} ({parsed.tag_sha}) concluded {SUCCESS}; "
        f"the unique Publish to PyPI job is {'successful' if parsed.postupload else 'pending approval'} (runs {runs})."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
