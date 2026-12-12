"""
Draw the annotation sample of `TPX003` clusters and print it with the prose to be judged.

* Near clusters only, by default: a cluster whose weakest edge is 1.0 holds identical text and
  says nothing about the 0.75 near threshold. `weakest < 1.0` is conservative: a near edge scoring
  exactly 1.0 counts as exact. `--population exact|all` reaches the rest, and the population used
  is printed in the sample's heading.
* Round-robin over repositories: a global prefix over `(repo, path, line)` never leaves `OpenHands`.

Input is `corpus/runs/<repo>.json` from `corpus/run_all.sh`. Output is Markdown on stdout, one
section per cluster with every member's source quoted and the verdict left blank for
`corpus/annotations.md`. Stdlib only, like `corpus/measure.py`.

Usage:
    CORPUS_ROOT=/somewhere/outside uv run python3 corpus/sample_clusters.py [--per-repo 4]
    CORPUS_ROOT=/somewhere/outside uv run python3 corpus/sample_clusters.py \
        --population exact --per-repo 20 --limit 20
"""

from __future__ import annotations

import argparse
import json
import os
import random
import sys
from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Literal, get_args

#: The three populations of duplicate clusters, by the only operational signal there is.
Population = Literal["near", "exact", "all"]

#: Valid `--population` values, derived from the type so the two cannot drift apart.
POPULATIONS: tuple[str, ...] = get_args(Population)

#: Runs that are not part of the AC1 population: `crewAI-full` is the same checkout as `crewAI` at
#: a root with five unparsable templates; the other four are regression-only rows of
#: `corpus/run_all.sh`.
EXCLUDED_RUNS: frozenset[str] = frozenset({"crewAI-full", "AutoGPT", "llama_index", "django", "scikit-learn"})

#: AC1's floor: "precision on a sample of at least 20 findings".
MINIMUM_SAMPLE: int = 20


class SampleTooSmall(RuntimeError):
    """The corpus could not supply the sample AC1 requires."""


class MalformedFinding(RuntimeError):
    """A `TPX003` finding the sampler cannot interpret, which it refuses to skip."""


class MalformedRun(RuntimeError):
    """A run document the sampler cannot interpret, which it refuses to read findings out of."""


#: Every top-level key a run document may carry. Closed on purpose — see [`validate_run`].
RUN_KEYS: frozenset[str] = frozenset({"schema_version", "complete", "skipped", "excluded", "findings"})


def validate_run(name: str, report: Mapping[str, Any]) -> None:
    """
    Refuse a run document that is not shaped like one, naming the file.

    Unknown top-level keys are refused too: a renamed `findings` would otherwise drop findings from
    the sample silently.

    # Raises
    `MalformedRun`, naming `name` and the offending root type or key.
    """
    if not isinstance(report, Mapping):
        raise MalformedRun(f"{name}: run document is {type(report).__name__}, expected object")
    for key, kind in (
        ("schema_version", str),
        ("complete", bool),
        ("skipped", list),
        ("excluded", list),
        ("findings", list),
    ):
        if key not in report:
            raise MalformedRun(f"{name}: run document has no `{key}` — a renamed key is not a missing rule")
        if not isinstance(report[key], kind):
            raise MalformedRun(f"{name}: `{key}` is {type(report[key]).__name__}, expected {kind.__name__}")
    unknown = sorted(set(report) - RUN_KEYS)
    if unknown:
        raise MalformedRun(
            f"{name}: unknown top-level key(s) {', '.join(unknown)}. A document the sampler cannot "
            "fully account for is one it must not read findings out of."
        )


@dataclass(frozen=True, order=True)
class Member:
    """One block inside a cluster, at the address the CLI reported."""

    path: str
    line: int
    end_line: int


