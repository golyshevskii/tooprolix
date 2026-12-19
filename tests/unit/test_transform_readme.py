"""
Guards for `scripts/transform_readme.py`, the README rewriter the wheel/sdist build runs before
maturin reads `readme = "README.md"`.

Failure modes covered: an address missed, rewritten to a missing file, a README with no relative
address passing silently, and a verifier sharing the rewriter's regex.

Run: make test
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import pytest
from transform_readme import (
    BLOB,
    RAW,
    ReadmeNotInExpectedFormatError,
    _absolute,
    code_content,
    relative_addresses,
    rendered_addresses,
    transform,
)

REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / "scripts" / "transform_readme.py"


def unresolvable_addresses(text: str) -> list[str]:
    """Relative addresses of `text` that `_absolute` rejects; reuses the script's own resolution."""
    missing: list[str] = []
    for address in relative_addresses(text):
        try:
            _absolute(address, REPO_ROOT)
        except ReadmeNotInExpectedFormatError as error:
            missing.append(f"{address}: {error}")
    return missing


class TestRelativeAddressesAreMadeAbsolute:
    """One case per address syntax the README uses: markdown targets and HTML attributes."""

    def test_a_relative_markdown_link_becomes_a_blob_url(self) -> None:
        text = "see the [CLI contract](docs/cli-contract.md).\n"

        assert transform(text, root=REPO_ROOT) == f"see the [CLI contract]({BLOB}docs/cli-contract.md).\n"

    def test_a_relative_image_source_becomes_a_raw_url(self) -> None:
        # A `blob/` URL is an HTML page and would render as a broken image.
        text = '<img src="assets/TPX.gif" width="128">\n'

        assert transform(text, root=REPO_ROOT) == f'<img src="{RAW}assets/TPX.gif" width="128">\n'

    def test_a_relative_html_href_becomes_a_blob_url(self) -> None:
        text = '<a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT-12130f.svg" alt="MIT"></a>\n'

        assert transform(text, root=REPO_ROOT) == (
            f'<a href="{BLOB}LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT-12130f.svg" alt="MIT"></a>\n'
        )

    @pytest.mark.parametrize(
        ("address", "target"),
        [
            ("docs/cli-contract.md#exit-codes", "docs/cli-contract.md"),
            ("docs/rules-and-configuration.md?plain=1", "docs/rules-and-configuration.md"),
            ("docs/cli-contract.md?plain=1#exit-codes", "docs/cli-contract.md"),
        ],
    )
    def test_a_link_to_a_section_of_a_document_resolves_against_the_document(self, address: str, target: str) -> None:
        """Only the path is looked up on disk; the rewritten URL keeps the fragment and query."""
        text = f"see the [contract]({address}).\n"

        assert transform(text, root=REPO_ROOT) == f"see the [contract]({BLOB}{address}).\n"
        assert (REPO_ROOT / target).is_file(), "the fixture must name a document that really exists"

    @pytest.mark.parametrize(
        "address",
        [
            "https://github.com/astral-sh/ruff",
            "https://img.shields.io/badge/license-MIT-12130f.svg",
            "#quick-start",
            "mailto:someone@example.com",
            # Protocol-relative: resolves against the page's scheme, not the repository.
            "//img.shields.io/badge/x.svg",
        ],
    )
    def test_an_address_that_already_resolves_from_anywhere_is_left_alone(self, address: str) -> None:
        # `[real](LICENSE-MIT)` is there because a document with no relative address is refused.
        text = f'[x]({address}) and <a href="{address}">y</a> and [real](LICENSE-MIT)\n'

        transformed = transform(text, root=REPO_ROOT)

        assert transformed == text.replace("(LICENSE-MIT)", f"({BLOB}LICENSE-MIT)")
        assert transformed.count(address) == 2


class TestTheRealReadmeIsFullyResolved:
    """Grades the transformed bytes of the real README."""

    def test_the_repository_readme_carries_the_relative_addresses_this_script_exists_for(self) -> None:
        found = relative_addresses((REPO_ROOT / "README.md").read_text(encoding="utf-8"))

        assert len(found) >= 8, f"expected the measured relative addresses, found {found}"

    def test_no_relative_address_survives_the_transformation(self) -> None:
        transformed = transform((REPO_ROOT / "README.md").read_text(encoding="utf-8"), root=REPO_ROOT)

        assert relative_addresses(transformed) == []

    def test_every_relative_address_in_the_readme_names_a_file_that_exists(self) -> None:
        # Read from the README, not a list, so a new link is covered too.
        assert unresolvable_addresses((REPO_ROOT / "README.md").read_text(encoding="utf-8")) == []

    def test_a_section_link_would_pass_this_check_too(self) -> None:
        """The artifact check must accept exactly what the transformer accepts."""
        assert unresolvable_addresses("see the [contract](docs/cli-contract.md#exit-codes).\n") == []


