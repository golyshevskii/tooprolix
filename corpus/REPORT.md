# Corpus measurement and detector thresholds

> **Status: historical record of the `v0.1.0` calibration**, kept so each decision traces to its
> numbers; not re-measured on release. Current state:
>
> * expected per-repository findings of the shipped CLI — `EXPECTED` in `corpus/run_all.sh`, asserted
>   against regenerated runs whose bytes `corpus/runs.sha256` pins;
> * labelled precision and the held-out false-positive gate (RED in round 4: 52/120, upper bound
>   0.523 against 0.40) — `corpus/annotations.md` §12, pre-registered in `corpus/PREREGISTRATION.md`;
> * the current extraction and rule semantics — `docs/rules-and-configuration.md`.
>
> "Task N" and "EPIC.md Decisions" refer to the first-release epic, tracked outside this repository.

Measured **2026-07-25**, before any detector existed, so the corpus could not be chosen to flatter
the implementation. Every number comes from `corpus/measure.py`.

> **Revision 2**, after an external review: seven number-corrupting defects fixed under TDD and the
> tables re-measured. See "Corrections in revision 2" before reusing any revision-1 figure.

## Reproduce

```bash
uv run python3 corpus/measure.py --lock corpus/corpus.lock                   # the distributions
uv run python3 corpus/measure.py --lock corpus/corpus.lock --inspect <repo>  # one repo in detail
make test                                                                    # the guards
```

**Interpreter: CPython 3.14.6, Darwin 25.5.0, arm64.** Determinism holds on a fixed interpreter, not
across versions: since PEP 701 (3.12) f-string interpolations emit `NAME` tokens, so older
`tokenize` undercounts the restatement probe:

```bash
uv run --python 3.11 --no-project python3 -c "import tokenize,io; print([t.string for t in tokenize.generate_tokens(io.StringIO('x = f\"count {counter} done\"\n').readline) if t.type==tokenize.NAME])"
# 3.11 -> ['x']          3.12 and 3.14 -> ['x', 'counter']
```

The effect was ~3% (133 vs 137 candidates on the audited repository, measured before the guard
existed, not reproducible now). `measure.py` exits 2 below 3.12 (`MIN_INTERPRETER`); that is the
script's floor, separate from the distribution's `requires-python >=3.11`. All other figures are
identical across 3.11 and 3.14.

The first run clones the pinned corpus into `corpus/checkouts/` (git-ignored). A checkout is accepted
only if HEAD equals the pin **and** the worktree is clean with no untracked `.py`.

### What is counted

| Term | Definition |
|---|---|
| prose block | a docstring (module, class, function, async function), or a maximal run of adjacent **own-line** `#` comments glued into one block |
| trailing comment | a `#` comment sharing a line with code — counted separately, **never** a block |
| block size | physical lines (`end_lineno - lineno + 1`), the unit the issue measured 7/55 in; also normalised **words** |
| prose share | `prose_lines / total_lines` — see the cross-check below |
| normalisation | lowercase, every non-alphanumeric character to a space, whitespace collapsed |
| line buckets | every physical line is prose **or** blank **or** code, exactly once; prose wins (a blank line inside a docstring is docstring) |

Not counted: bare string expressions used as pseudo-docstrings, README/docs prose, non-`.py` files.

