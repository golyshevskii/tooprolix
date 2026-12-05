"""
The classification artifact of the anti-false-positive gate, and the checker that grades it.

A JSON artifact holds one record per classified finding; `verify` re-reads the run it claims to
describe and fails if the two disagree. Everything `verify` checks comes from outside the artifact:
the run's SHA-256 is computed from disk, the population is re-drawn by `sample_clusters` from those
bytes, and each record is compared against the finding the run emitted. Whether a verdict is right
cannot be checked, which is why a `TP` must name its proposed fix.

There are exactly two classes. A rejected finding whose prose stayed is an `FP` (optionally
`intentional` in `attributes`); a third class would drop it from the numerator and turn a failed gate
into a pass by renaming.

Stdlib only, not Pydantic, like the rest of `corpus/`: a measurement must not move because a
dependency resolved differently.

Usage:
    uv run python3 corpus/classification.py --artifact corpus/dry_run_classification.json
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import subprocess
import sys
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Literal, get_args

import sample_clusters
from sample_clusters import POPULATIONS, Cluster, Population

#: `point` compares the FP share itself; `wilson_upper` its 95% upper bound (amendment 4).
Criterion = Literal["point", "wilson_upper"]

CRITERIA: tuple[str, ...] = get_args(Criterion)

#: No third class; see the module docstring.
Classification = Literal["TP", "FP"]

CLASSIFICATIONS: tuple[str, ...] = get_args(Classification)

#: `all` is a view over the records, never a third draw.
RATE_POPULATIONS: tuple[str, ...] = (*POPULATIONS,)

#: A record carrying `all` would count twice in `all` and in neither half.
RECORD_POPULATIONS: tuple[str, ...] = ("near", "exact")

#: Two-sided 95% interval.
Z_95: float = 1.959963984540054


class ClassificationError(RuntimeError):
    """The artifact does not describe the run it claims to describe, or is not well formed."""


class GateFailed(RuntimeError):
    """The measured false-positive share is worse than the pre-registered threshold."""


@dataclass(frozen=True)
class RunExpectation:
    """
    What the pre-registration says a run must look like before anything is read out of it.

    `sha256` is the authority the file on disk is checked against: an artifact field may never be
    the sole source of a check, or a forged run plus a matching artifact hash verifies clean.
    """

    schema_version: str
    complete: bool
    skipped: int
    excluded: int
    files_walked: int
    sha256: str | None = None


@dataclass(frozen=True)
class RunRequirements:
    """
    What every run of a profile must satisfy when its counts cannot be predicted (a holdout).

    Pinning a holdout's counts would mean filling them in after the run, a post-hoc self-report.
    """

    schema_version: str
    complete: bool
    skipped: int
    excluded: int


@dataclass(frozen=True)
class Pool:
    """Another pre-registered round whose verified records join this one's before the gate."""

    profile: str
    artifact: Path
    runs: Path


@dataclass(frozen=True)
class Profile:
    """
    One pre-registered measurement: its draws, its run expectations and its threshold.

    `runs` pins already-measured numbers (the corpus); a holdout uses `repositories` and
    `run_requirements` instead. Fixing the repository count in advance stops the scan's size from
    depending on what the detector found.
    """

    name: str
    purpose: str
    is_gate: bool
    threshold: float | None
    draws: tuple[Draw, ...]
    runs: Mapping[str, RunExpectation]
    repositories: int | None = None
    run_requirements: RunRequirements | None = None
    criterion: Criterion = "point"
    pool_with: Pool | None = None