class TestTheShapesTheSharedRegexWasBlindTo:
    """Shapes a regex-based verifier would miss, asserted through `transform`."""

    def test_a_reference_style_link_definition_is_rewritten(self) -> None:
        text = "See the [guide][g] for more.\n\n[g]: docs/cli-contract.md\n"

        assert transform(text, root=REPO_ROOT) == (f"See the [guide][g] for more.\n\n[g]: {BLOB}docs/cli-contract.md\n")

    def test_a_single_quoted_html_attribute_is_rewritten(self) -> None:
        text = "<a href='docs/rules-and-configuration.md'>rules</a>\n"

        assert transform(text, root=REPO_ROOT) == f"<a href='{BLOB}docs/rules-and-configuration.md'>rules</a>\n"

    def test_an_address_inside_a_fenced_code_block_is_left_alone(self) -> None:
        text = "[real](LICENSE-MIT)\n\n```markdown\n[an example](docs/cli-contract.md)\n```\n"

        transformed = transform(text, root=REPO_ROOT)

        assert "```markdown\n[an example](docs/cli-contract.md)\n```" in transformed
        assert transformed.count(BLOB) == 1

    def test_an_address_inside_an_inline_code_span_is_left_alone(self) -> None:
        text = "[real](LICENSE-MIT) and `see [x](docs/cli-contract.md)` verbatim.\n"

        transformed = transform(text, root=REPO_ROOT)

        assert "`see [x](docs/cli-contract.md)`" in transformed
        assert transformed.count(BLOB) == 1

    def test_a_shape_the_rewriter_misses_is_a_build_failure_not_a_silent_pass(self) -> None:
        # The unquoted attribute is deliberately unhandled by the rewriter; the renderer still sees it.
        with pytest.raises(ReadmeNotInExpectedFormatError, match="survived"):
            transform("[real](LICENSE-MIT) <a href=docs/cli-contract.md>x</a>\n", root=REPO_ROOT)


class TestTheTransformNeverChangesCode:
    """
    `rendered_addresses` cannot see corrupted code (a link in a fence renders as text either way),
    so rendered code is compared before and after. `CODE` deliberately knows only backticks: a
    README with a `~~~` or indented block holding a relative address fails the build until `CODE`
    is widened.
    """

    def test_a_tilde_fence_stops_the_build_instead_of_being_corrupted(self) -> None:
        text = "[real](LICENSE-MIT)\n\n~~~markdown\n[x](docs/cli-contract.md)\n~~~\n"

        with pytest.raises(ReadmeNotInExpectedFormatError, match="changed code content"):
            transform(text, root=REPO_ROOT)

    def test_an_indented_code_block_stops_the_build_too(self) -> None:
        # Never enumerated in the script; covered by comparing rendered code.
        text = "[real](LICENSE-MIT)\n\nAn example:\n\n    [x](docs/cli-contract.md)\n"

        with pytest.raises(ReadmeNotInExpectedFormatError, match="changed code content"):
            transform(text, root=REPO_ROOT)

    def test_code_content_is_read_off_the_render_not_off_the_source(self) -> None:
        assert code_content("```\nA\n```\n") == code_content("~~~\nA\n~~~\n") == ["A\n"]


class TestTheVerifierDoesNotShareTheRewritersEyes:
    """`rendered_addresses` shares no regex with the rewriter, so it sees shapes the rewriter cannot."""

    def test_it_sees_an_address_the_rewriting_regex_cannot(self) -> None:
        source = "<a href=docs/cli-contract.md>bare</a>\n"

        assert relative_addresses(source) == []
        assert rendered_addresses(source) == ["docs/cli-contract.md"]

    def test_it_does_not_see_addresses_inside_code(self) -> None:
        source = "```\n[x](docs/cli-contract.md)\n```\n\n`[y](LICENSE-MIT)`\n"

        assert rendered_addresses(source) == []

    def test_it_reports_the_absolute_urls_it_finds_so_the_caller_can_judge_them(self) -> None:
        assert rendered_addresses(f"[x]({BLOB}LICENSE-MIT)\n") == [f"{BLOB}LICENSE-MIT"]