@dataclass(frozen=True)
class Cluster:
    """One `TPX003` finding, reduced to what the annotator has to see."""

    repo: str
    path: str
    line: int
    weakest: float
    members: tuple[Member, ...]

    @property
    def address(self) -> tuple[str, int]:
        """The sort key: the finding's own reported address, nothing derived."""
        return (self.path, self.line)

    @property
    def is_exact(self) -> bool:
        """Whether the cluster's weakest edge is exact, i.e. the cluster came off the exact path."""
        return self.weakest >= 1.0


def _member(raw: Mapping[str, Any]) -> Member:
    if not isinstance(raw, Mapping):
        raise TypeError("expected an address object")
    path, line, end_line = raw["path"], raw["line"], raw["end_line"]
    if not isinstance(path, str) or not path or type(line) is not int or type(end_line) is not int:
        raise ValueError("expected a nonempty path and integer coordinates")
    if not 1 <= line <= end_line:
        raise ValueError("expected 1 <= line <= end_line")
    return Member(path=path, line=line, end_line=end_line)


def tpx003_clusters(repo: str, report: Mapping[str, Any], population: Population = "near") -> list[Cluster]:
    """
    Return the `TPX003` findings of `report` in `population`, ordered by address.

    Other codes are volume findings and are skipped.

    # Raises

    `ValueError` if `population` is not one of [`POPULATIONS`]; falling back to `near` would report a
    near-only number under another heading.

    `MalformedFinding` if a `TPX003` finding has invalid similarity, members or coordinates. It is
    never skipped, and validation precedes population selection, so it cannot hide in another pool.
    """
    if population not in POPULATIONS:
        raise ValueError(f"unknown population {population!r}; expected one of {', '.join(POPULATIONS)}")
    clusters: list[Cluster] = []
    for raw in report.get("findings", []):
        if not isinstance(raw, Mapping):
            raise MalformedRun(f"{repo}: expected a finding object")
        if raw.get("code") != "TPX003":
            continue
        weakest = raw.get("weakest")
        where = f"{raw.get('path', '?')}:{raw.get('line', '?')}"
        if not isinstance(weakest, Mapping) or "similarity" not in weakest:
            raise MalformedFinding(
                f"{repo}: TPX003 finding at {where} has no readable `weakest.similarity`; "
                "a similarity finding that cannot state its similarity is not skippable"
            )
        similarity = weakest["similarity"]
        if type(similarity) not in (int, float) or not 0 <= similarity <= 1:
            raise MalformedFinding(
                f"{repo}: TPX003 finding at {where} has invalid similarity; expected a number in [0, 1]"
            )
        try:
            locations = raw["locations"]
            if not isinstance(locations, list):
                raise TypeError("expected a list")
            members = tuple(sorted(_member(location) for location in locations))
            if len(set(members)) < 2:
                raise ValueError("expected at least two distinct members")
        except (KeyError, TypeError, ValueError) as error:
            raise MalformedFinding(f"{repo}: TPX003 finding at {where} has invalid locations: {error}") from error
        try:
            address = _member(raw)
        except (KeyError, TypeError, ValueError) as error:
            raise MalformedFinding(f"{repo}: TPX003 finding at {where} has invalid address: {error}") from error
        if population == "near" and similarity >= 1.0:
            continue
        if population == "exact" and similarity < 1.0:
            continue
        clusters.append(Cluster(repo=repo, path=address.path, line=address.line, weakest=similarity, members=members))
    clusters.sort(key=lambda cluster: cluster.address)
    return clusters