@dataclass(frozen=True)
class Preregistration:
    """
    The machine-readable half of `corpus/PREREGISTRATION.md`.

    Pushed before any scan, so the artifact written after can be wrong about the population but
    cannot redefine it.
    """

    profiles: Mapping[str, Profile]

    def profile(self, name: str) -> Profile:
        """
        Return the named profile, or fail closed naming the ones that exist.

        A gate without a numeric threshold is refused here, not at load time, so an undecided
        holdout threshold does not also block the dry run.
        """
        if name not in self.profiles:
            raise ClassificationError(
                f"no pre-registered profile {name!r}; this file declares {', '.join(sorted(self.profiles))}"
            )
        found = self.profiles[name]
        if found.is_gate and found.threshold is None:
            raise ClassificationError(
                f"profile {name!r} is a gate but its threshold is not a number; a gate that cannot "
                "be failed is not a gate, so this measurement is refused until the owner sets one"
            )
        return found


@dataclass(frozen=True)
class RunReference:
    """One run JSON the artifact classifies, pinned by the digest of its bytes."""

    name: str
    sha256: str


@dataclass(frozen=True)
class Draw:
    """
    One deterministic draw over a run population, in `sample_clusters`' own vocabulary.

    `limit` is the size asked for, `minimum` the size below which the draw fails; both come from
    the pre-registration so a shortfall is decided by the rule, not by whoever saw the result.
    """

    population: Population
    per_repo: int
    limit: int | None = None
    minimum: int = 0


@dataclass(frozen=True)
class Record:
    """
    One classified finding: its address, its class, why, and the fix that class implies.

    `repo`, `path`, `line`, `population`, `weakest_similarity` and `members` are checked against the
    run by [`verify`]; the rest is human judgement. No unchecked copies of checked values (hence no
    `end_line`: it is in `members[0]`).
    """

    repo: str
    path: str
    line: int
    population: Population
    weakest_similarity: float
    members: tuple[str, ...]
    classification: Classification
    reason: str
    proposed_fix: str = ""
    shape: str = ""
    attributes: Mapping[str, Any] = field(default_factory=dict)

    @property
    def address(self) -> tuple[str, str, int]:
        return (self.repo, self.path, self.line)


@dataclass(frozen=True)
class Artifact:
    """
    A whole classification: the detector it was taken on, the runs it covers, and the records.

    It carries no draw parameters on purpose: an artifact that defines its own population can pass
    the gate with nothing labelled. Draws come from [`Preregistration`], named by `verify`'s caller.
    """

    detector_tag: str
    detector_commit: str
    detector_dirty: bool
    binary_sha256: str
    protocol: str
    blind: bool
    runs: tuple[RunReference, ...]
    records: tuple[Record, ...]

    def _in(self, population: str) -> list[Record]:
        if population not in RATE_POPULATIONS:
            raise ValueError(f"unknown population {population!r}; expected one of {', '.join(RATE_POPULATIONS)}")
        if population == "all":
            return list(self.records)
        return [record for record in self.records if record.population == population]

    def denominator(self, population: str = "all") -> int:
        """`TPX003` clusters emitted in `population`."""
        return len(self._in(population))

    def false_positive_count(self, population: str = "all") -> int:
        """Every record classed `FP`, `intentional` ones included."""
        return sum(1 for record in self._in(population) if record.classification == "FP")

    def false_positive_rate(self, population: str = "all") -> float | None:
        """`FP / clusters emitted`, or `None` when nothing was emitted — never `0.0`."""
        total = self.denominator(population)
        if total == 0:
            return None
        return self.false_positive_count(population) / total

    def wilson_interval(self, population: str = "all", z: float = Z_95) -> tuple[float, float] | None:
        """Wilson score interval of the false-positive share, or `None` on an empty set."""
        total = self.denominator(population)
        if total == 0:
            return None
        share = self.false_positive_count(population) / total
        denominator = 1 + z * z / total
        centre = (share + z * z / (2 * total)) / denominator
        half = z / denominator * math.sqrt(share * (1 - share) / total + z * z / (4 * total * total))
        return (max(0.0, centre - half), min(1.0, centre + half))


def _require(condition: bool, message: str) -> None:
    if not condition:
        raise ClassificationError(message)