The shipped extractor (`src/extract.rs`) has since glued own-line comments across content-free gaps
(blank lines, `\` joins), so its blocks can span what this calibration counted as two. Nothing here
was re-measured under that rule.

### Exclusions (denominator hygiene)

The script prints its own exclusion list (`excluded ...` and `generated-header markers` lines of
`make corpus.measure`) from the constants the walk uses: virtualenvs, caches, build/dist trees,
`node_modules`, `site-packages`, vendored and third-party trees, migrations, protobuf stubs, `.pyi`
stubs, `*.egg-info`, and files with a machine-generated header in their first 6 lines. Paths are
compared case-folded after resolving symlinks, each real file counts once, and header markers are
anchored rather than bare substrings. Unparseable files (`skip_bad`, crewAI's 5 Jinja templates) and
generated ones (`skip_gen`, pydantic 1) are reported in the main table, never dropped silently.

## Corpus — 10 pins

`corpus/corpus.lock`, format `<url> <sha>`; every SHA resolved with `git ls-remote`.

| Repo | Role |
|---|---|
| `openai-agents-python`, `crewAI`, `langgraph`, `OpenHands`, `AutoGPT`, `llama_index` | OSS agent frameworks — the target population, prose largely written by agents |
| `pydantic`, `requests`, `django`, `scikit-learn` | mature human-written OSS — control group |

**The figures below and in "The four decisions" predate the current pin** and are not recomputed:
no constant is re-derived from them, and section 7 measures the shipped tool on the current pin. The
earlier pin had a seventh repository whose prose had been audited by hand — "the audited
repository" and the seventh of "seven repos" below.

## Cross-check: does this counter agree with the issue?

| File | issue | measured (`prose_lines / total_lines`) |
|---|---|---|
| first file | 48% | **47.4%** (139 prose / 293 lines) |
| second file | 53% | **53.0%** (53 / 100) |
| third file | 42% | **41.7%** (96 / 230) |

Prose over **all** physical lines reproduces the issue; over non-blank lines it gives 53.9 / 60.2 /
45.1% and would inflate every figure. `share` is canonical, pinned by
`test_prose_share_uses_all_physical_lines_as_denominator`. The issue's two largest docstrings,
**55 lines** and **24 lines**, are found where it says, so this counter avoids the `radon multi`
undercount (79 against 94).

Unresolved: the issue cites *39 docstrings, median 7* for that repo; at this pin `scripts/*.py` has
17 (median 11) and the whole repo 998 (median 1). Its 39 came from an unstated subset and commit.

---

# The four decisions

## 1. Detector priority — **duplicates (detector 1) first**

Not based on precision: the audited repository yields only 8 candidates, and my unblinded reading
gives **0.63 to 1.00 at n=8**. Task 7 owns precision (>= 20 labelled findings at >= 0.8).

| | detector 1 (duplicates) | detector 2 (restatement) |
|---|---|---|
| candidates on the audited repository | **8** | **137** (132.4 per 1000 comment blocks) |
| corpus-wide candidates | 1470 | 3158 |

1. **The issue's mandate:** its manual pass found the win in deleting copies, not compressing prose.
2. **Volume on an audited repo:** a human already reviewed and kept the 137 comments detector 2
   flags there, against detector 1's 8.
3. **Detector 2 owns a false-positive class:** commented-out code (`ruff ERA001`, out of scope).
   **420 of pydantic's 514** candidates (81.7%) parse as Python, **20 of the audited repository's
   137** (14.6%), corpus-wide **453 of 3158** (14.3%). Outside pydantic and that repository it is
   **0.0% to 1.3%** (requests 0/21, OpenHands 2/1255, agents 4/597, langgraph 5/485, crewAI 2/149).

Observed, not measured: detector 2 also flags comments that carry a fact the code lacks (the numeric
id behind a symbolic constant). Counter-evidence: on raw frequency detector 2 leads (3158 against
1470), but the issue's AC1 is a precision criterion.

## 2. Similarity threshold — **Jaccard over 3-word shingles >= 0.75. Issue hypothesis CONFIRMED, not moved.**

**Metric:** on the same pairs at 0.75 ("Metric agreement" table), `jaccard_only` is **0 to 2** and
`difflib_only` **73 to 150**, so Jaccard is nearly a subset of difflib; precision-bound, take the
conservative metric. The sample is 2000 pairs at evenly spaced indices over the whole sorted list,
exact duplicates excluded.

**Value** — the audited repository at the chosen `2ln/8w` cutoff:

| >=0.5 | >=0.6 | **>=0.75** | >=0.9 | >=1.0 |
|---|---|---|---|---|
| 28 | 22 | **8** | 8 | 4 |

The knee is 0.6 -> 0.75 (22 -> 8): 0.6 adds 14 unlabelled candidates on the cleanest repo. 0.9 changes
nothing there but cuts the corpus pool from **1470 to 1167 (-20.6%)**: OpenHands 90 -> 49 (-46%),
crewAI 196 -> 110 (-44%), the audited repository 8 -> 8 (0%), langgraph 682 -> 582 (-15%),
openai-agents-python 134 -> 118 (-12%), pydantic 343 -> 296 (-14%), requests 17 -> 4 (-76%). The
threshold must also be <= 0.932 to reach the audited repository's three-member cluster.

The knee is the audited repository's alone; the six only priced 0.9, and 1470 / 1167 include its 8
pairs (the six alone: 1462 / 1159).

**Re-measured on the ten** with the shipped detector: release builds that differ only in
`SIMILARITY_THRESHOLD`, run as `run_all.sh` runs them; the 0.75 build reproduces its `TPX003` counts.

| | 0.5 | 0.6 | 0.65 | 0.7 | **0.75** | 0.8 | 0.85 | 0.9 | 1.0 |
|---|---|---|---|---|---|---|---|---|---|
| clusters | 3132 | 2717 | 2499 | 2319 | **2170** | 2009 | 1838 | 1753 | 1687 |
| near clusters | 1752 | 1250 | 983 | 774 | **600** | 402 | 205 | 93 | 0 |

There is no knee: over 0.6-0.9 each 0.05 step removes 112 to 267 near clusters, and a knee finder's
answer moves with the grid (0.75 on this table's five original columns, 0.85 on all nine). Volume cannot pick the value; labelled precision by score band could, and a change
goes through `corpus/PREREGISTRATION.md` §5.4. 85 of the 600 near clusters score exactly 0.75.
`measure.py` pairs no longer track the detector: 190523 of the ten's 200182 at 0.75 are
scikit-learn's, mostly one licence header in 615 files, 612 of them module headers the detector
does not compare.

## 3. Minimum prose-block size — **>= 2 physical lines AND >= 8 normalised words**

Each half alone fails. **Lines alone:** `Init API instance.` across three lines is 3 words and made a
J=1.000 false pair through any line cutoff <= 3. **Words alone:** 8 words with no line floor leaves
**360** pairs on the audited repository, from one-line comments with long pasted strings (the
`# MySQL palette: https://coolors.co/...` comment appears 17 times).

**One-line blocks are where the noise lives** (`make corpus.measure`, exact pairs by size):

| repo | 1-line exact pairs | all exact pairs | share |
|---|---|---|---|
| OpenHands | 741861 | 741970 | **99.99%** |
| pydantic | 32795 | 33090 | 99.11% |
| the audited repository | 422 | 427 | 98.83% |

Pytest scaffolding (`# Arrange` x801, `# Act` x630, `# Assert` x622) and codegen markers (`# insert assert exc_info.value.errors(include_url=False)` x239 in pydantic). With no
cutoff the audited repository yields **451** candidates at 0.75 and OpenHands **742095**.

**Where 8 words comes from** — the audited repository at 0.75:

| cutoff | 2ln/6w | **2ln/8w** | 2ln/10w | 2ln/12w | 2ln/16w |
|---|---|---|---|---|---|
| candidates | 8 | **8** | 8 | 7 | 6 |

Any cutoff from 6 to 10 words yields the same 8 findings; 8 is the conservative end of that measured
6–10 plateau. Corpus-wide 8 against 10 differs by rounding (OpenHands 90 vs 88, crewAI 196 vs 195,
langgraph 682 vs 678, pydantic 343 vs 342, requests 17 vs 17). The line half: `3ln/12w` gives 6,
losing a 2-line/20-word cross-file copy (J=1.000). Cost of the word half: 841 of 2033 blocks (<8w)
on the audited repository are silenced, which is the boilerplate mass.

## 4. Detector 3 (volume budget) — **stays OFF. No enabling task.**

> **REVERSED 2026-07-26 by the owner (EPIC.md Decisions #1).** Volume ships as `TPX001`/`TPX002`
> with an opt-out marker, so the question became how many markers it costs: **10** on the audited
> repository at the shipped 200/150 (§7, `corpus/annotations.md` §3). The record below is unedited
> in substance.

On the audited repository the largest block is **55 lines** (the gate truth table, which must never
flag) and **0** are longer, so any global line threshold either flags it or never fires.
Above 55, **langgraph 45** and **pydantic 18** blocks would fire, the largest being the best API
docs (`langgraph/pregel/main.py:454`, 250 lines; `pydantic/fields.py:1729`, 145). p99 ranges **13 to
37 lines** across the seven repos (2.8x). Verdict for 0.1.0: off. Prerequisites if revisited: (a) the
opt-out marker; (b) words, not lines — w_p90 spans 25-49 against line p90 6-19.

---

# Corrections in revision 2

Seven defects from external review plus one test-suite hole from a third review (item 8), each with a
mutation proof. **Which reported numbers moved:**

| Figure | rev 1 | rev 2 | Why |
|---|---|---|---|
| prose share, file counts, block size distributions, tails, p99, word distributions | — | **unchanged** | the exclusion and generated-header bypasses were real but no file in this corpus hit them |
| cross-check 47.4 / 53.0 / 41.7% | — | **unchanged** | same files, same counter |
| reference-repo candidates at `2ln/8w` (all thresholds) | 28/22/8/8/4 | **unchanged** | the decided constants are unaffected |
| the 8 reference findings | 8 items | **same 8 items** | verified by re-running `--inspect` |
| `commented` (pydantic) | 421 of 514 | **420 of 514** (81.9% -> 81.7%) | classifier fixed in both directions; the two corrections nearly cancelled here |
| `commented` (elsewhere) | 14 / 4 / 21 / 10 / 4 / 1 | **2 / 2 / 20 / 5 / 4 / 0** | operator-joined phrases (`# source / destination`) are prose, not code — this was inflating detector 2's false-positive class |
| `commented` corpus-wide | 475 (15.0%) | **453 (14.3%)** | as above |
| `cand_pr` (OpenHands) | 112893 | **850574** | exact duplicates hidden by the cap now reach the tables |
| `cand_pr` (pydantic) | 48011 | **76467** | as above |
| `1ln/1w` at >=1.0 (OpenHands) | 4289 | **741970** | **737681 exact duplicate pairs were invisible** — the cap silently deleted 99.4% of them |
| `1ln/1w` at >=1.0 (pydantic) | 4634 | **33090** | as above |
| detector-1 corpus total at `2ln/8w` | 1464 | **1470** | crewAI +5, agents +1: pairs the cap had dropped |
| metric agreement `difflib_only` | 24-199 | **73-150** | exact pairs excluded from the sample; sample now uniform, not a prefix |
| metric agreement `jaccard_only` | 0-2 | **0-2** | conclusion unchanged: Jaccard stays the conservative metric |
| `restate` counts | 1255/149/137/485/597/514/21 | **unchanged** | A4 changed only the code/prose split, not the candidate set |

**No decision changed.** The audited repository's numbers are identical. The DF-cap fix strengthens
decision 3 (170x more one-line noise visible); the classifier fix weakens one ground of decision 1,
which is why it leads with the issue's mandate.

What was fixed (details in git history):

1. The duplicate machinery had no test — now `tests/unit/test_duplicates.py`.
2. The DF cap deleted exact duplicates — exact groups now bypass it; residual cost printed as
   `capped_sh` / `capped_bl`.
3. Exclusion compared paths before normalising them — now resolved, case-folded, deduplicated.
4. The commented-out-code classifier was wrong both ways (`# source / destination` as code,
   `# config.retry_limit` as prose).
5. Generated-file detection was a bare substring match — markers are now anchored.
6. Checkout integrity relied on `HEAD == sha` alone — a clean worktree is now required.
7. `requires-python` disagreed with the script's floor — split into two floors (risk 3).
8. The near-duplicate conjunction loop was unguarded (`and` -> `or` stayed green although 4 of the 8
   findings go through it) — now tested on near-identical non-exact blocks asserting
   `exact_groups == 0`; mutation-proved.

---

# Conflicts and risks the next tasks inherit

Status as of `v0.5.8`: 1 and 2 are closed by the held-out gate and the labelled samples
(`corpus/annotations.md` §1 and §7); 4 does not apply to the Rust detector (exact index, no
document-frequency cap, `src/detect/duplicate.rs`). 3 and 5 stand.

1. **Issue AC5 fails as written:** it demands zero findings on the audited repository, which has
   **8**. Resolve by cleaning or opting out those sites, not loosening (`3ln/12w` at >=1.0 still
   leaves 2).
2. **Precision is unmeasured here:** task 7 labels >= 20 findings across the corpus (1470 pairs at the
   decided cutoff); 0.63-1.00 at n=8 is an unblinded reading.
3. **Interpreter-sensitive** (restatement probe, ~3%): guarded by `MIN_INTERPRETER = (3, 12)`;
   `tests/unit/test_measure.py` keeps it apart from `requires-python >=3.11`.
4. **Near-duplicate candidates are still capped** in `measure.py`: a shingle in more than 40 blocks is
   skipped (`capped_sh` 0-92, `capped_bl` 0-4937 per repo), so near counts are lower bounds.
5. **`measure.py` is 1200+ lines** for a one-off script: accepted, since five tasks depend on its
   verified numbers; do not port it to Rust.

---

# 7. Validation on the shipped CLI — `validate-detectors-on-reference-corpus`, 2026-07-26

> **`v0.1.0` snapshot.** An unparseable file is now skipped (exit 1, `complete: false`) and `exclude`
> exists, so `corpus/runs/` no longer holds these numbers. Current counts: `EXPECTED` in
> `corpus/run_all.sh`, pinned bytes `corpus/runs.sha256`. The pyo3 export below no longer
> exists.

Produced by `./target/release/tooprolix` built from `2fbf384`, or its then pyo3 export
`tooprolix.prose_blocks`. Where a number disagrees with sections 1–6, the disagreement is named.

## 7.1 The `.gitignore` trap

The cause is **a `.gitignore` in an ancestor directory**, even one that is not a git repository (a
stock Python template listing `lib/` and `lib64/`). The walk uses `require_git(false)`
(`src/cli.rs:496`), so the `ignore` crate reads ancestor `.gitignore` files regardless of repository
boundaries and `crewAI/lib/**` disappears. The earlier recorded cause, `tooprolix/.gitignore:33`, was
wrong.

One file, `<dir>/lib/big.py` with a 326-word docstring:

| `<dir>` | result |
|---|---|
| a directory with no ancestor `.gitignore` | `lib/big.py:2: TPX002 docstring is 326 words long…`, **exit 1** |
| a directory under one listing `lib/` | `warning: no Python files under …`, **exit 0** |

So checkouts must live where no ancestor carries a `.gitignore`; `corpus/run_all.sh` and
`corpus/determinism_check.sh` take `CORPUS_ROOT`.

## 7.2 The file set the CLI actually walked

Enumerated with `rg --no-require-git --files --glob '*.py'` (same `ignore` crate and settings). Under
an offending ancestor it reports **5** files for crewAI, matching the CLI's truncation, and
`corpus/units.py --verify` reproduces **all 183** `TPX001`/`TPX002` findings from these files.

| repo | walk root | `find -name '*.py'` | CLI walk | physical lines (CLI walk) |
|---|---|---|---|---|
| OpenHands | `OpenHands` | 915 | **914** | 240 504 |
| crewAI | `crewAI/lib/crewai` | 1269 (whole repo) | **754** | 211 664 |
| langgraph | `langgraph` | 447 | **445** | 185 740 |
| openai-agents-python | `openai-agents-python` | 840 | **834** | 303 693 |
| pydantic | `pydantic` | 405 | **404** | 170 389 |
| requests | `requests` | 37 | **37** | 12 032 |

The gaps are hidden directories (`.github/…`), skipped by design (`src/cli.rs`).

### crewAI is measured at a narrowed root

`check crewAI` gave **exit 2 and zero findings**: five Jinja templates named `.py` do not parse and
0.1.0's exit contract was all-or-nothing. Per EPIC.md Decisions #7.2 the root is
**`crewAI/lib/crewai`**; **515 of 1269** `.py` files fall outside it. A union of subdirectory runs was
rejected because `TPX003` is cross-file.

## 7.3 pydantic 120 vs 121 — the discrepancy, closed

Task 4a recorded **121** `TPX003` clusters; the CLI reports **120**. Cause: the hidden-entry skip.
`pydantic/.github/actions/people/people.py` is not git-ignored but sits under a `.`-directory and
holds one cluster (`people.py:452 ~ people.py:498`, 0.871). With `.github` renamed to `zgithub`:
`TPX003` **121**, `TPX002` 46, `TPX001` 1.

## 7.4 The runs

`CORPUS_ROOT=<outside> ./corpus/run_all.sh` → `corpus/runs/<name>.json`. At `v0.1.0` it asserted
every cell below and failed naming the repository on any deviation.

| run | root | exit | `TPX001` | `TPX002` | `TPX003` | of them near |
|---|---|---|---|---|---|---|
| OpenHands | `OpenHands` | 1 | 3 | 12 | 65 | 28 |
| crewAI-full | `crewAI` | **2** | 0 | 0 | 0 | — |
| crewAI | `crewAI/lib/crewai` | 1 | 0 | 16 | 90 | 58 |
| langgraph | `langgraph` | 1 | 2 | 74 | 264 | 88 |
| openai-agents-python | `openai-agents-python` | 1 | 2 | 14 | 70 | 13 |
| pydantic | `pydantic` | 1 | 1 | 46 | 120 | 31 |
| requests | `requests` | 1 | 0 | 3 | 8 | 6 |

`tests/volume_corpus.rs` (`cargo test --locked --release --test volume_corpus -- --ignored
--nocapture`) walks with `std::fs` (no `ignore` crate, no hidden skip) and gets the same
`TPX001`/`TPX002` counts despite a different file set (915/447/840/405 against 914/445/834/404).
`TPX003` matches task 4a for langgraph (264), openai-agents (70), OpenHands (65) and requests (8);
crewAI reads 90 against 118 because of the narrowed root. Limit: for crewAI only, the figures describe
a subset (`volume_corpus.rs` on the whole checkout reports `TPX002` **21** against the CLI's **16**).

## 7.5 Determinism and offline behaviour (issue AC2)

`CORPUS_ROOT=<outside> ./corpus/determinism_check.sh`:

* **five** runs on pydantic (167 findings) are byte-identical in both formats (`text` 41 480 bytes,
  `json` 179 146 bytes), stdout and stderr; five because a coin-flip sort passed a two-run check half
  the time;
* the run under `sandbox-exec -p '(version 1)(allow default)(deny network*)'` equals the networked
  one, and `curl` must fail inside the sandbox and succeed outside it first;
* none of 36 network/ML crate patterns matches the **113** crates in `Cargo.lock`, and the matcher is
  proved to fire on a synthetic lock carrying `reqwest`.

Limit: deleting the sort in `cli::findings` does not redden this script (same-machine walk order is
deterministic); it reddens
`cli::tests::the_findings_are_ordered_whatever_order_the_blocks_arrive_in`.

## 7.6 Benchmark (issue AC3): `< 5s`, warm cache

Machine: **Apple M1 Max, 10 cores (8 performance + 2 efficiency), 32 GiB RAM, macOS 26.5.2
(build 25F84)**. Release binary, page cache warmed by a discarded first run, median of 10.

```bash
CORPUS_ROOT=<outside> uv run python3 corpus/bench.py
```

The harness aborts on an unexpected exit code or empty findings (`time_run`), its entry point returns
non-zero with no timing row when a run fails (`TestTheBenchmarkStopsWhenARunFails`), and
`verify_subject` compares the output's hash with `corpus/runs.sha256` before timing, so it cannot time
a failing binary or a substituted `CORPUS_ROOT`.

| repo | lines | median | min | max |
|---|---|---|---|---|
| requests | 12 032 | **28.5ms** | 28.3ms | 31.4ms |
| pydantic | 170 389 | **266.0ms** | 263.1ms | 272.0ms |
| langgraph | 185 740 | **287.6ms** | 284.8ms | 290.8ms |
| crewAI/lib/crewai | 211 664 | **339.2ms** | 331.1ms | 346.0ms |
| OpenHands | 240 504 | **448.0ms** | 440.8ms | 452.7ms |
| openai-agents-python | 303 693 | **292.4ms** | 280.9ms | 316.9ms |

Wall-clock on one machine: re-runnable, not byte-reproducible; medians moved up to ~15% across runs
and no assertion depends on them. ~100 k lines (bracketed by 71 746 and 170 389) is **under 250 ms,
more than 20x inside the 5 s budget**.

The near-path quadratic risk did not appear on this corpus (no licence-header population) but is real
on synthetic input: 2 000 files sharing a one-token-different header took 3.05 s, because every pair
is a real edge and the prefix filter in `src/detect/duplicate.rs` removes none.

## 7.7 Which unit of volume is more precise (issue AC1b)

Protocol and the 51 annotations: `corpus/annotations.md` §2. Calibrated to equal alert volume
(8 comment + 165 docstring alerts, one cell at 164 because of ties), on the 51-block disagreement set:

| unit | precision on the disagreement set |
|---|---|
| `tokens_norm` (cl100k) | **0.269** (7 of 26) |
| **words** (shipped) | **0.231** (6 of 26) |
| `chars_norm` | 0.231 (6 of 26) |
| `tokens_raw` (cl100k) | 0.080 (2 of 25) |

`tokens_norm` leads words by one block, which this sample cannot resolve; on normalised text cl100k is
about one token per word. What it does show: **normalised beats raw** by about three times. 0.231 is
not the rule's precision — the set is the 51 hardest of 11 574 blocks.

### Settled by the owner, 2026-07-26: the unit stays **words**

Decided before `v0.1.0`, when the change was still free. A token unit would freeze a BPE into the
meaning of `comment-max-volume`, and cl100k charges **2.14 tokens per word on Cyrillic against 1.01 on
English**; a word is the same unit in every language and checkable by eye.

## 7.8 The anti-false-positive gate (issue AC4/AC5) is not closed here

> Red since round 2: 29/80, upper bound 0.472 (annotations §10).
>
> Round 1 alone, on ten held-out repositories, had passed at FP share 0.275 against a pre-registered
> 0.40 (`corpus/PREREGISTRATION.md`, `corpus/annotations.md` §7).

The pinned corpus has no hand-cleaned repository to tell findings from false positives, so the gate
moved to the second epic. `corpus/annotations.md` §3 states what is not offered as a substitute.
AC1, AC1b, AC2 and AC3 are unaffected.

---

# Appendix — the raw distributions

Not pasted (several hundred lines, quoting checkout prose verbatim); the decisions above carry the
numbers they rest on. Regenerate:

```bash
make corpus.measure
```

The pins are in `corpus/corpus.lock`; a changed line there changes every number.
