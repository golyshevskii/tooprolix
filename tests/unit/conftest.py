"""Fixtures shared by the corpus tests."""

from __future__ import annotations

import io
import subprocess
import tarfile
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]

#: The commit `corpus/holdout_classification.json` was measured at; it still holds round 1's runs,
#: which are no longer in the tree.
HOLDOUT_RUNS_COMMIT = "32dfb82f78c7c6479a0bbccf64e58664f236b029"


@pytest.fixture(scope="session")
def holdout_runs(tmp_path_factory: pytest.TempPathFactory) -> Path:
    """Round 1's ten runs and sidecars, extracted from git history. Read-only: copy before mutating."""
    archive = subprocess.run(
        ["git", "-C", str(REPO_ROOT), "archive", HOLDOUT_RUNS_COMMIT, "corpus/holdout_runs"],
        capture_output=True,
        check=False,
    )
    # Fails rather than skips: a shallow clone would otherwise turn every guard below green.
    assert archive.returncode == 0, (
        f"git archive {HOLDOUT_RUNS_COMMIT} failed; the corpus tests need full history "
        f"(fetch-depth: 0): {archive.stderr.decode(errors='replace').strip()}"
    )
    root = tmp_path_factory.mktemp("history")
    with tarfile.open(fileobj=io.BytesIO(archive.stdout)) as tar:
        tar.extractall(root, filter="data")
    return root / "corpus/holdout_runs"
