"""
Compare the four candidate units of "prose volume" at an equal alert volume.

Agreement between units cannot show which is more precise, so this produces material for
annotating true positives:

1. **Blocks come from the shipped extractor** (`tooprolix.prose_blocks`). **This script does not
   currently run:** the pyo3 export is gone, so `load_blocks` raises `ModuleNotFoundError` and a stale
   build is refused (see [`_the_extractor`]). Recorded numbers are in `corpus/REPORT.md`.
2. **`--verify` checks the word count against the CLI** by replaying the shipped limits and
   comparing with the `TPX001`/`TPX002` findings in `corpus/runs/`; a mismatch aborts.
3. **Equal alert volume:** each unit fires on as many blocks per kind as words.
4. **Blind presentation:** `--emit` strips the proposing unit and orders by digest; `--join` maps
   labels back.

shortcut: tiktoken is imported dynamically to stay stdlib-only for `ty`; declare the dependency if
tokens become more than a one-off comparison.

Usage:
    CORPUS_ROOT=/somewhere/outside uv run --with tiktoken python3 corpus/units.py --verify
    CORPUS_ROOT=/somewhere/outside uv run --with tiktoken python3 corpus/units.py --emit  > blind.md
    CORPUS_ROOT=/somewhere/outside uv run --with tiktoken python3 corpus/units.py --join labels.tsv
"""

from __future__ import annotations

import argparse
import hashlib
import importlib
import json
import os
import subprocess
import sys
from collections.abc import Callable, Iterable, Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any

#: The shipped defaults, from `src/detect/volume.rs`. The limit is the last size still allowed.
SHIPPED_LIMITS: dict[str, int] = {"docstring": 200, "comment": 150}

#: How far a calibrated alert count may drift when ties make an exact match impossible.
MAX_ALERT_DRIFT: int = 1

#: Pinned because results move with the BPE (cl100k: 2.14 tokens/word on Cyrillic, 1.01 on English).
ENCODING: str = "cl100k_base"

#: `crewAI-full` is the `crewAI` checkout at an unmeasurable root. The other four joined the corpus
#: on 2026-12-08, after AC1b and the AC3 benchmark were measured.
EXCLUDED_RUNS: frozenset[str] = frozenset({"crewAI-full", "AutoGPT", "adk-python", "django", "scikit-learn"})


@dataclass(frozen=True)
class Block:
    """One prose block, as the shipped extractor reported it."""

    repo: str
    path: str
    line: int
    end_line: int
    kind: str
    normalized: str
    raw: str

    @property
    def address(self) -> tuple[str, int]:
        return (self.path, self.line)

    @property
    def label(self) -> str:
        """The one spelling of the identifier `--emit` prints and `--join` looks up."""
        return self.digest[:12]

    @property
    def digest(self) -> str:
        payload = f"{self.normalized}\0{self.path}\0{self.line}".encode()
        return hashlib.sha256(payload).hexdigest()


Unit = Callable[[Block], int]


class CalibrationError(RuntimeError):
    """A unit could not be calibrated to the requested alert volume."""


class LabelError(RuntimeError):
    """The blind label set does not describe the disagreement set."""


class PopulationError(RuntimeError):
    """The walk did not produce the file set `corpus/run_all.sh` recorded."""


class StaleExtensionError(RuntimeError):
    """An importable `tooprolix` module can only be a stale pre-removal pyo3 extension."""


def count_words(block: Block) -> int:
    return len(block.normalized.split())


def count_chars_norm(block: Block) -> int:
    return len(block.normalized)


def _encoder() -> Any:
    """`Any`: a dynamic import has no static type."""
    tiktoken = importlib.import_module("tiktoken")
    return tiktoken.get_encoding(ENCODING)


def token_counters() -> tuple[Unit, Unit]:
    encoding = _encoder()

    def tokens_norm(block: Block) -> int:
        return len(encoding.encode(block.normalized))

    def tokens_raw(block: Block) -> int:
        return len(encoding.encode(block.raw))

    return tokens_norm, tokens_raw


def threshold_for(values: Sequence[int], alerts: int) -> int:
    """
    Return the threshold firing on exactly `alerts` of `values`, under `value > threshold`.

    # Raises
    `CalibrationError` if ties or the population size make exactly `alerts` unreachable.
    """
    if not values:
        raise CalibrationError(f"cannot calibrate to {alerts} alerts over an empty population")
    candidates = sorted({*values, min(values) - 1}, reverse=True)
    for candidate in candidates:
        if sum(1 for value in values if value > candidate) == alerts:
            return candidate
    achievable = sorted({sum(1 for value in values if value > c) for c in candidates})
    raise CalibrationError(
        f"no threshold fires on exactly {alerts} of {len(values)} blocks; ties allow only {achievable}"
    )


