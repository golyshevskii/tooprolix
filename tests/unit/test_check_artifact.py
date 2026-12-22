"""
Guards for `scripts/check_artifact.py`, so no check can be quietly deleted from `_problems`.

Archives are built by hand, not by maturin: fast enough for `make test`, and they pin what this
script refuses rather than what maturin does today. The workflow grades the real artifacts.
"""

from __future__ import annotations

import io
import tarfile
import zipfile
from pathlib import Path

import pytest
from check_artifact import REQUIRED_HEADERS, REQUIRED_LICENSE_FILES, main, tag_set

DESCRIPTION = "# tooprolix\n\nThe transformed README.\n"
EXPECTED_LICENSE_FILES = ("LICENSE-APACHE", "LICENSE-MIT", "THIRD-PARTY-LICENSES.html")
PROJECT_ROOT = Path(__file__).resolve().parents[2]
EXPECTED_LICENSE_BYTES = {path: (PROJECT_ROOT / path).read_bytes() for path in EXPECTED_LICENSE_FILES}
LICENSE_HEADERS = "".join(f"License-File: {path}\n" for path in EXPECTED_LICENSE_FILES)
HEADERS = (
    "Metadata-Version: 2.4\nName: tooprolix\nVersion: 0.0.0\n"
    f"License-Expression: MIT OR Apache-2.0\n{LICENSE_HEADERS}Requires-Python: >=3.11\n"
)


def _metadata(headers: str = HEADERS, description: str = DESCRIPTION) -> bytes:
    return f"{headers}\n{description}".encode()


def _licence_files(missing: str | None, replaced: tuple[str, bytes] | None) -> list[tuple[str, bytes]]:
    """Every required licence file with its committed bytes, minus `missing`, with `replaced` swapped in."""
    contents = {**EXPECTED_LICENSE_BYTES, **dict([replaced] if replaced else [])}
    return [(name, data) for name, data in contents.items() if name != missing]


#: Filename carries the compressed tag set; `.dist-info/WHEEL` has one `Tag:` line per tag.
MANYLINUX_COMPRESSED = "py3-none-manylinux_2_17_x86_64.manylinux2014_x86_64"
MANYLINUX_WHEEL_LINES = "Wheel-Version: 1.0\nTag: py3-none-manylinux_2_17_x86_64\nTag: py3-none-manylinux2014_x86_64\n"


def _wheel(
    path: Path,
    *,
    metadata: bytes | None = None,
    missing: str | None = None,
    replaced: tuple[str, bytes] | None = None,
    compressed: str = "py3-none-any",
    wheel_file: str | None = None,
) -> Path:
    wheel = path / f"tooprolix-0.0.0-{compressed}.whl"
    with zipfile.ZipFile(wheel, "w") as archive:
        archive.writestr("tooprolix-0.0.0.dist-info/METADATA", metadata or _metadata())
        archive.writestr("tooprolix-0.0.0.dist-info/WHEEL", wheel_file or f"Wheel-Version: 1.0\nTag: {compressed}\n")
        archive.writestr("tooprolix-0.0.0.data/scripts/tooprolix", b"\x7fELF")
        for name, data in _licence_files(missing, replaced):
            archive.writestr(f"tooprolix-0.0.0.dist-info/licenses/{name}", data)
    return wheel


def _sdist(
    path: Path,
    *,
    metadata: bytes | None = None,
    missing: str | None = None,
    replaced: tuple[str, bytes] | None = None,
    docs: bool = True,
) -> Path:
    sdist = path / "tooprolix-0.0.0.tar.gz"
    with tarfile.open(sdist, "w:gz") as archive:

        def add(name: str, data: bytes) -> None:
            info = tarfile.TarInfo(name)
            info.size = len(data)
            archive.addfile(info, io.BytesIO(data))

        add("tooprolix-0.0.0/PKG-INFO", metadata or _metadata())
        for name, data in _licence_files(missing, replaced):
            add(f"tooprolix-0.0.0/{name}", data)
        if docs:
            add("tooprolix-0.0.0/docs/cli-contract.md", b"x\n")
            add("tooprolix-0.0.0/docs/rules-and-configuration.md", b"x\n")
    return sdist