def _record(raw: Mapping[str, Any]) -> Record:
    where = f"{raw.get('path', '?')}:{raw.get('line', '?')}"
    classification = raw.get("classification")
    _require(
        classification in CLASSIFICATIONS,
        f"{where}: classification {classification!r} is not one of {', '.join(CLASSIFICATIONS)}; "
        "EPIC.md Decisions #17 allows exactly two classes and `intentional` is an attribute of an FP",
    )
    population = raw.get("population")
    _require(
        population in RECORD_POPULATIONS,
        f"{where}: population {population!r} is not one of {', '.join(RECORD_POPULATIONS)}",
    )
    _require(bool(str(raw.get("reason", "")).strip()), f"{where}: reason is empty")
    if classification == "TP":
        _require(
            bool(str(raw.get("proposed_fix", "")).strip()),
            f"{where}: a TP must name its proposed_fix — EPIC.md Decisions #16 rules out "
            '"these words are similar" as a basis',
        )
        _require(not str(raw.get("shape", "")).strip(), f"{where}: a TP has no false-positive shape")
    else:
        _require(bool(str(raw.get("shape", "")).strip()), f"{where}: an FP must name its shape")
        _require(not str(raw.get("proposed_fix", "")).strip(), f"{where}: an FP has no proposed_fix")
    members = raw.get("members", [])
    _require(len(members) >= 2, f"{where}: a cluster has at least two members, got {len(members)}")
    return Record(
        repo=str(raw["repo"]),
        path=str(raw["path"]),
        line=int(raw["line"]),
        population=str(population),  # ty: ignore[invalid-argument-type]
        weakest_similarity=float(raw["weakest_similarity"]),
        members=tuple(str(member) for member in members),
        classification=str(classification),  # ty: ignore[invalid-argument-type]
        reason=str(raw["reason"]),
        proposed_fix=str(raw.get("proposed_fix", "")),
        shape=str(raw.get("shape", "")),
        attributes=dict(raw.get("attributes", {})),
    )


def load(path: Path) -> Artifact:
    """
    Read and validate a classification artifact.

    # Raises
    `ClassificationError` on anything malformed; no lenient path, or a renamed key switches the
    guard off.
    """
    raw: Mapping[str, Any] = json.loads(path.read_text(encoding="utf-8"))
    _require(bool(raw.get("detector_tag")), f"{path}: detector_tag is required — AC9 names the tag measured on")
    _require(bool(raw.get("runs")), f"{path}: at least one run must be referenced")
    _require(
        "draws" not in raw,
        f"{path}: an artifact may not declare its own draws — they come from the pre-registration, "
        "or the artifact defines the population it is graded against",
    )
    for field_name in ("detector_commit", "binary_sha256"):
        _require(bool(raw.get(field_name)), f"{path}: {field_name} is required — AC9 binds the run to a real build")
    _require(isinstance(raw.get("detector_dirty"), bool), f"{path}: detector_dirty must be true or false, not omitted")
    return Artifact(
        detector_tag=str(raw["detector_tag"]),
        detector_commit=str(raw["detector_commit"]),
        detector_dirty=bool(raw["detector_dirty"]),
        binary_sha256=str(raw["binary_sha256"]),
        protocol=str(raw["protocol"]),
        blind=bool(raw["blind"]),
        runs=tuple(RunReference(name=str(run["name"]), sha256=str(run["sha256"])) for run in raw["runs"]),
        records=tuple(_record(record) for record in raw["records"]),
    )