def calibrate(blocks: Iterable[Block], unit: Unit, alerts_by_kind: Mapping[str, int]) -> dict[str, int]:
    """
    Return `{kind: threshold}`; a kind with no blocks is absent, since a zero threshold would fire
    on everything.

    # Raises
    `CalibrationError` if any kind cannot be calibrated within [`MAX_ALERT_DRIFT`].
    """
    by_kind: dict[str, list[int]] = {}
    for block in blocks:
        by_kind.setdefault(block.kind, []).append(unit(block))
    return {kind: _calibrate_one(values, alerts_by_kind.get(kind, 0)) for kind, values in by_kind.items() if values}


def _calibrate_one(values: Sequence[int], alerts: int) -> int:
    """
    Return the threshold for `alerts`, drifting by at most [`MAX_ALERT_DRIFT`] when ties force it.

    Drift prefers fewer alerts, so no unit gets more chances than words had.
    """
    try:
        return threshold_for(values, alerts)
    except CalibrationError:
        pass
    for drift in range(1, MAX_ALERT_DRIFT + 1):
        for candidate in (alerts - drift, alerts + drift):
            if candidate < 0:
                continue
            try:
                return threshold_for(values, candidate)
            except CalibrationError:
                continue
    raise CalibrationError(f"no threshold fires on {alerts} of {len(values)} blocks, or within {MAX_ALERT_DRIFT} of it")


def firing(blocks: Iterable[Block], unit: Unit, thresholds: Mapping[str, int]) -> set[Block]:
    return {block for block in blocks if block.kind in thresholds and unit(block) > thresholds[block.kind]}


def precision_table(
    union: Iterable[Block], fired: Mapping[str, set[Block]], verdicts: Mapping[str, str]
) -> dict[str, tuple[int, int]]:
    """
    Return `{unit: (proposed, true)}` over the disagreement set.

    # Raises
    `LabelError` unless `verdicts` holds exactly one `yes`/`no` per block of `union` and nothing
    else.
    """
    blocks = list(union)
    expected = {block.label for block in blocks}
    missing = sorted(expected - set(verdicts))
    if missing:
        raise LabelError(f"no verdict for {len(missing)} block(s): {', '.join(missing)}")
    extra = sorted(set(verdicts) - expected)
    if extra:
        raise LabelError(f"{len(extra)} verdict(s) match no block: {', '.join(extra)}")
    invalid = sorted(
        f"{label}={verdict!r}" for label, verdict in verdicts.items() if verdict.strip().lower() not in {"yes", "no"}
    )
    if invalid:
        raise LabelError(f"verdicts must be yes or no: {', '.join(invalid)}")

    table: dict[str, tuple[int, int]] = {}
    for name, proposed in fired.items():
        selected = [block for block in blocks if block in proposed]
        true = [b for b in selected if verdicts[b.label].strip().lower() == "yes"]
        table[name] = (len(selected), len(true))
    return table


def disagreement(left: set[Block], right: set[Block]) -> set[Block]:
    return left ^ right


def blind_order(blocks: Iterable[Block]) -> list[Block]:
    """
    Order blocks by digest so the order carries no hint of the proposing unit.

    No tie-break needed: the digest already hashes the address.
    """
    return sorted(blocks, key=lambda block: block.digest)