@pytest.fixture
def readme(tmp_path: Path) -> Path:
    path = tmp_path / "README.md"
    path.write_text(DESCRIPTION, encoding="utf-8")
    return path


class TestAnHonestArtifactPasses:
    """The floor. Without these, every refusal below could be "it always fails"."""

    def test_a_complete_wheel_passes(self, tmp_path: Path, readme: Path) -> None:
        assert main([str(_wheel(tmp_path)), str(readme)]) == 0

    def test_a_complete_sdist_passes(self, tmp_path: Path, readme: Path) -> None:
        assert main([str(_sdist(tmp_path)), str(readme)]) == 0

    def test_the_required_licence_paths_are_the_release_contract(self) -> None:
        assert REQUIRED_LICENSE_FILES == EXPECTED_LICENSE_FILES


class TestEachPromiseIsRefusedSeparately:
    """One case per promise: a single "something is wrong" test passes on a script checking only one."""

    @pytest.mark.parametrize("kind", ["wheel", "sdist"])
    @pytest.mark.parametrize("required", EXPECTED_LICENSE_FILES)
    def test_each_required_licence_declaration_is_required(
        self, tmp_path: Path, readme: Path, kind: str, required: str
    ) -> None:
        headers = HEADERS.replace(f"License-File: {required}\n", "")
        archive = (
            _wheel(tmp_path, metadata=_metadata(headers))
            if kind == "wheel"
            else _sdist(tmp_path, metadata=_metadata(headers))
        )

        assert main([str(archive), str(readme)]) == 1

    @pytest.mark.parametrize("kind", ["wheel", "sdist"])
    @pytest.mark.parametrize("required", EXPECTED_LICENSE_FILES)
    def test_each_declared_required_licence_file_must_exist(
        self, tmp_path: Path, readme: Path, kind: str, required: str
    ) -> None:
        archive = _wheel(tmp_path, missing=required) if kind == "wheel" else _sdist(tmp_path, missing=required)

        assert main([str(archive), str(readme)]) == 1

    @pytest.mark.parametrize("kind", ["wheel", "sdist"])
    @pytest.mark.parametrize("required", EXPECTED_LICENSE_FILES)
    @pytest.mark.parametrize("contents", [b"", b"not the committed licence bytes\n"])
    def test_each_required_licence_file_must_match_the_committed_bytes(
        self, tmp_path: Path, readme: Path, kind: str, required: str, contents: bytes
    ) -> None:
        replaced = (required, contents)
        archive = _wheel(tmp_path, replaced=replaced) if kind == "wheel" else _sdist(tmp_path, replaced=replaced)

        assert main([str(archive), str(readme)]) == 1

    @pytest.mark.parametrize("expression", ["MIT", "Apache-2.0", "Apache-2.0 OR MIT"])
    def test_a_licence_that_is_not_the_dual_licence_fails(self, tmp_path: Path, readme: Path, expression: str) -> None:
        # One half alone is the likeliest regression; the swapped order is the same licence, spelt
        # differently from the `pyproject.toml` value the contract pins.
        headers = HEADERS.replace("License-Expression: MIT OR Apache-2.0", f"License-Expression: {expression}")

        assert main([str(_wheel(tmp_path, metadata=_metadata(headers))), str(readme)]) == 1

    def test_an_sdist_without_the_documents_the_readme_links_to_fails(self, tmp_path: Path, readme: Path) -> None:
        # `exclude = ["corpus/", "docs/"]` in Cargo.toml passes `twine check`.
        assert main([str(_sdist(tmp_path, docs=False)), str(readme)]) == 1

    @pytest.mark.parametrize("kind", ["wheel", "sdist"])
    def test_a_python_floor_that_is_not_the_one_the_project_promises_fails(
        self, tmp_path: Path, readme: Path, kind: str
    ) -> None:
        # `>=3.12` is the corpus tooling's floor, the likeliest regression; it would lock out 3.11.
        metadata = _metadata(HEADERS.replace("Requires-Python: >=3.11", "Requires-Python: >=3.12"))
        archive = _wheel(tmp_path, metadata=metadata) if kind == "wheel" else _sdist(tmp_path, metadata=metadata)

        assert main([str(archive), str(readme)]) == 1

    @pytest.mark.parametrize("kind", ["wheel", "sdist"])
    @pytest.mark.parametrize("header", sorted(REQUIRED_HEADERS))
    def test_a_header_stated_twice_fails_even_when_the_first_value_is_right(
        self, tmp_path: Path, readme: Path, kind: str, header: str
    ) -> None:
        # `email.message.get` sees only the first occurrence, while an installer may honour the last.
        metadata = _metadata(f"{HEADERS}{header}: something else\n")
        archive = _wheel(tmp_path, metadata=metadata) if kind == "wheel" else _sdist(tmp_path, metadata=metadata)

        assert main([str(archive), str(readme)]) == 1

    @pytest.mark.parametrize("kind", ["wheel", "sdist"])
    def test_a_declared_licence_file_that_is_not_in_the_archive_fails(
        self, tmp_path: Path, readme: Path, kind: str
    ) -> None:
        # Every declared licence file must be present, not just the required ones.
        metadata = _metadata(f"{HEADERS}License-File: NOTICE\n")
        archive = _wheel(tmp_path, metadata=metadata) if kind == "wheel" else _sdist(tmp_path, metadata=metadata)

        assert main([str(archive), str(readme)]) == 1

    @pytest.mark.parametrize("kind", ["wheel", "sdist"])
    def test_a_licence_file_outside_the_place_installers_read_fails(
        self, tmp_path: Path, readme: Path, kind: str
    ) -> None:
        build = _wheel if kind == "wheel" else _sdist
        archive = build(tmp_path, missing="LICENSE-MIT")
        stray = EXPECTED_LICENSE_BYTES["LICENSE-MIT"]
        if kind == "wheel":
            with zipfile.ZipFile(archive, "a") as members:
                members.writestr("wrong/LICENSE-MIT", stray)
        else:
            with tarfile.open(archive) as members:
                kept = [(member, members.extractfile(member)) for member in members.getmembers()]
                contents = [(member, handle.read()) for member, handle in kept if handle is not None]
            info = tarfile.TarInfo("tooprolix-0.0.0/wrong/LICENSE-MIT")
            info.size = len(stray)
            with tarfile.open(archive, "w:gz") as members:
                for member, data in [*contents, (info, stray)]:
                    members.addfile(member, io.BytesIO(data))

        assert main([str(archive), str(readme)]) == 1

    def test_a_second_license_file_is_accepted_when_its_file_is_in_the_archive(
        self, tmp_path: Path, readme: Path
    ) -> None:
        # `License-File` is multiple-use; the spec does not forbid extra declarations.
        wheel = _wheel(tmp_path, metadata=_metadata(f"{HEADERS}License-File: NOTICE\n"))
        with zipfile.ZipFile(wheel, "a") as archive:
            archive.writestr("tooprolix-0.0.0.dist-info/licenses/NOTICE", "third-party notices\n")

        assert main([str(wheel), str(readme)]) == 0

    @pytest.mark.parametrize("kind", ["wheel", "sdist"])
    def test_metadata_that_did_not_parse_cleanly_fails_however_well_its_values_read(
        self, tmp_path: Path, readme: Path, kind: str
    ) -> None:
        # `email` recovers the right values anyway, but an installer need not guess the same way.
        metadata = f"{HEADERS}{DESCRIPTION}".encode()  # no blank line between headers and body
        archive = _wheel(tmp_path, metadata=metadata) if kind == "wheel" else _sdist(tmp_path, metadata=metadata)

        assert main([str(archive), str(readme)]) == 1

    @pytest.mark.parametrize("kind", ["wheel", "sdist"])
    def test_a_description_that_is_not_the_transformed_readme_fails(
        self, tmp_path: Path, readme: Path, kind: str
    ) -> None:
        # `readme = {text = "..."}` ships another description while README.md still verifies.
        metadata = _metadata(description="Something else entirely.\n")
        archive = _wheel(tmp_path, metadata=metadata) if kind == "wheel" else _sdist(tmp_path, metadata=metadata)

        assert main([str(archive), str(readme)]) == 1