def load_preregistration(path: Path) -> Preregistration:
    """
    Read `corpus/preregistration.json`, the operative half of the pre-registration.

    # Raises
    `ClassificationError` if a profile is malformed.
    """
    raw: Mapping[str, Any] = json.loads(path.read_text(encoding="utf-8"))
    profiles: dict[str, Profile] = {}
    for name, body in raw.get("profiles", {}).items():
        # A placeholder string means "undecided", never 0.0, a threshold nothing could meet.
        raw_threshold = body.get("threshold")
        threshold = float(raw_threshold) if isinstance(raw_threshold, (int, float)) else None
        is_gate = bool(body.get("is_gate", False))
        _require(bool(body.get("draws")), f"{path}: profile {name!r} declares no draws")
        criterion = body.get("criterion", "point")
        _require(criterion in CRITERIA, f"{path}: profile {name!r} has criterion {criterion!r}, not one of {CRITERIA}")
        raw_pool = body.get("pool_with")
        profiles[name] = Profile(
            name=name,
            purpose=str(body.get("purpose", "")),
            is_gate=is_gate,
            threshold=threshold,
            draws=tuple(
                Draw(
                    population=str(draw["population"]),  # ty: ignore[invalid-argument-type]
                    per_repo=int(draw["per_repo"]),
                    limit=None if draw.get("limit") is None else int(draw["limit"]),
                    minimum=int(draw["minimum"]),
                )
                for draw in body["draws"]
            ),
            repositories=None if body.get("repositories") is None else int(body["repositories"]),
            criterion=criterion,
            pool_with=(
                Pool(
                    profile=str(raw_pool["profile"]),
                    artifact=path.parent / str(raw_pool["artifact"]),
                    runs=path.parent / str(raw_pool["runs"]),
                )
                if raw_pool
                else None
            ),
            run_requirements=(
                RunRequirements(
                    schema_version=str(body["run_requirements"]["schema_version"]),
                    complete=bool(body["run_requirements"]["complete"]),
                    skipped=int(body["run_requirements"]["skipped"]),
                    excluded=int(body["run_requirements"]["excluded"]),
                )
                if body.get("run_requirements")
                else None
            ),
            runs={
                run_name: RunExpectation(
                    schema_version=str(expected["schema_version"]),
                    complete=bool(expected["complete"]),
                    skipped=int(expected["skipped"]),
                    excluded=int(expected["excluded"]),
                    files_walked=int(expected["files_walked"]),
                    sha256=None if expected.get("sha256") is None else str(expected["sha256"]),
                )
                for run_name, expected in body.get("runs", {}).items()
            },
        )
    _require(bool(profiles), f"{path}: no profiles declared")
    return Preregistration(profiles=profiles)


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _expected(profile: Profile, runs_dir: Path) -> dict[tuple[str, str, int], tuple[Cluster, str]]:
    """Re-draw the population from disk with the pre-registered draws, never the artifact's."""
    expected: dict[tuple[str, str, int], tuple[Cluster, str]] = {}
    for draw in profile.draws:
        pools = sample_clusters.load_runs(runs_dir, draw.population)
        drawn = sample_clusters.round_robin(pools, draw.per_repo, minimum=draw.minimum, limit=draw.limit)
        for cluster in drawn:
            population = "exact" if cluster.is_exact else "near"
            expected[(cluster.repo, cluster.path, cluster.line)] = (cluster, population)
    _require(
        bool(expected),
        f"profile {profile.name!r} drew no findings at all; an empty population is a broken "
        "measurement, never a clean one",
    )
    return expected


def _check_run_health(
    name: str, path: Path, expected: RunExpectation | None, requirements: RunRequirements | None, runs_dir: Path
) -> None:
    """
    Grade a run's own metadata before any finding is read out of it.

    A run truncated by an ancestor `.gitignore` still reports `complete: true` with empty
    `skipped[]`; only the walked-file count (`<name>.files`, from `corpus/run_all.sh`) shows it.
    """
    document: Mapping[str, Any] = json.loads(path.read_text(encoding="utf-8"))
    sample_clusters.validate_run(name, document)
    # A run nothing checks is a hole, not a default.
    health: RunExpectation | RunRequirements | None = expected or requirements
    _require(
        health is not None,
        f"{name}: the profile pins neither per-run expectations nor run requirements, so nothing "
        "about this run would be checked at all",
    )
    if health is None:  # unreachable after the guard; narrows the union for the type checker
        return
    for field_name, want in (("schema_version", health.schema_version), ("complete", health.complete)):
        got = document.get(field_name)
        _require(got == want, f"{name}: {field_name} is {got!r}, the pre-registration expects {want!r}")
    for field_name, want_count in (("skipped", health.skipped), ("excluded", health.excluded)):
        got_count = len(document.get(field_name, []))
        _require(
            got_count == want_count,
            f"{name}: {got_count} {field_name} entr(ies), the pre-registration expects {want_count}",
        )

    sidecar = runs_dir / f"{name}.files"
    _require(
        sidecar.exists(),
        f"{name}: {sidecar} is missing, so the size of the walk is unknown. A run truncated by an "
        "ancestor .gitignore still reports complete=true; without this count nothing can tell.",
    )
    walked = int(sidecar.read_text(encoding="utf-8").strip())
    if expected is None:
        # A holdout has no pinned count (compared by hand, §7 step 1); the sidecar must still exist.
        return
    _require(
        walked == expected.files_walked,
        f"{name}: the walk saw {walked} .py files, the pre-registration expects "
        f"{expected.files_walked} — the run measured a different tree from the one registered",
    )