def walked_files(corpus_root: Path, root: str) -> list[str]:
    """
    Return the `.py` files under `root` that the CLI's walk reaches, relative to `corpus_root`.

    `rg --no-require-git` uses the same `ignore` crate and settings as the CLI walk (ancestor
    `.gitignore`, hidden skipped, no symlinks); the CLI itself reports findings, not the file set.
    """
    result = subprocess.run(
        ["rg", "--no-require-git", "--files", "--glob", "*.py", root],
        cwd=corpus_root,
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode not in (0, 1):
        raise RuntimeError(f"rg failed on {root}: {result.stderr.strip()}")
    return sorted(line for line in result.stdout.splitlines() if line)


#: `run name -> (walk root, walked .py files)`. A copy of `corpus/run_all.sh`'s table;
#: `tests/unit/test_units.py` fails if it drifts.
RUNS: dict[str, tuple[str, int]] = {
    "OpenHands": ("OpenHands", 914),
    "crewAI": ("crewAI/lib/crewai", 754),
    "langgraph": ("langgraph", 445),
    "openai-agents-python": ("openai-agents-python", 834),
    "pydantic": ("pydantic", 404),
    "requests": ("requests", 37),
}


def check_population(counts: Mapping[str, int]) -> None:
    """
    Check the walked file counts against what `corpus/run_all.sh` recorded.

    `verify` only pins blocks with a finding; a dropped finding-free file would still move every
    threshold.

    # Raises
    `PopulationError`, naming every run that differs.
    """
    drift = [
        f"{name}: walked {counts.get(name, 0)} .py files, run_all.sh recorded {files}"
        for name, (_, files) in RUNS.items()
        if counts.get(name, 0) != files
    ]
    if drift:
        raise PopulationError("; ".join(drift))


def _the_extractor() -> Any:
    """
    Return the `tooprolix` extractor to measure through; no honest one can exist here.

    The pyo3 module no longer ships, so anything answering to the name is stale, and `verify` cannot
    catch it (the recorded runs came from the same old code). The import is performed rather than
    forecast with `find_spec`: a meta-path finder can answer the two differently.

    # Raises
    `ModuleNotFoundError` for this name (nothing answered: a clean machine). `StaleExtensionError`
    for any other outcome, naming what answered.
    """
    try:
        # By name: a compiled extension's exports are invisible to a static checker.
        module: Any = importlib.import_module("tooprolix")
    except BaseException as error:
        # `BaseException`: an init calling `sys.exit()` raises `SystemExit` and would end at exit 0.
        # The name is checked because a stale module's missing dependency raises the same class.
        if isinstance(error, ModuleNotFoundError) and error.name == "tooprolix":
            raise
        location = f"something that failed while initialising ({error!r})"
    else:
        # `__path__`: the repo directory is itself named `tooprolix`, so a namespace package resolves.
        location = getattr(module, "__file__", None) or getattr(module, "__path__", None) or "<no location>"
    raise StaleExtensionError(
        f"`import tooprolix` resolved to {location}, and this repository ships no such module "
        '(`bindings = "bin"`; install-smoke.sh asserts the import raises). Whatever answered is not '
        "the shipped extractor — a stale pre-removal pyo3 build, or a directory of that name on "
        "sys.path — and measuring through it would score code that is not what ships. Take it off "
        "the import path, then re-route extraction through the CLI."
    )


def load_blocks(corpus_root: Path, runs_dir: Path) -> list[Block]:
    """
    Extract every prose block of every measured run through the `tooprolix` Python export.

    Currently always raises: `ModuleNotFoundError` on a clean machine, [`StaleExtensionError`]
    where the name resolves.
    """
    tooprolix: Any = _the_extractor()
    blocks: list[Block] = []
    counts: dict[str, int] = {}
    for run in sorted(runs_dir.glob("*.json")):
        entry = RUNS.get(run.stem)
        if entry is None or run.stat().st_size == 0:
            continue
        root, _ = entry
        walked = walked_files(corpus_root, root)
        counts[run.stem] = len(walked)
        for relative in walked:
            source = (corpus_root / relative).read_text(encoding="utf-8", errors="replace")
            lines = source.splitlines()
            for kind, start, end, normalized in tooprolix.prose_blocks(relative, source):
                blocks.append(
                    Block(
                        repo=run.stem,
                        path=relative,
                        line=start,
                        end_line=end,
                        kind=kind,
                        normalized=normalized,
                        raw="\n".join(lines[start - 1 : end]),
                    )
                )
    check_population(counts)
    return blocks


def _cli_volume_addresses(runs_dir: Path) -> set[tuple[str, int]]:
    addresses: set[tuple[str, int]] = set()
    for run in sorted(runs_dir.glob("*.json")):
        if run.stem in EXCLUDED_RUNS or run.stat().st_size == 0:
            continue
        report = json.loads(run.read_text(encoding="utf-8"))
        for finding in report["findings"]:
            if finding["code"] in {"TPX001", "TPX002"}:
                addresses.add((str(finding["path"]), int(finding["line"])))
    return addresses


def verify(blocks: Sequence[Block], runs_dir: Path) -> bool:
    """
    Replay the shipped limits over `blocks`; print the mismatch and return `False` if the CLI
    reported different volume findings.

    Only blocks with a finding are pinned here; `check_population` covers the rest.
    """
    replayed = {block.address for block in blocks if count_words(block) > SHIPPED_LIMITS.get(block.kind, 10**9)}
    reported = _cli_volume_addresses(runs_dir)
    if replayed == reported:
        print(f"verify: {len(reported)} volume findings reproduced exactly from the extractor")
        return True
    print(f"verify: MISMATCH — replayed {len(replayed)}, CLI reported {len(reported)}", file=sys.stderr)
    for address in sorted(replayed - reported):
        print(f"  only in replay: {address[0]}:{address[1]}", file=sys.stderr)
    for address in sorted(reported - replayed):
        print(f"  only in CLI:    {address[0]}:{address[1]}", file=sys.stderr)
    return False


def _units() -> dict[str, Unit]:
    tokens_norm, tokens_raw = token_counters()
    return {"words": count_words, "chars_norm": count_chars_norm, "tokens_norm": tokens_norm, "tokens_raw": tokens_raw}


def _report_calibration(blocks: Sequence[Block]) -> dict[str, set[Block]]:
    units = _units()
    words_firing = {block for block in blocks if count_words(block) > SHIPPED_LIMITS.get(block.kind, 10**9)}
    alerts_by_kind: dict[str, int] = {}
    for block in words_firing:
        alerts_by_kind[block.kind] = alerts_by_kind.get(block.kind, 0) + 1

    print("| unit | kind | threshold | alerts | words alerts |")
    print("|---|---|---|---|---|")
    fired: dict[str, set[Block]] = {"words": words_firing}
    for name, unit in units.items():
        if name == "words":
            for kind, limit in sorted(SHIPPED_LIMITS.items()):
                print(f"| words | {kind} | {limit} | {alerts_by_kind.get(kind, 0)} | {alerts_by_kind.get(kind, 0)} |")
            continue
        thresholds = calibrate(blocks, unit, alerts_by_kind)
        fired[name] = firing(blocks, unit, thresholds)
        for kind in sorted(thresholds):
            # Counted from the firing set, not echoed from `alerts_by_kind`, or the column proves nothing.
            measured = sum(1 for block in fired[name] if block.kind == kind)
            print(f"| {name} | {kind} | {thresholds[kind]} | {measured} | {alerts_by_kind.get(kind, 0)} |")
    return fired


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="AC1b volume-unit comparison")
    parser.add_argument("--verify", action="store_true", help="replay the shipped limits and stop")
    parser.add_argument("--emit", action="store_true", help="write the blind disagreement set")
    parser.add_argument("--join", type=Path, help="join a TSV of `12-char digest<TAB>verdict` back to units")
    parser.add_argument("--runs", type=Path, default=Path(__file__).resolve().parent / "runs", help="run_all.sh output")
    args = parser.parse_args(argv)

    corpus_root = os.environ.get("CORPUS_ROOT")
    if not corpus_root:
        print("error: set CORPUS_ROOT to the directory the runs were produced from", file=sys.stderr)
        return 2

    try:
        blocks = load_blocks(Path(corpus_root), args.runs)
    except PopulationError as error:
        print(f"error: the walk is not the one run_all.sh recorded — {error}", file=sys.stderr)
        return 1
    except StaleExtensionError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    print(f"blocks: {len(blocks)} from {len({block.repo for block in blocks})} runs", file=sys.stderr)

    if not verify(blocks, args.runs):
        return 1
    if args.verify:
        return 0

    fired = _report_calibration(blocks)
    words_firing = fired["words"]
    union: set[Block] = set()
    print()
    print("| unit | fires | agrees with words | disagrees |")
    print("|---|---|---|---|")
    for name in ("chars_norm", "tokens_norm", "tokens_raw"):
        differing = disagreement(words_firing, fired[name])
        union |= differing
        print(f"| {name} | {len(fired[name])} | {len(words_firing & fired[name])} | {len(differing)} |")
    print(f"\nunion of symmetric differences: **{len(union)}** blocks\n")

    if args.join:
        verdicts = dict(line.split("\t", 1) for line in args.join.read_text().splitlines() if "\t" in line)
        try:
            table = precision_table(union, fired, verdicts)
        except LabelError as error:
            print(f"error: {error}", file=sys.stderr)
            return 1
        print("| unit | proposed | true | precision |")
        print("|---|---|---|---|")
        for name in ("words", "chars_norm", "tokens_norm", "tokens_raw"):
            proposed, true = table[name]
            share = f"{true / proposed:.3f}" if proposed else "n/a"
            print(f"| {name} | {proposed} | {true} | {share} |")
        return 0

    if args.emit:
        print("<!-- blind: the proposing unit is stripped; order is sha256 of the block text -->")
        for index, block in enumerate(blind_order(union), start=1):
            print(f"\n## {index}. `{block.label}` ({block.kind})\n")
            print("\n".join(f"    {line}" for line in block.raw.splitlines()))
            print("\n**Verbose prose? (yes/no):** \n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
