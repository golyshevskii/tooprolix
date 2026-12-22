#!/usr/bin/env bash
#
# AC2: the tool is deterministic and never asks a model anything. Each claim can fail:
#   1. Byte-identical output: five runs (two would pass a per-run coin flip half the time) on a
#      busy repository, both formats; an empty run fails.
#   2. No network at run time: runs under `sandbox-exec (deny network*)`, after a `curl` control.
#   3. No network or ML crate in `Cargo.lock`: a deny-list grep, proved against a synthetic lock.
#
# Usage: CORPUS_ROOT=/somewhere/outside ./corpus/determinism_check.sh
# CORPUS_ROOT must be outside any `.gitignore` listing `lib/`; see corpus/run_all.sh.
#
set -euo pipefail

readonly REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BINARY="${TOOPROLIX_BIN:-$REPO_ROOT/target/release/tooprolix}"
# Absolute before the `-x` check: the guard runs in the caller's cwd, the runs in $CORPUS_ROOT.
if [[ "$BINARY" != /* ]]; then
	BINARY="$PWD/$BINARY"
fi
readonly BINARY
readonly LOCKFILE="$REPO_ROOT/Cargo.lock"

# The subject of the double run. `pydantic` is mature human-written OSS with 122 findings across
# all three rule codes, so the comparison is over a large, mixed, non-empty output.
readonly SUBJECT="${DETERMINISM_SUBJECT:-pydantic}"
readonly MIN_FINDINGS=10

# Network/ML crates, matched as a whole name or `<name>-<suffix>` family: as a substring, `ort` hit
# `portable-atomic`. `getrandom`/`rand` are randomness, not network; output determinism is claim 1.
readonly FORBIDDEN=(
	reqwest hyper ureq curl isahc surf attohttpc
	tokio async-std smol mio socket2 trust-dns hickory
	tonic grpc prost-build h2 quinn
	rustls native-tls openssl-sys
	onnx ort tract candle torch tch llama ggml llm-chain
	tiktoken tokenizers hf-hub openai anthropic
)

if [[ -z "${CORPUS_ROOT:-}" ]]; then
	echo "error: set CORPUS_ROOT to the directory holding the pinned checkouts (outside <parent>)." >&2
	exit 2
fi
if [[ ! -x "$BINARY" ]]; then
	echo "error: $BINARY is not executable; build it with" >&2
	echo "       cargo build --release --locked" >&2
	exit 2
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

failures=0
fail() {
	echo "FAIL $*" >&2
	failures=$((failures + 1))
}

# ---------------------------------------------------------------------------
# 1. Byte-identical output, on a non-empty finding set.
# ---------------------------------------------------------------------------
readonly PASSES=5
echo "== 1. $PASSES runs on $SUBJECT =="
for format in text json; do
	for ((pass = 1; pass <= PASSES; pass++)); do
		code=0
		(cd "$CORPUS_ROOT" && "$BINARY" check "$SUBJECT" --format "$format") \
			>"$work/$format.$pass" 2>"$work/$format.$pass.err" || code=$?
		# The subject has findings: any other code, or no output, is a failed run, not an equal one.
		if ((code != 1)) || [[ ! -s "$work/$format.$pass" ]]; then
			fail "$format run $pass exited $code with $(wc -c <"$work/$format.$pass" | tr -d ' ') bytes"
		fi
	done
done

# Empty `jq` output means the run failed, not that it found nothing; say so.
if ! findings="$(jq -e '.findings | length' "$work/json.1" 2>/dev/null)"; then
	findings="no document at all ($(head -c 200 "$work/text.1.err" | tr '\n' ' '))"
fi
if ! [[ "$findings" =~ ^[0-9]+$ ]] || ((findings < MIN_FINDINGS)); then
	fail "$SUBJECT produced $findings; determinism proved on fewer than $MIN_FINDINGS findings" \
		"is proved on nothing (epic verification policy)"
	# Fatal here rather than at the end: with no output the comparisons below would all report
	# "byte-identical (0 bytes)", which is precisely the green-on-an-empty-output this guard exists
	# to refuse, and a reader who skims the middle of the log would see three passes.
	exit 1
fi
echo "   $SUBJECT: $findings findings — a non-empty subject"

for format in text json; do
	identical=1
	for ((pass = 2; pass <= PASSES; pass++)); do
		if ! cmp -s "$work/$format.1" "$work/$format.$pass"; then
			fail "$format stdout differs between run 1 and run $pass"
			cmp "$work/$format.1" "$work/$format.$pass" >&2 || true
			identical=0
		fi
		if ! cmp -s "$work/$format.1.err" "$work/$format.$pass.err"; then
			fail "$format stderr differs between run 1 and run $pass"
			identical=0
		fi
	done
	if ((identical == 1)); then
		echo "   $format: $PASSES runs byte-identical ($(wc -c <"$work/$format.1" | tr -d ' ') bytes)"
	fi
done

# ---------------------------------------------------------------------------
# 2. The same run with the network denied.
# ---------------------------------------------------------------------------
echo "== 2. offline run =="
readonly SANDBOX='(version 1)(allow default)(deny network*)'
if ! command -v sandbox-exec >/dev/null; then
	fail "sandbox-exec is unavailable; the offline claim cannot be proved here (macOS only)"
elif sandbox-exec -p "$SANDBOX" /usr/bin/curl -s -m 10 -o /dev/null https://crates.io/ 2>/dev/null; then
	fail "the sandbox does not actually deny the network; every result under it would be vacuous"
elif ! /usr/bin/curl -s -m 10 -o /dev/null https://crates.io/; then
	echo "   SKIP: no network available outside the sandbox either, so the control cannot" >&2
	echo "         distinguish. Re-run with network up; not reported as a pass." >&2
	fail "the offline control could not be established"
else
	echo "   control: curl fails inside the sandbox and succeeds outside it"
	(cd "$CORPUS_ROOT" && sandbox-exec -p "$SANDBOX" "$BINARY" check "$SUBJECT" --format json) \
		>"$work/offline.json" 2>"$work/offline.err" || true
	if cmp -s "$work/json.1" "$work/offline.json"; then
		echo "   offline output is byte-identical to the networked run"
	else
		fail "the offline run differs from the networked run — something reached out"
	fi
fi

# ---------------------------------------------------------------------------
# 3. No network or ML crate in the committed dependency set.
# ---------------------------------------------------------------------------
echo "== 3. Cargo.lock =="
crate_names() { awk -F'"' '/^name = /{print $2}' "$1"; }

# Prove the matcher can fail before trusting it to pass.
printf 'name = "reqwest"\nname = "serde"\n' >"$work/poisoned.lock"
if ! crate_names "$work/poisoned.lock" | grep -qiE '^reqwest(-.*)?$'; then
	fail "the crate-name matcher cannot even see a planted 'reqwest'; its verdict means nothing"
else
	echo "   control: a planted 'reqwest' is detected"
fi

hits=0
for pattern in "${FORBIDDEN[@]}"; do
	if crate_names "$LOCKFILE" | grep -qiE "^${pattern}(-.*)?$"; then
		fail "Cargo.lock contains a crate matching '$pattern':" \
			"$(crate_names "$LOCKFILE" | grep -iE "^${pattern}(-.*)?$" | tr '\n' ' ')"
		hits=$((hits + 1))
	fi
done
if ((hits == 0)); then
	echo "   none of the ${#FORBIDDEN[@]} forbidden patterns matches any of" \
		"$(crate_names "$LOCKFILE" | wc -l | tr -d ' ') locked crates"
fi

echo
if ((failures > 0)); then
	echo "$failures determinism/offline check(s) failed." >&2
	exit 1
fi
echo "determinism, offline behaviour and the dependency set all hold."