def _check_detector(artifact: Artifact, repo_root: Path, binary: Path | None) -> None:
    """
    Bind the classification to a real build rather than to a free-text string.

    `detector_commit` must resolve in this repository. PRs are squash-merged, so it names the commit
    on `main` the runs are valid for; the branch commit sits unresolved in `measured_at_commit`.
    `binary_sha256` is checked when `binary` is given. This does not prove which binary produced a
    run; only re-running does.
    """
    resolved = subprocess.run(
        ["git", "-C", str(repo_root), "rev-parse", "--verify", "--quiet", f"{artifact.detector_commit}^{{commit}}"],
        capture_output=True,
        text=True,
        check=False,
    )
    _require(
        resolved.returncode == 0,
        f"detector_commit {artifact.detector_commit!r} does not resolve to a commit in {repo_root}; "
        "AC9 names the commit a measurement was taken on, and a name nothing can check is not one",
    )
    if binary is None:
        return
    _require(binary.exists(), f"{binary} does not exist; pass binary=None to say so explicitly")
    actual = digest(binary)
    _require(actual == artifact.binary_sha256, f"{binary} hashes {actual}, the artifact pins {artifact.binary_sha256}")


def verify(
    artifact: Artifact, runs_dir: Path, profile: Profile, *, repo_root: Path | None = None, binary: Path | None = None
) -> None:
    """
    Fail unless the artifact describes exactly the findings the pre-registered draw selects.

    `profile` comes from the caller, never the artifact. Coverage is checked both ways, or an
    artifact could simply omit findings its author disliked.

    # Raises
    `ClassificationError`, naming the run or the address that disagrees.
    """
    _check_detector(artifact, repo_root or Path(__file__).resolve().parent.parent, binary)

    declared = {run.name for run in artifact.runs}
    if profile.runs:
        _require(
            declared == set(profile.runs),
            f"the artifact covers runs {sorted(declared)}, profile {profile.name!r} pre-registers "
            f"{sorted(profile.runs)} — a classification may not add or drop a run after the fact",
        )
    if profile.repositories is not None:
        _require(
            len(declared) == profile.repositories,
            f"profile {profile.name!r} fixes {profile.repositories} repositories in advance and the "
            f"artifact covers {len(declared)}. A short stratum is a reportable result; a short *scan* "
            "is not, because the number of repositories was decided before the data.",
        )

    # `load_runs` globs the directory, so a stray holdout run would silently join the population.
    present = {
        path.stem
        for path in runs_dir.glob("*.json")
        if path.stat().st_size > 0 and path.stem not in sample_clusters.EXCLUDED_RUNS
    }
    _require(
        present == declared,
        f"{runs_dir} holds runs {sorted(present)} but the artifact declares {sorted(declared)}. "
        "Calibration and holdout runs must never share a directory: the sampler globs it, so an "
        "extra file silently enlarges the population the rates are taken over.",
    )

    for run in artifact.runs:
        path = runs_dir / f"{run.name}.json"
        _require(path.exists(), f"{run.name}: {path} is missing; the artifact classifies a run that is not here")
        actual = digest(path)
        pinned = profile.runs.get(run.name)
        authority = pinned.sha256 if pinned is not None and pinned.sha256 is not None else None
        if authority is not None:
            # The pre-registration is the authority; the artifact must agree, not stand in for it.
            _require(
                actual == authority,
                f"{run.name}: {path} hashes {actual}, the PRE-REGISTRATION pins {authority}. "
                "The run on disk is not the run this measurement was registered against.",
            )
            _require(
                run.sha256 == authority,
                f"{run.name}: the artifact claims {run.sha256} but the pre-registration pins "
                f"{authority}. An artifact may not restate a pinned fact differently.",
            )
        else:
            _require(
                actual == run.sha256,
                f"{run.name}: {path} hashes {actual}, the artifact pins {run.sha256}. The "
                "classification describes a different set of findings from the one on disk.",
            )
        _check_run_health(run.name, path, pinned, profile.run_requirements, runs_dir)

    expected = _expected(profile, runs_dir)
    by_address = {record.address: record for record in artifact.records}
    _require(
        len(by_address) == len(artifact.records), "two records share one address; a finding carries exactly one class"
    )

    missing = sorted(address for address in expected if address not in by_address)
    _require(
        not missing,
        f"{len(missing)} drawn finding(s) carry no class, first {missing[0] if missing else ''}: "
        "every raw finding gets exactly one label before any baseline is built",
    )
    extra = sorted(address for address in by_address if address not in expected)
    _require(not extra, f"{len(extra)} record(s) match no drawn finding, first {extra[0] if extra else ''}")

    for address, (cluster, population) in expected.items():
        record = by_address[address]
        _require(
            record.population == population,
            f"{record.path}:{record.line}: recorded as {record.population}, the run says {population}",
        )
        _require(
            record.weakest_similarity == cluster.weakest,
            f"{record.path}:{record.line}: recorded similarity {record.weakest_similarity}, "
            f"the run says {cluster.weakest}",
        )
        members = tuple(f"{member.path}:{member.line}-{member.end_line}" for member in cluster.members)
        _require(
            record.members == members,
            f"{record.path}:{record.line}: recorded members {list(record.members)} != {list(members)}",
        )