def round_robin(
    pools: Mapping[str, Sequence[Cluster]],
    per_repo: int,
    minimum: int = MINIMUM_SAMPLE,
    limit: int | None = None,
    seed: int | None = None,
) -> list[Cluster]:
    """
    Return the first `per_repo` clusters of each repository, repositories interleaved by name.

    With a `seed`, each pool is first shuffled by `random.Random(f"{seed}/{repo}")`, so a repository
    is not represented by the directory that sorts first, and its draw ignores which others exist.

    Interleaving means a reviewer who stops early has still seen every repository. `limit` truncates
    the interleaved sequence, never the individual pools: cutting pools first is the
    single-repository prefix this function exists to avoid.

    # Raises
    `SampleTooSmall` if fewer than `minimum` clusters come out, counted after `limit` is applied.
    """
    ordered = sorted(pools)
    sampled: list[Cluster] = []
    shuffled = {repo: list(pools[repo]) for repo in ordered}
    if seed is not None:
        for repo, pool in shuffled.items():
            # `tpx003_clusters` orders each pool by address, so the shuffle sees the same list every time.
            random.Random(f"{seed}/{repo}").shuffle(pool)
    for index in range(per_repo):
        for repo in ordered:
            pool = shuffled[repo]
            if index < len(pool):
                sampled.append(pool[index])
    if limit is not None:
        sampled = sampled[:limit]
    if len(sampled) < minimum:
        raise SampleTooSmall(
            f"{len(sampled)} clusters drawn from {len(ordered)} repositories at {per_repo} each; "
            f"AC1 needs at least {minimum}"
        )
    return sampled


def _quote(root: Path, member: Member) -> str:
    """Return the member's own source lines, indented as a Markdown code block."""
    source = (root / member.path).read_text(encoding="utf-8", errors="replace").splitlines()
    body = source[member.line - 1 : member.end_line]
    return "\n".join(f"    {line}" for line in body)


def load_runs(runs_dir: Path, population: Population = "near") -> dict[str, list[Cluster]]:
    """Return one ordered pool per run file in `runs_dir`, restricted to `population`."""
    pools: dict[str, list[Cluster]] = {}
    for path in sorted(runs_dir.glob("*.json")):
        repo = path.stem
        if repo in EXCLUDED_RUNS or path.stat().st_size == 0:
            continue
        report = json.loads(path.read_text(encoding="utf-8"))
        validate_run(repo, report)
        pool = tpx003_clusters(repo, report, population)
        if pool:
            pools[repo] = pool
    return pools


def main(argv: Sequence[str] | None = None) -> int:
    """Print the sample as Markdown. Returns a process exit code."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--per-repo", type=int, default=4, help="clusters drawn per repository")
    parser.add_argument("--population", choices=POPULATIONS, default="near", help="which TPX003 clusters are eligible")
    parser.add_argument("--limit", type=int, default=None, help="truncate the interleaved sequence to this many")
    parser.add_argument("--seed", type=int, default=None, help="shuffle each pool first, as a registered round")
    parser.add_argument(
        "--runs", type=Path, default=Path(__file__).resolve().parent / "runs", help="directory of run_all.sh output"
    )
    args = parser.parse_args(argv)

    corpus_root = os.environ.get("CORPUS_ROOT")
    if not corpus_root:
        print("error: set CORPUS_ROOT to the directory the runs were produced from", file=sys.stderr)
        return 2
    root = Path(corpus_root)

    try:
        pools = load_runs(args.runs, args.population)
    except (MalformedRun, MalformedFinding) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    if not pools:
        print(f"error: no {args.population} clusters in {args.runs}; run corpus/run_all.sh first", file=sys.stderr)
        return 2

    minimum = args.limit if args.limit is not None else MINIMUM_SAMPLE
    try:
        sampled = round_robin(pools, args.per_repo, minimum=minimum, limit=args.limit, seed=args.seed)
    except SampleTooSmall as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    print(f"# Sample — {len(sampled)} {args.population} clusters, {args.per_repo} per repository\n")
    print(f"| repo | {args.population} clusters available |")
    print("|---|---|")
    for repo in sorted(pools):
        print(f"| {repo} | {len(pools[repo])} |")
    print()
    for index, cluster in enumerate(sampled, start=1):
        kind = "exact" if cluster.is_exact else "near"
        print(f"## {index}. `{cluster.repo}` — {kind}, weakest edge {cluster.weakest:.3f}\n")
        for member in cluster.members:
            print(f"`{member.path}:{member.line}-{member.end_line}`\n")
            print(_quote(root, member))
            print()
        print("**Verdict:** \n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
