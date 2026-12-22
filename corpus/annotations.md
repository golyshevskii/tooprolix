# Annotations — what was labelled by hand, and what it showed

Every number comes from the shipped `tooprolix` binary, or from the pyo3 export
`tooprolix.prose_blocks` of early builds, never from a re-implementation. Each section names its
build; `corpus/runs.sha256` pins the current runs of the ten corpus repositories.

Condensed on 2026-12-22. The text just before, with the tables of rounds 1–6, is `b4d31f7` in
`refs/pull/125/head`. An older artifact or commit cites the sections of its own time: read it beside
the file of that commit.

```bash
cargo build --release --locked
CORPUS_ROOT=<a directory with no ancestor .gitignore> ./corpus/run_all.sh  # why: REPORT.md §7.1
```

## 1. AC1 — `TPX003` precision on a hand-annotated sample

### Protocol

Fixed before the draw and enforced by `corpus/sample_clusters.py`: the unit is the cluster; the
population is near clusters only (`weakest.similarity < 1.0`); round-robin, the first 4 clusters of
each repository by the finding's own `(path, line)`
(`CORPUS_ROOT=… uv run python3 corpus/sample_clusters.py --per-repo 4`). Question: should one copy
be deleted or merged? Boundary rule, written during annotation (hence §1.3's band): **no** when the
overlap is confined to parameter entries (`Args:`, `Attributes:`, `:param:`) **and** the summary,
examples and notes differ per callable; **yes** otherwise, including a whole block repeating bar a
verb, a version or `sync`/`async`.

### 1.1–1.2 Population and the 24 verdicts

617 clusters, 224 near (OpenHands 65/28, crewAI `lib/crewai` 90/58, langgraph 264/88,
openai-agents-python 70/13, pydantic 120/31, requests 8/6), four drawn from each at `772c1c3` /
`v0.3.8`; current runs no longer reproduce them. Verdicts: §1.4's column "§1.2". **Precision 21/24 =
0.875 ≥ 0.8: AC1 met.** The templated
`requests.post`/`put`/`patch` docstrings (#12), identical bar the verb, score 0.898, while genuine
findings go down to 0.750 (#9).

### 1.3 Sensitivity

The number turns on one class, API-reference docstrings of distinct callables sharing a parameter
vocabulary (#5, #11, #12, #13, #23, #24, all but #13 in `pydantic_core/core_schema.py` and
`requests/{api,sessions}.py`). All six **no**: 18/24 = 0.750, below the AC; all six **yes**: 1.000.
Not covered: exact clusters and recall.

### 1.4 Protocol migration — the same 24 under the accepted rule (2026-07-30)

EPIC.md Decisions #16 replaced §1's boundary rule: discard the reference scaffolding (templated
summary, `Args`/`Attributes`/`:param:`/returns/raises entries, callable-specific examples); the
finding is actionable **only if** what remains asserts the same thing in substance **and** a
concrete owner or cross-reference removes one copy without making either reference incomplete; the
annotation names the fix. Re-judging known cases is not held-out evidence, and the annotator knew
the post-change detector (against confirmation bias: #20 is `no` although the detector keeps it).

| # | repo | weakest | cluster | §1.2 | §1.4 | why, or the named owner |
|---|---|---|---|---|---|---|
| 1 | OpenHands | 0.885 | "caller has no new key" rationale in two files | yes | **yes** | one copy cites the other |
| 2 | crewAI | 0.760 | A2UI extraction in `models.py` / `v0_9.py` | yes | **yes** | `v0_9` cites `models` |
| 3 | langgraph | 0.829 | `get_tuple`, postgres and sqlite | yes | **yes** | `BaseCheckpointSaver.get_tuple` |
| 4 | openai-agents-python | 0.829 | `Computer` / `AsyncComputer` | yes | **yes** | "async variant of `Computer`" |
| 5 | pydantic | 0.805 | `plain` / `wrap` serializer schemas | no | **no** | templated summary only |
| 6 | requests | 0.908 | `BaseAdapter.send` / `HTTPAdapter.send` | yes | **yes** | `BaseAdapter.send` |
| 7 | OpenHands | 0.800 | a second rationale in #1's files | yes | **yes** | one copy cites the other |
| 8 | crewAI | 0.776 | `a2a/wrapper.py` sync/async kickoff | yes | **no** | only `(sync)`/`(async)` survives |
| 9 | langgraph | 0.750 | `put`, three savers | yes | **yes** | `BaseCheckpointSaver.put` |
| 10 | openai-agents-python | 0.971 | `SQLiteSession` / `AsyncSQLiteSession` | yes | **yes** | async cites sync |
| 11 | pydantic | 0.759 | `float_schema` / `decimal_schema` | no | **no** | templated summary only |
| 12 | requests | 0.898 | `api.post` / `put` / `patch` | yes | **no** | templated summary only |
| 13 | OpenHands | 0.808 | `gitlab_webhook_store` update/delete | yes | **no** | templated summary only |
| 14 | crewAI | 0.806 | `agent/core.py` sync/async handlers | yes | **no** | only `(sync path)`/`(async path)` survives |
| 15 | langgraph | 0.882 | `_cursor` on six classes | yes | **yes** | *boundary*: byte-identical summary; a shared base |
| 16 | openai-agents-python | 0.924 | session `__init__` sync/async | yes | **no** | only `Initialize the {async }SQLite session` survives |
| 17 | pydantic | 0.818 | `arguments_parameter` / `_v3_` | yes | **yes** | *boundary*: v3 cites v1 |
| 18 | requests | 0.889 | `Response.__bool__`, `__nonzero__`, `ok` | yes | **yes** | `ok` owns it |
| 19 | OpenHands | 0.776 | org listing in a service and its store | yes | **yes** | *boundary*: the store owns it |
| 20 | crewAI | 0.917 | `execute_task` sync/async | yes | **no** | only `…{ asynchronously}` survives |
| 21 | langgraph | 0.800 | `list`/`alist`, four copies | yes | **yes** | `BaseCheckpointSaver.alist` |
| 22 | openai-agents-python | 0.760 | four MCP server `__init__` | yes | **no** | one member is `Args:` alone |
| 23 | pydantic | 0.795 | `url_schema` / `multi_host_url_schema` | no | **no** | templated summary only |
| 24 | requests | 0.793 | `Session.options` / `head` / `delete` | yes | **no** | templated summary only |

**Corrected ground truth: 13 actionable, 11 not**; eight flipped `yes → no` against §1.2 (five against
§1.3's strict reading, which had #12, #13 and #24 as `no` already), none the other way. #15,
#17, #19 are boundary calls (a byte-identical summary, an owner nameable); strict makes them `no`:
10 / 14.

### 1.5 The narrative-only detector measured against the corrected ground truth

At `feat/narrative-only-tpx003` the detector emits 15 of the 24 and drops #5, #8, #11, #12, #14, #16,
#22, #23, #24.

Precision rises from 0.542 to **0.867** on the main reading (13 actionable) and from 0.417 to
**0.667** on the strict one (10), with recall 1.000 on both.

**The residual is not closable by the threshold.** The two surviving false positives, #13 and #20,
are templated summaries differing by one token at **0.800**, where #7, a copied rationale with no
scaffolding and a genuine finding, also scores 0.800; #2, #21 and #3 score 0.760, 0.769, 0.772. The
same class has a 1.000 form: two unrelated functions with identical templated summaries are one exact
finding. Closing it needs a rule about templated summary lines.

## 2. AC1b — which unit of volume is more precise

Blocks come from the shipped extractor (`tooprolix.prose_blocks`), and `corpus/units.py --verify`
first reproduces the 173 `TPX001`/`TPX002` findings exactly from 11 574 blocks. Each unit gets the
threshold that fires on as many blocks as words, per kind (`MAX_ALERT_DRIFT` allows one alert).
Comment / docstring thresholds: words 150 / 200 (8 / 165 alerts), `chars_norm` 810 / 1261,
`tokens_norm` 157 / 221, `tokens_raw` 248 / 338 (164 docstring alerts, no threshold gives 165).

The disagreement set, the union of each unit's symmetric difference with words, is **51 blocks**,
emitted without the proposing unit and ordered by a SHA-256 prefix; `--join` fails closed on a
missing, extra or invalid label in `corpus/unit_labels.tsv`; one annotator can still recognise a
block type. Asked "is this verbose **prose**?", 40 of the 51 are tables, JSON, code or commented-out
code, all `no`.

| unit | proposed | verbose prose | precision |
|---|---|---|---|
| `tokens_norm` | 26 | 7 | **0.269** |
| **words** | 26 | 6 | **0.231** |
| `chars_norm` | 26 | 6 | 0.231 |
| `tokens_raw` | 25 | 2 | 0.080 |

One block of 26 separates `tokens_norm` from words, which this sample cannot resolve; on normalised
text cl100k is about one token per word, but 2.14 per word on Cyrillic against 1.01 on English.
0.231 ranks units on the hardest 51 blocks; it is not the volume rules' precision. **AC1b met; no
unit change.** Labels are keyed by digest: 47 carried over, 4 new, 11 unused and dropped.

## 3. Dry run on calibration data

**Not held-out evidence and no part of the gate**, and not blind: nine of the first ten near clusters
overlap those judged in §1.4. It rehearsed the artifact format and the rule of `PREREGISTRATION.md` §3
before its four readings, and now shows what each detector change does to 30 fixed-rule draws (20 exact,
10 near) from the first six corpus repositories. A cluster that leaves the draw is dropped with its
verdict; the one that joins is labelled afresh. Verdicts, reasons and fixes:
`corpus/dry_run_classification.json`, which `classification.py` checks against the runs.

| detector | FP / 30 | what moved |
|---|---|---|
| `v0.4.0` | 12 | first draw: exact 10/20, near 2/10; strict 18 |
| the same, comparing `<`, `>`, `=` | 11 | one exact FP became near; strict 17 |
| `v0.6.0` | 7 | #100: six clusters replaced |
| #111 | 4 | five replaced |
| round 7's, `7e5caa8` | **5** | thirteen replaced, 12 of them TP: exact 3/20, near 2/10 |

FP shapes first named here: scaffolding a third party generates (`alembic init`), a bare link as a
docstring, and a comparison operator lost in normalisation (`with size 0` against `with size > 0` at
1.000). For the last, `is_operator_here` in `src/extract.rs` now keeps an operator where it compares and
drops it where it is punctuation; that pair scores 0.750 and is still reported, as near.

`inspect.getdoc` walks the MRO, so deleting an override's docstring leaves `help()` complete when the
base carries it: *an override repeating its base* is actionable, *two unrelated callables sharing a
summary* is not.

## 4. Rounds 1–6 — development data

Six rounds on held-out repositories, none of them scanned before its round. Round 3 checked #95 and was
not registered. The gate asks for a 95% Wilson upper bound of the FP share of at most 0.40; round 1 was
judged on the share itself.

| round | date | detector | FP / n | upper bound | strict | verdict | round 7's detector on the same labels |
|---|---|---|---|---|---|---|---|
| 1 | 2026-07-30 | `53585f5` | 11/40 | 0.428 | 18 | PASS by share, 0.275 | 0/15 |
| 2 | 2026-12-05 | `ece8549` | 18/40; 29/80 with round 1 re-run on `ece8549` | 0.472 pooled | 24 | RED | 0/13 |
| 3 | 2026-12-05 | #95 | 29/80 codex, 37/80 Claude | 0.47 – 0.57 | — | red, not registered or settled | labels not kept |
| 4 | 2026-12-06 | `354a7c9` | 52/120 | 0.523 | 63 | RED | 13/67 = 0.194 |
| 5 | 2026-12-10 | `3db9200` | 39/120 | 0.413 | 46 | RED | 20/89 = 0.225 |
| 6 | 2026-12-12 | `3db9200` | 49/120 | 0.498 | 52 | RED | 21/88 = 0.239 |

The verdicts are not one detector swinging: the detector changed after rounds 2, 3, 4 and 6, each time
using their false positives, so every round here is development data. Those were licence and author
headers (#95), examples, migrations and separate bundles (#98–#100), copied files and notes that already
name their owner (#111), and side-by-side public reference and generated files (round 7's detector). The
last column counts the labelled clusters that detector still emits; it was built on these labels, so the
column flatters it and proves nothing by itself. Claude and codex labelled rounds 2 and 4–6 separately,
codex blind, and the owner settled what they disagreed on. In round 5 the owner had seen both totals
first; later rounds did not repeat that. Artifacts with every verdict: round 1 in
`corpus/holdout_classification.json`, round 2 and the re-run `dd5430d` in `refs/pull/93/head`, round 4
`ad1223d` in `refs/pull/101/head`, rounds 5 and 6 `12041bc` and `197c272` in `refs/pull/110/head`; round
3 is a summary in #95.

## 5. Round 7 — PASS (2026-12-22)

**`PASS: 95% Wilson upper bound 0.343 of FP share 0.258 against the pre-registered threshold 0.400 (31
FP / 120 clusters)`**, and an estimated 0.900 of the true positives of `main` (`4c40514`) kept, against
a floor of 0.80. `TPX003` leaves preview. Twenty fresh repositories, detector `7e5caa8`, registered in
`PREREGISTRATION.md` §7 before any was cloned.

| | FP / n | rate | 95% Wilson | upper bound at ρ = 0.10, 0.20 |
|---|---|---|---|---|
| exact | 22/90 | 0.244 | 0.167 – 0.342 | |
| near | 9/30 | 0.300 | 0.167 – 0.479 | |
| **all** | **31/120** | **0.258** | **0.188 – 0.343** | 0.366, 0.386 |

The detector emits 909 clusters and drops 299 that `main` reports; 10 of the 40 drawn from those are TP.
Strict 37/120. Three files of 19771 are skipped. Claude and codex (`gpt-6.3-astra`, high) labelled 160
records blind and agreed on 133; the owner settled 27, 15 of them in the gate. Either annotator alone
passes both criteria: Claude 31 FP and 0.928 kept, codex 34 and 0.853. The draw gives repositories equal
turns; weighted by each repository's clusters instead, the settled labels give FP 0.227 and 0.859 kept.

**Disclosed.** Were every disputed gate record FP, 40/120 would be RED (0.422). For three records (R7-7,
36, 37) the owner took the advice of the detector's author, given before any count; with all three FP,
33/120 passes. `classification.py` enforces the first criterion only; the second is computed from the
counts above. The artifact and the 40 removed clusters are in `2e1dbb5` (`refs/pull/125/head`); the next
commit removes both and keeps the run pins. Later commits of #125 change how some unusual sources are
read, and leave the output of all 111 measured runs, round 7's included, byte-identical.

### 5.1 The same detector on the earlier repositories

After the round the detector ran on 110 earlier repositories, those of rounds 1–6 and the ten of
`corpus.lock`. Both annotators labelled 342 clusters blind: from each repository up to two that the
detector emits and two that only `main` emits. Thirteen repositories had neither. Most of these
repositories shaped the rule, so this is a diagnosis, not a second holdout. Disagreements were not
settled and the labels are not committed. Shares are weighted by each repository's population; intervals
are a 95% bootstrap over repositories.

| | Claude | codex |
|---|---|---|
| FP share, all 110 | 0.21 (0.12 – 0.34) | 0.23 (0.12 – 0.38) |
| FP share, the ten of `corpus.lock` | 0.43 (0.25 – 0.52) | 0.39 (0.07 – 0.73) |
| TPs of `main` kept, all 110 | 0.92 (0.87 – 0.96) | 0.87 (0.76 – 0.93) |

Both averages are under 0.40, but projects and rounds differ, and two labels per repository do not show
that the rule is stable on a new project. Of 87 repositories with two emitted clusters labelled, both
are FP in 9 by Claude and 7 by codex. By codex round 2 alone has an FP share of 0.46 and keeps 0.62.
The ten of `corpus.lock` sit at the threshold, on 20 labels.

**What the rule now misses.** On full checkouts of those ten, clusters go from 1760 to 1345. The real
losses are overrides that repeat a base docstring, thin wrappers that repeat what they call, and a
public module copied under another name. A heuristic for the first two, matching calls and base classes
by name, selects 33 of the 162 removed clusters labelled: 19 TP and 14 FP by Claude, 25 and 8 by codex.
That margin was judged too thin, so the graded detector stays.