def baseline_from(artifact: Artifact) -> tuple[str, ...]:
    """
    Derive the baseline (the addresses of `FP` findings) from the labels, so it cannot exist
    before them: a baseline taken first would decide what gets annotated.
    """
    return tuple(sorted(record.members[0] for record in artifact.records if record.classification == "FP"))


def pool(first: Artifact, *others: Artifact) -> Artifact:
    """
    One sample out of several verified rounds, refused unless one build produced them all.

    Runs from different detectors draw different populations, so their labels are not one sample.
    """
    for other in others:
        _require(
            (other.detector_commit, other.binary_sha256) == (first.detector_commit, first.binary_sha256),
            f"cannot pool rounds measured on different detectors: {first.detector_commit} "
            f"({first.binary_sha256[:12]}) and {other.detector_commit} ({other.binary_sha256[:12]})",
        )
    names = [run.name for artifact in (first, *others) for run in artifact.runs]
    _require(
        len(names) == len(set(names)),
        f"a run is pooled twice ({sorted({n for n in names if names.count(n) > 1})}); one sample counted "
        "twice narrows the interval with no new observation",
    )
    return Artifact(
        detector_tag=first.detector_tag,
        detector_commit=first.detector_commit,
        detector_dirty=first.detector_dirty or any(other.detector_dirty for other in others),
        binary_sha256=first.binary_sha256,
        protocol=first.protocol,
        blind=first.blind and all(other.blind for other in others),
        runs=first.runs + tuple(run for other in others for run in other.runs),
        records=first.records + tuple(record for other in others for record in other.records),
    )


