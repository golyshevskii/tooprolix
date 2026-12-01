"""
Rewrite the relative addresses in README.md into absolute GitHub URLs, for the PyPI project page.

On PyPI there is no repository for a relative address to resolve against, and `twine check` does
not look at links inside the description.

Refuses: an address naming no file in the checkout; an address resolving outside the repository
(checked on the resolved path, not the text); and a README with no relative address at all, which
would mean the transformer silently stopped applying. The result is verified by rendering it with
PyPI's renderer, not by re-running the rewriting regex.

Usage (from the repository root, before maturin reads the README):

    python scripts/transform_readme.py [README.md]
"""

from __future__ import annotations

import argparse
import re
import sys
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import urlsplit

REPOSITORY = "https://github.com/golyshevskii/tooprolix"
# `main`, not the release tag: the sdist is built before release-plz creates the tag.
BLOB = f"{REPOSITORY}/blob/main/"
# Images need raw URLs: a `blob/` address is an HTML page and renders as a broken <img>.
RAW = "https://raw.githubusercontent.com/golyshevskii/tooprolix/main/"

IMAGE_SUFFIXES = frozenset({".gif", ".jpeg", ".jpg", ".png", ".svg", ".webp"})

# Fenced blocks and inline code spans are literal text and must not be rewritten.
CODE = re.compile(r"(?ms)^```.*?^```|`[^`\n]*`")

# The rewriter's reach, not the guard: `](x)`, `src=`/`href=` with either quote, and `[g]: x`
# definitions. Any other syntax is caught by `rendered_addresses` and fails the build.
ADDRESS = re.compile(
    r"\]\((?P<markdown>[^)\s]+)\)"
    r"|(?P<attribute>src|href)=(?P<quote>[\"'])(?P<html>[^\"']+)(?P=quote)"
    r"|^(?P<label>\[[^\]]+\]:[ \t]+)(?P<reference>\S+)",
    re.MULTILINE,
)


class ReadmeNotInExpectedFormatError(ValueError):
    """The README is not the document this transformer knows how to make PyPI-safe."""


def _is_relative(address: str) -> bool:
    """
    Whether `address` needs a repository to resolve against.

    Decided by `urlsplit`, not `":" in address`: `1:missing.md` is relative (a scheme starts with a
    letter) and `//host/x.svg` is not.
    """
    parsed = urlsplit(address)
    # A bare `#anchor` has neither scheme nor authority, so it is named explicitly.
    return not (parsed.scheme or parsed.netloc or address.startswith("#"))


def _prose_spans(text: str) -> list[tuple[int, int]]:
    spans: list[tuple[int, int]] = []
    cursor = 0
    for code in CODE.finditer(text):
        spans.append((cursor, code.start()))
        cursor = code.end()
    spans.append((cursor, len(text)))
    return spans


def relative_addresses(text: str) -> list[str]:
    """
    Relative addresses the rewriter can see, in document order.

    Not the verifier: it is blind to any syntax `ADDRESS` lacks; [`rendered_addresses`] checks.
    """
    found = [
        match["markdown"] or match["html"] or match["reference"]
        for start, end in _prose_spans(text)
        for match in ADDRESS.finditer(text, start, end)
    ]
    return [address for address in found if _is_relative(address)]