class TestTheWheelTagIsComparedLikeWithLike:
    """Filename and `Tag:` lines are both expanded to sets; only multi-tag (manylinux) wheels differ."""

    def test_a_compressed_tag_set_expands_to_every_triple_it_names(self) -> None:
        assert tag_set(MANYLINUX_COMPRESSED) == {"py3-none-manylinux_2_17_x86_64", "py3-none-manylinux2014_x86_64"}
        # The cross product, not a zip: `cp39.cp310-abi3-linux_x86_64` is four tags, not two.
        assert tag_set("py2.py3-none-any") == {"py2-none-any", "py3-none-any"}

    def test_a_real_multi_tag_manylinux_wheel_passes(self, tmp_path: Path, readme: Path) -> None:
        wheel = _wheel(tmp_path, compressed=MANYLINUX_COMPRESSED, wheel_file=MANYLINUX_WHEEL_LINES)

        assert main([str(wheel), str(readme), "--expect-tag", MANYLINUX_COMPRESSED]) == 0

    def test_a_wheel_renamed_to_claim_another_platform_is_rejected(self, tmp_path: Path, readme: Path) -> None:
        # The filename says manylinux, the archive says macOS.
        wheel = _wheel(
            tmp_path,
            compressed=MANYLINUX_COMPRESSED,
            wheel_file="Wheel-Version: 1.0\nTag: py3-none-macosx_11_0_arm64\n",
        )

        assert main([str(wheel), str(readme), "--expect-tag", MANYLINUX_COMPRESSED]) == 1

    def test_a_wheel_that_is_not_the_tag_the_matrix_promised_is_rejected(self, tmp_path: Path, readme: Path) -> None:
        # Filename and archive agree with each other, not with the matrix: wrong build target.
        wheel = _wheel(tmp_path, compressed="py3-none-macosx_11_0_arm64")

        assert main([str(wheel), str(readme), "--expect-tag", MANYLINUX_COMPRESSED]) == 1

    def test_a_wheel_missing_only_one_of_the_promised_platform_tags_is_rejected(
        self, tmp_path: Path, readme: Path
    ) -> None:
        # Set equality, not subset.
        wheel = _wheel(
            tmp_path,
            compressed=MANYLINUX_COMPRESSED,
            wheel_file="Wheel-Version: 1.0\nTag: py3-none-manylinux_2_17_x86_64\n",
        )

        assert main([str(wheel), str(readme), "--expect-tag", MANYLINUX_COMPRESSED]) == 1