def gate(artifact: Artifact, profile: Profile) -> tuple[bool, str]:
    """
    Return `(passed, explanation)` for the combined FP share against the pre-registered threshold.

    Only the combined rate is a criterion (§5.1), so a worse half cannot be dropped after the fact.
    An empty population is red, never a pass.
    """
    if profile.threshold is None:
        return False, (
            f"profile {profile.name!r} has no numeric threshold, so no gate was evaluated. This is not a pass."
        )
    rate = artifact.false_positive_rate("all")
    if rate is None:
        return False, f"no clusters were emitted, so the FP share is unavailable — RED against {profile.threshold:.3f}"
    counts = f"({artifact.false_positive_count('all')} FP / {artifact.denominator('all')} clusters)"
    if profile.criterion == "wilson_upper":
        interval = artifact.wilson_interval("all")
        upper = interval[1] if interval is not None else 1.0
        verdict = "PASS" if upper <= profile.threshold else "RED"
        return upper <= profile.threshold, (
            f"{verdict}: 95% Wilson upper bound {upper:.3f} of FP share {rate:.3f} against the "
            f"pre-registered threshold {profile.threshold:.3f} {counts}"
        )
    verdict = "PASS" if rate <= profile.threshold else "RED"
    return rate <= profile.threshold, (
        f"{verdict}: FP share {rate:.3f} against the pre-registered threshold {profile.threshold:.3f} {counts}"
    )


def main(argv: Sequence[str] | None = None) -> int:
    """Exit `0` verified and passed, `1` verification failed or gate red, `2` input unreadable."""
    parser = argparse.ArgumentParser(description="verify a classification artifact against its pre-registration")
    here = Path(__file__).resolve().parent
    parser.add_argument("--artifact", type=Path, default=here / "dry_run_classification.json")
    parser.add_argument("--runs", type=Path, default=here / "runs")
    parser.add_argument("--preregistration", type=Path, default=here / "preregistration.json")
    parser.add_argument("--profile", required=True, help="which pre-registered profile to grade against")
    parser.add_argument("--binary", type=Path, default=None, help="the built CLI, to check its recorded hash")
    args = parser.parse_args(argv)

    try:
        preregistration = load_preregistration(args.preregistration)
        profile = preregistration.profile(args.profile)
        artifact = load(args.artifact)
        verify(artifact, args.runs, profile, binary=args.binary)
        if profile.pool_with is not None:
            spec = profile.pool_with
            pooled = load(spec.artifact)
            verify(pooled, spec.runs, preregistration.profile(spec.profile), binary=args.binary)
            artifact = pool(artifact, pooled)
            print(f"pooled with profile {spec.profile!r}: {spec.artifact.name} over {spec.runs.name}")
    except (ClassificationError, sample_clusters.MalformedRun, sample_clusters.MalformedFinding) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    except (OSError, json.JSONDecodeError) as error:
        print(f"error: could not read an input: {error}", file=sys.stderr)
        return 2

    dirty = " (DIRTY working tree)" if artifact.detector_dirty else ""
    print(f"artifact verified against {args.runs} — profile {profile.name!r}, {artifact.detector_tag}{dirty}")
    print(f"detector commit {artifact.detector_commit}, binary sha256 {artifact.binary_sha256[:16]}…")
    print("| population | FP | clusters | FP rate | 95% Wilson |")
    print("|---|---|---|---|---|")
    for population in ("exact", "near", "all"):
        rate = artifact.false_positive_rate(population)
        interval = artifact.wilson_interval(population)
        if rate is None or interval is None:
            print(f"| {population} | 0 | 0 | unavailable (no clusters emitted) | unavailable |")
            continue
        print(
            f"| {population} | {artifact.false_positive_count(population)} | "
            f"{artifact.denominator(population)} | {rate:.3f} | [{interval[0]:.3f}, {interval[1]:.3f}] |"
        )
    print(f"baseline derived from the labels: {len(baseline_from(artifact))} suppressed address(es)")

    passed, explanation = gate(artifact, profile)
    print(explanation)
    if profile.is_gate and not passed:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