class TestItFailsLoudRatherThanSilently:
    """`twine check` never looks at links, so unexpected input must fail the build here."""

    def test_a_readme_with_no_relative_address_is_a_build_failure(self) -> None:
        with pytest.raises(ReadmeNotInExpectedFormatError, match="no relative address"):
            transform("# tooprolix\n\nAll [absolute](https://example.com/x).\n", root=REPO_ROOT)

    def test_a_relative_address_naming_a_missing_file_is_a_build_failure(self) -> None:
        # Pinned alongside the directory wording so the two reasons cannot collapse into one.
        with pytest.raises(ReadmeNotInExpectedFormatError, match="docs/moved-away.md.* is missing"):
            transform("see [the contract](docs/moved-away.md).\n", root=REPO_ROOT)

    @pytest.mark.parametrize("address", ["docs", "docs/", ".", "./", "docs/..", "docs/.", "LICENSE-MIT/..#missing"])
    def test_an_address_that_resolves_to_a_directory_is_a_build_failure(self, address: str) -> None:
        """
        `Path.exists()` is true of directories; the message must say "a directory", not "missing".

        `LICENSE-MIT/..#missing` normalises to the root once the fragment is split off.
        """
        with pytest.raises(ReadmeNotInExpectedFormatError, match="names no file .* is a directory"):
            transform(f"[real](LICENSE-MIT) [bad]({address})\n", root=REPO_ROOT)

    @pytest.mark.parametrize("address", ["?plain=1", "?raw=true"])
    def test_a_query_with_no_document_in_front_of_it_is_a_build_failure(self, address: str) -> None:
        """A query-only address has an empty path, and `root / ""` is the root, which exists."""
        with pytest.raises(ReadmeNotInExpectedFormatError, match="carries no path"):
            transform(f"[real](LICENSE-MIT) [bad]({address})\n", root=REPO_ROOT)

    @pytest.mark.parametrize("address", ["1:missing.md", "2024:notes.md", "9:x/y.md"])
    def test_a_colon_that_is_not_a_url_scheme_is_still_a_relative_address(self, address: str) -> None:
        # A URL scheme starts with a letter (RFC 3986), so these are relative.
        with pytest.raises(ReadmeNotInExpectedFormatError, match="names no file"):
            transform(f"[real](LICENSE-MIT) [bad]({address})\n", root=REPO_ROOT)

    def test_an_address_that_escapes_the_repository_is_a_build_failure(self) -> None:
        # Exists on this machine, not on GitHub.
        with pytest.raises(ReadmeNotInExpectedFormatError, match="outside the repository"):
            transform("see [up there](../AGENTS.md).\n", root=REPO_ROOT)


class TestTheGuardIsWiredIntoTheEntryPoint:
    """Runs the script as the workflow does: a failure must reach the shell as a non-zero exit."""

    def _run(self, readme: Path) -> subprocess.CompletedProcess[str]:
        return subprocess.run([sys.executable, str(SCRIPT), str(readme)], capture_output=True, text=True, check=False)

    def test_it_rewrites_the_file_in_place_and_exits_zero(self, tmp_path: Path) -> None:
        # Addresses resolve against the README's directory, so the target must exist there.
        (tmp_path / "docs").mkdir()
        (tmp_path / "docs" / "cli-contract.md").write_text("x\n", encoding="utf-8")
        readme = tmp_path / "README.md"
        readme.write_text("see [the contract](docs/cli-contract.md).\n", encoding="utf-8")

        result = self._run(readme)

        assert result.returncode == 0, result.stderr
        assert readme.read_text(encoding="utf-8") == f"see [the contract]({BLOB}docs/cli-contract.md).\n"

    def test_a_corrupted_readme_exits_non_zero_and_says_why(self, tmp_path: Path) -> None:
        readme = tmp_path / "README.md"
        readme.write_text("# tooprolix\n\nNothing relative in here.\n", encoding="utf-8")

        result = self._run(readme)

        assert result.returncode != 0
        assert "no relative address" in result.stderr