class TestLineEndingsAreNotADifferenceInTheDescription:
    """The Windows runner checks out CRLF; line endings are the only normalisation allowed."""

    def test_a_crlf_description_still_matches_an_lf_readme(self, tmp_path: Path, readme: Path) -> None:
        crlf = _metadata(description=DESCRIPTION.replace("\n", "\r\n"))

        assert main([str(_wheel(tmp_path, metadata=crlf)), str(readme)]) == 0

    def test_normalising_line_endings_does_not_make_the_check_lenient(self, tmp_path: Path, readme: Path) -> None:
        crlf_but_wrong = _metadata(description="Something else entirely.\r\n")

        assert main([str(_wheel(tmp_path, metadata=crlf_but_wrong)), str(readme)]) == 1


class TestItRefusesWhatItCannotGrade:
    """A gate that shrugs at input it does not understand is a gate that is off."""

    def test_an_archive_of_an_unknown_kind_is_refused(self, tmp_path: Path, readme: Path) -> None:
        other = tmp_path / "tooprolix-0.0.0.zip"
        other.write_bytes(b"not a wheel")

        assert main([str(other), str(readme)]) == 2

    def test_a_wheel_with_no_metadata_at_all_is_refused(self, tmp_path: Path, readme: Path) -> None:
        wheel = tmp_path / "tooprolix-0.0.0-py3-none-any.whl"
        with zipfile.ZipFile(wheel, "w") as archive:
            archive.writestr("tooprolix-0.0.0.data/scripts/tooprolix", b"\x7fELF")

        assert main([str(wheel), str(readme)]) == 1