class _Addresses(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.found: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        self.found.extend(value for name, value in attrs if name in {"href", "src"} and value)

    # Void tags like `<img src=...>` can arrive here instead of `handle_starttag`.
    def handle_startendtag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        self.handle_starttag(tag, attrs)


class _CodeText(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.blocks: list[str] = []
        self._depth = 0
        self._current: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        if tag in {"pre", "code"}:
            self._depth += 1

    def handle_endtag(self, tag: str) -> None:
        if tag not in {"pre", "code"}:
            return
        self._depth -= 1
        # Outermost only: highlighted fences are `<pre><code>…`, so inner ones would double-count.
        if self._depth == 0:
            self.blocks.append("".join(self._current))
            self._current.clear()

    def handle_data(self, data: str) -> None:
        if self._depth:
            self._current.append(data)


def code_content(text: str) -> list[str]:
    """
    Return the text of every code block and code span `text` renders to, in document order.

    Catches code the rewriter corrupted, which [`rendered_addresses`] cannot see: a link inside a
    fence renders as text either way. Comparing rendered code covers every fence syntax without
    [`CODE`] having to know it.
    """
    parser = _CodeText()
    parser.feed(_render(text))
    parser.close()
    return parser.blocks


def rendered_addresses(text: str) -> list[str]:
    """
    Every `href`/`src` the PyPI renderer produces for `text`, in document order.

    The independent half of the guard: it must not reuse the rewriter's regex, or it would be blind
    exactly where the rewriter is. `readme_renderer` is what PyPI renders descriptions with.
    """
    parser = _Addresses()
    parser.feed(_render(text))
    parser.close()
    return parser.found


def _render(text: str) -> str:
    """`text` as PyPI will render it, or raise — never a silent skip."""
    try:
        import readme_renderer.markdown
    except ImportError as error:  # pragma: no cover - exercised by the workflow, not by a unit test
        # Fail closed: skipping would silently disable both verifiers.
        message = (
            "readme_renderer is required to verify the transformed README (it is what PyPI renders "
            "with). Install it: uv run --with 'readme_renderer[md]' ..."
        )
        raise ReadmeNotInExpectedFormatError(message) from error

    html = readme_renderer.markdown.render(text)
    if html is None:
        message = "readme_renderer refused to render the README; PyPI would show it as plain text"
        raise ReadmeNotInExpectedFormatError(message)
    return html


def _absolute(address: str, root: Path) -> str:
    """
    Make `address` absolute, or raise if it is not a file inside this repository.

    Only the URL path names a file (a fragment or query points inside it), and it must be a file,
    not a directory. The published URL keeps the author's spelling verbatim, fragment included;
    the path is normalised only to decide.
    """
    resolved_root = root.resolve()
    path = urlsplit(address).path
    if not path:
        message = f"README address {address!r} carries no path, so it names nothing to resolve"
        raise ReadmeNotInExpectedFormatError(message)
    target = (resolved_root / path).resolve()
    # Resolved, not lexical: `../` and symlinks out of the tree pass a text prefix test.
    if not target.is_relative_to(resolved_root):
        message = f"README address {address!r} points outside the repository, to {target}"
        raise ReadmeNotInExpectedFormatError(message)
    if not target.is_file():
        # Two words suffice for a git checkout, which holds only files, directories and symlinks.
        found = "a directory" if target.is_dir() else "missing"
        message = f"README address {address!r} names no file in the repository ({target} is {found})"
        raise ReadmeNotInExpectedFormatError(message)

    base = RAW if target.suffix.lower() in IMAGE_SUFFIXES else BLOB
    return f"{base}{address}"


def transform(text: str, root: Path) -> str:
    """`text` with every relative address rewritten against `root`'s canonical GitHub URLs."""
    if not relative_addresses(text):
        message = (
            "README.md is not in the expected format: no relative address found. Either the "
            "document was restructured and this transformer no longer applies, or it has already "
            "been transformed — both mean the build is about to publish something nobody checked."
        )
        raise ReadmeNotInExpectedFormatError(message)

    def replace(match: re.Match[str]) -> str:
        address = match["markdown"] or match["html"] or match["reference"]
        if not _is_relative(address):
            return match[0]
        absolute = _absolute(address, root)
        if match["markdown"]:
            return f"]({absolute})"
        if match["reference"]:
            return f"{match['label']}{absolute}"
        # Keep the original quote character: only the address is ours to change.
        return f"{match['attribute']}={match['quote']}{absolute}{match['quote']}"

    # Not `ADDRESS.sub` on a slice: a slice starting mid-line would let `^` match there.
    pieces: list[str] = []
    cursor = 0
    for start, end in _prose_spans(text):
        for match in ADDRESS.finditer(text, start, end):
            replacement = replace(match)
            if replacement != match[0]:
                pieces.append(text[cursor : match.start()])
                pieces.append(replacement)
                cursor = match.end()
    pieces.append(text[cursor:])
    rewritten = "".join(pieces)

    # Verify the rendered output, not with the rewriter's own regex.
    if survivors := [address for address in rendered_addresses(rewritten) if _is_relative(address)]:
        message = f"relative addresses survived the transformation: {survivors}"
        raise ReadmeNotInExpectedFormatError(message)

    # The check above cannot see code the rewriter corrupted; see [`code_content`].
    if code_content(text) != code_content(rewritten):
        message = (
            "the transformation changed code content. A fenced block, an indented block or a code "
            "span is literal text and must survive byte for byte; `CODE` did not recognise the "
            "form used, so an address inside it was rewritten. Widen `CODE` to cover it."
        )
        raise ReadmeNotInExpectedFormatError(message)
    return rewritten


def main(argv: list[str] | None = None) -> int:
    """Rewrite the README in place; return 0, or 1 with the reason on stderr."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[1] if __doc__ else None)
    parser.add_argument(
        "readme", nargs="?", default="README.md", type=Path, help="the README to rewrite in place (default: README.md)"
    )
    arguments = parser.parse_args(argv)

    readme: Path = arguments.readme
    try:
        text = readme.read_text(encoding="utf-8")
    except OSError as error:
        print(f"error: could not read {readme}: {error}", file=sys.stderr)
        return 1

    try:
        # GitHub resolves README addresses relative to the README's directory.
        rewritten = transform(text, root=readme.parent)
    except ReadmeNotInExpectedFormatError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1

    readme.write_text(rewritten, encoding="utf-8")
    print(f"transform_readme: rewrote {len(relative_addresses(text))} relative addresses in {readme}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
