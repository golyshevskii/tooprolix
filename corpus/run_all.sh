#!/usr/bin/env bash
#
# Run the shipped CLI over every checkout `corpus/corpus.lock` pins and assert what it found.
# Raw JSON and stderr land in the gitignored `corpus/runs/<name>.{json,err}`; `corpus/runs.sha256`
# pins the JSON bytes.
#
# It asserts instead of recording because a silently lost repository looks like a clean run. Each
# row pins the exit code, skipped files (an unreadable file no longer moves the exit code; the JSON's
# `complete` flag is cross-checked against it) and counts per rule. `tests/volume_corpus.rs`
# reproduces the `TPX001`/`TPX002` columns through `std::fs` (REPORT.md §7.4).
#
# CORPUS_ROOT must have no ancestor `.gitignore`: the walk reads ancestors' ignore files even
# outside git (`require_git(false)`), and a stock Python template's `lib/` line hid 1264 of crewAI's
# 1269 files. Copy the checkouts out.
#
# Usage:
#   CORPUS_ROOT=/somewhere/outside ./corpus/run_all.sh
#
set -euo pipefail

readonly REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BINARY="${TOOPROLIX_BIN:-$REPO_ROOT/target/release/tooprolix}"
# Absolute before the `-x` check: the guard runs in the caller's cwd, the runs inside $CORPUS_ROOT,
# so a relative path would bless one binary and time another. `$PWD/`, since macOS lacks `realpath`.
if [[ "$BINARY" != /* ]]; then
	BINARY="$PWD/$BINARY"
fi
readonly BINARY
readonly RUNS_DIR="$REPO_ROOT/corpus/runs"

if [[ -z "${CORPUS_ROOT:-}" ]]; then
	echo "error: set CORPUS_ROOT to the directory holding the pinned checkouts." >&2
	echo "       No ancestor directory may carry a .gitignore — see the trap in this file's header." >&2
	exit 2
fi
if [[ ! -d "$CORPUS_ROOT" ]]; then
	echo "error: CORPUS_ROOT=$CORPUS_ROOT is not a directory." >&2
	exit 2
fi
if [[ ! -x "$BINARY" ]]; then
	echo "error: $BINARY is not executable; build it with" >&2
	echo "       PYO3_PYTHON=\"\$(uv python find)\" cargo build --release --locked" >&2
	exit 2
fi
for tool in jq git rg shasum; do
	if ! command -v "$tool" >/dev/null; then
		echo "error: $tool is required (jq counts findings, git checks the pins, rg counts the walk," \
			"shasum checks the bytes)." >&2
		exit 2
	fi
done

# One row per walk root over the ten checkouts `corpus/corpus.lock` pins. `crewAI-full` and `crewAI`
# are one checkout at two roots: the full row pins that its five unparsable Jinja `.py` templates are
# the only files lost; `crewAI/lib/crewai` is the owner's narrowed root (REPORT.md §7.2). They do not
# add up because `TPX003` is cross-file.
#
# Near and exact are pinned separately: a cluster moving between them leaves the total unchanged.
# `TPX001`/`TPX002` must not move when only `TPX003` changes; they once did when an operator rule
# leaked into the counting form. History of each row change is in git log.
# name | walk root | checkout | exit | .py walked | skipped | TPX001 | TPX002 | TPX003 | near | exact
readonly EXPECTED=(
	"OpenHands|OpenHands|OpenHands|1|914|0|3|12|54|19|35"
	"crewAI-full|crewAI|crewAI|1|1269|5|0|21|128|74|54"
	"crewAI|crewAI/lib/crewai|crewAI|1|754|0|0|16|94|51|43"
	"langgraph|langgraph|langgraph|1|445|0|2|74|261|47|214"
	"openai-agents-python|openai-agents-python|openai-agents-python|1|834|0|2|14|54|12|42"
	"AutoGPT|AutoGPT|AutoGPT|1|4509|0|59|284|205|52|153"
	"llama_index|llama_index|llama_index|1|3758|0|10|88|502|156|346"
	"pydantic|pydantic|pydantic|1|404|0|1|46|124|29|95"
	"requests|requests|requests|1|37|0|2|3|6|3|3"
	"django|django|django|1|2941|1|7|16|431|126|305"
	"scikit-learn|scikit-learn|scikit-learn|1|1038|0|146|678|439|105|334"
)

# `run|path` of every file a run must skip as unparseable: `crewAI`'s five Jinja templates named
# `.py` and `django`'s deliberate syntax-error test fixture. Asserted by name rather than by count,
# against the JSON `skipped[]` rather than stderr: a count alone is also what *different* unreadable
# files would produce, and the owner approved **these**. They are why `crewAI-full` and `django`
# are the rows with `complete: false`.
readonly UNPARSEABLE=(
	"crewAI-full|crewAI/lib/cli/src/crewai_cli/templates/crew/crew.py"
	"crewAI-full|crewAI/lib/cli/src/crewai_cli/templates/crew/main.py"
	"crewAI-full|crewAI/lib/cli/src/crewai_cli/templates/flow/main.py"
	"crewAI-full|crewAI/lib/cli/src/crewai_cli/templates/tool/src/{{folder_name}}/__init__.py"
	"crewAI-full|crewAI/lib/cli/src/crewai_cli/templates/tool/src/{{folder_name}}/tool.py"
	"django|django/tests/test_runner_apps/tagged/tests_syntax_error.py"
)

mkdir -p "$RUNS_DIR"

# ---------------------------------------------------------------------------
# The bytes being measured are the bytes `corpus/corpus.lock` pins.
#
# Without this the guard grades finding counts over an unknown input: a substituted or locally
# edited checkout that happens to produce the same counts stays green. `HEAD == sha` alone is NOT
# enough and this epic already measured that — a checkout with dirty or untracked `.py` files was
# accepted as pinned — so the worktree has to be clean too.
# ---------------------------------------------------------------------------
integrity_failures=0
while read -r repo want_sha; do
	[[ -z "$repo" ]] && continue
	checkout="$CORPUS_ROOT/$repo"
	if [[ ! -d "$checkout/.git" ]]; then
		echo "FAIL $repo: $checkout is not a git checkout, so its pin cannot be verified" >&2
		integrity_failures=$((integrity_failures + 1))
		continue
	fi
	got_sha="$(git -C "$checkout" rev-parse HEAD)"
	if [[ "$got_sha" != "$want_sha" ]]; then
		echo "FAIL $repo: HEAD is $got_sha, corpus.lock pins $want_sha" >&2
		integrity_failures=$((integrity_failures + 1))
	fi
	dirt="$(git -C "$checkout" status --porcelain)"
	if [[ -n "$dirt" ]]; then
		echo "FAIL $repo: worktree is not clean, so the pin does not describe the bytes:" >&2
		echo "$dirt" | head -5 >&2
		integrity_failures=$((integrity_failures + 1))
	fi
done < <(awk '!/^#/ && NF {n = split($1, parts, "/"); repo = parts[n]; sub(/\.git$/, "", repo); print repo, $2}' "$REPO_ROOT/corpus/corpus.lock")

if ((integrity_failures > 0)); then
	echo >&2
	echo "$integrity_failures checkout(s) are not the corpus corpus.lock pins; nothing was measured." >&2
	exit 1
fi
echo "corpus.lock: $(awk '!/^#/ && NF' "$REPO_ROOT/corpus/corpus.lock" | wc -l | tr -d ' ')" \
	"checkouts at their pinned SHAs, all worktrees clean"
echo

failures=0
printf '%-28s %6s %8s %8s %8s %8s %8s %6s %6s\n' repo exit files skipped TPX001 TPX002 TPX003 near exact

for row in "${EXPECTED[@]}"; do
	IFS='|' read -r name subpath checkout want_exit want_files want_skipped want1 want2 want3 want_near want_exact <<<"$row"

	if [[ ! -d "$CORPUS_ROOT/$subpath" ]]; then
		echo "FAIL $name: $CORPUS_ROOT/$subpath does not exist — the checkout did not materialise" >&2
		failures=$((failures + 1))
		continue
	fi

	# Relative path from CORPUS_ROOT keeps the JSON's paths repo-relative. `rg --no-require-git` walks
	# with the same `ignore` settings as the CLI, so a truncated walk becomes visible. The extension is
	# matched afterwards, case-folded like the CLI: `--glob '*.py'` would whitelist a hidden `.util.py`
	# the CLI skips (`django`). `|| true` because rg and `grep -c` exit 1 on a root with no Python.
	got_files="$(cd "$CORPUS_ROOT" && { rg --no-require-git --files "$subpath" 2>/dev/null || true; } | { grep -ci '\.py$' || true; })"

	got_exit=0
	(cd "$CORPUS_ROOT" && "$BINARY" check "$subpath" --format json) \
		>"$RUNS_DIR/$name.json" 2>"$RUNS_DIR/$name.err" || got_exit=$?

	# Recorded next to the JSON, because the JSON itself cannot carry it and it is the ONLY signal
	# the parent-`.gitignore` trap produces: a truncated walk still reports `complete: true` with an
	# empty `skipped[]`. `corpus/classification.py` verifies this sidecar against the count pinned in
	# `corpus/preregistration.json`, so a run that measured a fraction of the tree cannot be
	# classified as if it had measured all of it.
	printf '%s\n' "$got_files" >"$RUNS_DIR/$name.files"

	if [[ "$got_files" != "$want_files" ]]; then
		echo "FAIL $name: the walk saw $got_files .py files, expected $want_files" >&2
		failures=$((failures + 1))
	fi

	# Exit 2 means the run could not start and wrote no stdout; no row expects it, so fail here with
	# the reason rather than let `jq` print question marks.
	if [[ "$got_exit" == 2 ]]; then
		echo "FAIL $name: exit 2 — the run could not start at all. stderr:" >&2
		head -3 "$RUNS_DIR/$name.err" >&2
		failures=$((failures + 1))
		continue
	fi

	# Graded from the JSON artifact the next task reads; `complete` is read separately so it can be
	# checked against `skipped` below.
	read -r got1 got2 got3 got_skipped got_complete got_near got_exact <<<"$(jq -r '
		[.findings[].code] as $codes |
		[.findings[] | select(.code == "TPX003") | .weakest.similarity] as $sims |
		[ ($codes | map(select(. == "TPX001")) | length),
		  ($codes | map(select(. == "TPX002")) | length),
		  ($codes | map(select(. == "TPX003")) | length),
		  (.skipped | length),
		  (.complete | tostring),
		  ($sims | map(select(. < 1.0)) | length),
		  ($sims | map(select(. >= 1.0)) | length) ] | @tsv
	' "$RUNS_DIR/$name.json" 2>/dev/null || echo "?	?	?	?	?	?	?")"

	printf '%-28s %6s %8s %8s %8s %8s %8s %6s %6s\n' \
		"$name" "$got_exit" "$got_files" "$got_skipped" "$got1" "$got2" "$got3" "$got_near" "$got_exact"

	if [[ "$got_exit" != "$want_exit" || "$got_skipped" != "$want_skipped" \
		|| "$got1" != "$want1" || "$got2" != "$want2" || "$got3" != "$want3" ]]; then
		echo "FAIL $name: expected exit=$want_exit skipped=$want_skipped TPX001=$want1" \
			"TPX002=$want2 TPX003=$want3, got exit=$got_exit skipped=$got_skipped" \
			"TPX001=$got1 TPX002=$got2 TPX003=$got3" >&2
		failures=$((failures + 1))
	fi

	if [[ "$got_near" != "$want_near" || "$got_exact" != "$want_exact" ]]; then
		echo "FAIL $name: expected near=$want_near exact=$want_exact," \
			"got near=$got_near exact=$got_exact (TPX003 total matched at $got3)" >&2
		failures=$((failures + 1))
	fi

	# The flag against the list it is supposed to summarise. Graded here rather than trusted because
	# a document that says it is whole while carrying skipped files is the one failure that would
	# otherwise be invisible: the counts above still match, and the exit code does not move.
	want_complete=true
	[[ "$got_skipped" != 0 ]] && want_complete=false
	if [[ "$got_complete" != "$want_complete" ]]; then
		echo "FAIL $name: the document reports complete=$got_complete beside $got_skipped" \
			"skipped file(s)" >&2
		failures=$((failures + 1))
	fi

	# The approved files, by name: with the `skipped` count above this pins them to being the SAME
	# files rather than merely as many of something.
	for entry in "${UNPARSEABLE[@]}"; do
		[[ "${entry%%|*}" == "$name" ]] || continue
		unparseable="${entry#*|}"
		if ! jq -e --arg p "$unparseable" 'any(.skipped[]; .path == $p)' \
			"$RUNS_DIR/$name.json" >/dev/null; then
			echo "FAIL $name: $unparseable is not in the document's skipped list, so the" \
				"unreadable files are not the approved ones" >&2
			failures=$((failures + 1))
		fi
	done
done

# Equal counts can hide a moved location or similarity (crewAI 0.806 -> 0.833). Before re-pinning,
# re-draw the dry-run sample: a moved record needs a fresh verdict (annotations.md §9).
if ! (cd "$RUNS_DIR" && shasum -a 256 -c --quiet "$REPO_ROOT/corpus/runs.sha256"); then
	echo "FAIL the bytes above differ from corpus/runs.sha256; diff them against the previous binary's" \
		"runs, then re-pin with: (cd corpus/runs && shasum -a 256 *.json > ../runs.sha256)" >&2
	failures=$((failures + 1))
fi

if ((failures > 0)); then
	echo >&2
	echo "$failures repository/repositories deviated from the recorded measurement." >&2
	echo "A run that lost a repository is red, not quiet. Check CORPUS_ROOT for the .gitignore" >&2
	echo "trap in this file's header before assuming the detector changed." >&2
	exit 1
fi

echo
echo "all $(( ${#EXPECTED[@]} )) runs matched the recorded measurement; raw JSON in corpus/runs/"
