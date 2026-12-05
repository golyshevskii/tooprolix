#!/usr/bin/env bash
# Install-smoke for the `tooprolix` command against a real installed distribution: the only guard
# against publishing a wheel that ships no executable, since `make test` and `cargo test` never build
# or install one. `build-artifacts.yml` runs it on the sdist, the wheel built from it, and every
# matrix wheel.
#
# Usage: scripts/install-smoke.sh <install-source> <expected-date>
#   <install-source> is anything `uv add` accepts (local wheel/sdist, or git+https://...@vX.Y.Z).
#
# Asserts:
#   1. `.venv/bin/tooprolix` exists on the filesystem.
#   2. `tooprolix --help` exits 0.
#   3. `tooprolix --version` prints the METADATA version and the caller's expected date; a build
#      without `SOURCE_DATE_EPOCH` prints `(unknown)`.
#   4. `import tooprolix` raises ModuleNotFoundError: an executable, no importable module.
#   5. A file with a known finding exits 1 and names TPX002.
#   6. A clean fixture exits 0, so 5 is not passing because everything fails.
set -euo pipefail

if [ $# -ne 2 ]; then
	echo "usage: $0 <install-source> <expected-date>" >&2
	echo "  a matrix wheel: $0 dist/x.whl \"\$(git log -1 --format=%cs)\"" >&2
	echo "  offline sdist:  $0 dist/x.tar.gz unknown" >&2
	echo "  after the tag:  $0 git+https://github.com/golyshevskii/tooprolix@vX.Y.Z \\" >&2
	echo "                     \"\$(git log -1 --format=%cs vX.Y.Z)\"" >&2
	echo >&2
	echo "  <expected-date> is REQUIRED — see the note on the oracle below. The publication task" >&2
	echo "  reads it from the tag it is publishing: \`git log -1 --format=%cs <tag>\`." >&2
	exit 2
fi

source_spec="$1"
# REQUIRED oracle: without a caller-supplied date, a wheel repacked around another commit's binary
# passed as a shape check. CI knows the commit, the publication task the tag. `unknown` is legal: it is
# what an offline sdist install produces.
expected_date="$2"
# `-P` on every `pwd`: the checks below compare paths, and `./`, `..` and symlinks defeat a lexical
# comparison. Resolve first, compare after.
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"

# A local path is made absolute, because the install runs from a different working directory.
if [ -e "$source_spec" ]; then
	source_spec="$(cd "$(dirname "$source_spec")" && pwd -P)/$(basename "$source_spec")"
fi

# Exported uv variables can point the run at a venv that already has tooprolix, giving a false pass on
# an empty wheel. Three layers, since a blocklist rots: clear the redirecting variables, require the
# executable inside the scratch venv after install, and disable uv's cache (below).
unset UV_PROJECT_ENVIRONMENT UV_NO_SYNC VIRTUAL_ENV

# Layer 3: uv caches the wheel it builds from an sdist without keying on the build environment, so a
# second install of the same tarball answers with the first build's binary (wrong `SOURCE_DATE_EPOCH`).
export UV_NO_CACHE=1

work="$(cd "$(mktemp -d "${TMPDIR:-/tmp}/tooprolix-smoke.XXXXXX")" && pwd -P)"
# Installed before the boundary check, which would otherwise leave the directory it rejects. Signals
# too: an EXIT-only trap does not run on Ctrl-C or SIGPIPE.
trap 'rm -rf "$work"' EXIT HUP INT TERM PIPE

# The scratch project must sit outside this repository and every enclosing checkout: a parent
# `.gitignore` once swallowed a scratch install. The boundary is derived, not hardcoded: the highest
# ancestor with `.git` or `.gitignore`. Both sides are `pwd -P`, so `./`, `..` and symlinks are gone.
boundary="$repo"
probe="$(dirname "$repo")"
while [ "$probe" != "/" ]; do
	if [ -e "$probe/.git" ] || [ -f "$probe/.gitignore" ]; then
		boundary="$probe"
	fi
	probe="$(dirname "$probe")"
done

case "$work/" in
"$boundary"/*)
	echo "error: the scratch project landed at $work, inside the checkout at $boundary." >&2
	echo "       Its .gitignore rules would apply to the install; set TMPDIR outside it." >&2
	exit 2
	;;
esac

# `<want-rc> <needle-or-empty> <command...>`, printing what actually happened either way. It grades
# the artifact — the real exit code and the real bytes on stdout/stderr — not a claim about it.
run_check() {
	local want_rc="$1" needle="$2" output rc
	shift 2

	set +e
	output="$("$@" 2>&1)"
	rc=$?
	set -e

	printf '$ %s\n%s\n(exit %d)\n\n' "$*" "$output" "$rc"

	if [ "$rc" -ne "$want_rc" ]; then
		echo "FAIL: expected exit $want_rc from '$*', got $rc" >&2
		return 1
	fi
	if [ -n "$needle" ] && ! printf '%s' "$output" | grep -q -- "$needle"; then
		echo "FAIL: expected '$needle' in the output of '$*'" >&2
		return 1
	fi
}

echo "install-smoke: source=$source_spec"
echo "install-smoke: scratch project=$work"
echo

cd "$work"
uv init --name tooprolix-smoke >/dev/null
uv add "$source_spec"
echo

# Layer 2: the command must exist in this scratch venv, whatever uv was told. Windows venvs use
# `Scripts/*.exe`, POSIX `bin/`; the check fails only when both are absent.
installed=""
for candidate in "$work/.venv/bin/tooprolix" "$work/.venv/Scripts/tooprolix.exe"; do
	if [ -x "$candidate" ]; then
		installed="$candidate"
		break
	fi
done
if [ -z "$installed" ]; then
	echo "FAIL: installing '$source_spec' produced no executable in $work/.venv" >&2
	echo "      (looked for bin/tooprolix and Scripts/tooprolix.exe)" >&2
	echo "      — either the wheel carries nothing under *.data/scripts/, or uv installed elsewhere." >&2
	exit 1
fi
echo "install-smoke: executable=$installed"

run_check 0 'tooprolix check <path>' uv run tooprolix --help

# The version and the date, both read off the artifact rather than off a claim about it.
#
# The expected version is the one the INSTALLED distribution declares in its own METADATA, which is
# a different path out of Cargo.toml from the one the binary took (maturin reads the manifest;
# rustc bakes `CARGO_PKG_VERSION` in at compile time). A wheel assembled around a binary from some
# other build disagrees here, and nothing else in this script would notice.
expected_version="$(uv run python -c 'import importlib.metadata as m; print(m.version("tooprolix"))')"
printf '$ tooprolix --version   (expecting version %s and date %s)\n' \
	"$expected_version" "${expected_date:-<any YYYY-MM-DD>}"
version_output="$(uv run tooprolix --version)"
printf '%s\n\n' "$version_output"

# Exactly one line, checked first: `grep -E "^…$"` matches per line, so a second line could satisfy it.
if [ "$(printf '%s\n' "$version_output" | wc -l | tr -d ' ')" != "1" ]; then
	echo "FAIL: --version printed more than one line:" >&2
	printf '%s\n' "$version_output" >&2
	exit 1
fi

# With an oracle, the whole line must match exactly — that is what makes a binary from another
# commit fail. Without one, the shape is all that can honestly be asserted, and `unknown` still
# fails because it is not a date.
if [ -n "$expected_date" ]; then
	if [ "$version_output" != "tooprolix ${expected_version} (${expected_date})" ]; then
		echo "FAIL: --version printed '$version_output'" >&2
		echo "      expected exactly 'tooprolix ${expected_version} (${expected_date})'." >&2
		echo "      The binary was built from a different commit than the one that was packaged." >&2
		exit 1
	fi
elif ! printf '%s' "$version_output" |
	grep -Eq "^tooprolix ${expected_version} \([0-9]{4}-[0-9]{2}-[0-9]{2}\)$"; then
	echo "FAIL: --version printed '$version_output'" >&2
	echo "      expected 'tooprolix ${expected_version} (YYYY-MM-DD)'." >&2
	echo "      A date of 'unknown' means the build did not export SOURCE_DATE_EPOCH: an sdist has" >&2
	echo "      no .git, and build.rs will not borrow a surrounding repository's commit date." >&2
	exit 1
fi

# A wheel that keeps the binary and also ships a `tooprolix/` package passed everything else. `find_spec`
# also sees a namespace package (a bare directory with no `__init__.py`).
echo '$ python -c "import tooprolix"   (must raise ModuleNotFoundError)'
import_probe="$(uv run python -c '
import importlib.util
spec = importlib.util.find_spec("tooprolix")
if spec is not None:
    print("IMPORTABLE:" + (spec.origin or "<namespace package>"))
else:
    try:
        import tooprolix  # noqa: F401
    except ModuleNotFoundError:
        print("absent")
    else:
        print("IMPORTABLE:<no spec but imported>")
')"
printf '%s\n\n' "$import_probe"
if [ "$import_probe" != "absent" ]; then
	echo "FAIL: the distribution installed an importable module: $import_probe" >&2
	echo '      The wheel ships a native executable and nothing else: `import tooprolix` must' >&2
	echo "      raise ModuleNotFoundError. A module here is an accidental public API." >&2
	exit 1
fi

run_check 1 'TPX002' uv run tooprolix check "$repo/tests/fixtures/broken/long_docstring.py"
run_check 0 '' uv run tooprolix check "$repo/tests/fixtures/clean"

echo "install-smoke: OK"
