# Annotations — validate-detectors-on-reference-corpus (2026-07-26)

Every number here comes from the shipped `tooprolix` binary via `corpus/runs/*.json` (holdout:
`corpus/holdout_runs/`), or from the pyo3 export `tooprolix.prose_blocks` of early builds, never from
a re-implementation of a detector. Each section names its build; the runs are pinned to `v0.5.8` (§9).
§10's runs are not committed; they are at `dd5430d` in `refs/pull/93/head`.

```bash
cargo build --release --locked
CORPUS_ROOT=<a directory with no ancestor .gitignore> ./corpus/run_all.sh
```

Why `CORPUS_ROOT` must have no ancestor `.gitignore`: the header of `corpus/run_all.sh` and
`corpus/REPORT.md` §7.1.

---

## 1. AC1 — `TPX003` precision on a hand-annotated sample

### Protocol

The sampling rules were fixed before the draw and are enforced by `corpus/sample_clusters.py`. The
boundary rule was written during annotation, which is why §1.3 reports a band.

* **Unit:** the cluster, which is what a finding is since `change-finding-model-to-clusters`.
* **Population:** near clusters only, `weakest.similarity < 1.0`. A near edge scoring exactly 1.0
  counts as exact and is dropped; `Cluster` has no provenance field, so this is the only signal.
* **Selection:** round-robin, the first 4 clusters of each repository by the finding's own
  `(path, line)`. A global prefix over `(repo, path, line)` lies entirely inside `OpenHands`.
* **Reproduced by:** `CORPUS_ROOT=… uv run python3 corpus/sample_clusters.py --per-repo 4`.
* **Question per cluster:** should one of the copies be deleted or merged?
* **Boundary rule** (added during annotation). The answer is **no** when **both** hold, **yes**
  otherwise:

  1. the overlap is confined to parameter / attribute reference entries (`Args:`, `Attributes:`,
     `:param:`), and
  2. the non-parameter content — summary line, examples, notes — says something *different* about
     each callable.

  Where the overlap extends past the reference table — the whole block repeating bar a verb, a version
  token or `sync`/`async` — the verdict is **yes** even when the parameter sets are identical.

  An earlier write-up omitted criterion 2, which made verdicts #23 (`no`) and #24 (`yes`) look
  contradictory. All 24 were re-checked against the full rule and none changed. Under the partial
  rule #23 would be `yes` and the result 22/24 = 0.917, so the omission lowered the reported number.

### 1.1 Population

| repo | `TPX003` clusters | of them near (`weakest < 1.0`) | sampled |
|---|---|---|---|
| OpenHands | 65 | 28 | 4 |
| crewAI (`lib/crewai`) | 90 | 58 | 4 |
| langgraph | 264 | 88 | 4 |
| openai-agents-python | 70 | 13 | 4 |
| pydantic | 120 | 31 | 4 |
| requests | 8 | 6 | 4 |
| **total** | **617** | **224** | **24** |

### 1.2 The 24 verdicts

Drawn from the runs at `772c1c3` / `v0.3.8`, before `exclude-reference-scaffolding-from-tpx003`; the
current `corpus/runs/` no longer reproduces these 24. §1.4 re-judges them under the accepted rule.

| # | repo | weakest | what the cluster is | verdict | why |
|---|---|---|---|---|---|
| 1 | OpenHands | 0.885 | the same "caller has no new key" rationale, copied between `enterprise/server/routes/org_profiles.py` and `openhands/app_server/settings/settings_router.py` | **yes** | one rationale, two files; one copy should reference the other |
| 2 | crewAI | 0.760 | `models.py` / `v0_9.py` — same A2UI extraction method on two protocol versions | **yes** | text identical bar "v0.9"; a versioned copy |
| 3 | langgraph | 0.829 | `get_tuple` on the postgres and sqlite checkpointers | **yes** | one abstract-method contract, two backends; the base class already holds it |
| 4 | openai-agents-python | 0.829 | `Computer` / `AsyncComputer` in one file | **yes** | sync/async mirror; the second could say "async variant of `Computer`" |
| 5 | pydantic | 0.805 | `plain` vs `wrap` serializer schema constructors | **no** | different parameter sets (`schema` is extra); the overlap is the shared `Args` entries |
| 6 | requests | 0.908 | `BaseAdapter.send` and `HTTPAdapter.send` | **yes** | an override repeating its own base class; docstring inheritance covers it |
| 7 | OpenHands | 0.800 | second copied rationale between the same two files as #1 | **yes** | same as #1 |
| 8 | crewAI | 0.776 | `a2a/wrapper.py` sync/async kickoff helpers | **yes** | sync/async mirror of one behaviour, adjacent in one file |
| 9 | langgraph | 0.750 | `put` on postgres, shallow-postgres and sqlite savers | **yes** | one method, three backends |
| 10 | openai-agents-python | 0.971 | `SQLiteSession` / `AsyncSQLiteSession` class docstrings | **yes** | sync/async mirror |
| 11 | pydantic | 0.759 | `float_schema` vs `decimal_schema` | **no** | different parameter sets (`max_digits`, `decimal_places`); shared numeric-constraint vocabulary only |
| 12 | requests | 0.898 | `api.post` / `api.put` / `api.patch` | **yes** | the whole block repeats bar the verb, so the overlap is not confined to the `Args` table — criterion 1 fails |
| 13 | OpenHands | 0.808 | `gitlab_webhook_store` update/delete | **yes** | the duplicated part is the project_id/group_id invariant, hoistable to the class |
| 14 | crewAI | 0.806 | `agent/core.py` sync/async error handlers | **yes** | sync/async mirror |
| 15 | langgraph | 0.882 | `_cursor` context manager on six saver/store classes | **yes** | one helper, six copies |
| 16 | openai-agents-python | 0.924 | session `__init__` sync/async pair | **yes** | sync/async mirror |
| 17 | pydantic | 0.818 | `arguments_parameter` vs `arguments_v3_parameter` | **yes** | same behaviour, two schema versions — a versioned copy, like #2 |
| 18 | requests | 0.889 | `Response.__bool__`, `__nonzero__`, `ok` | **yes** | two of the three are `return self.ok` with `ok`'s docstring copied verbatim |
| 19 | OpenHands | 0.776 | `org_service` and `org_store` paginated org listing | **yes** | one behaviour across a service and its store |
| 20 | crewAI | 0.917 | `execute_task` sync/async | **yes** | sync/async mirror |
| 21 | langgraph | 0.800 | `list`/`alist` across postgres and sqlite | **yes** | one method, four copies |
| 22 | openai-agents-python | 0.760 | four MCP server `__init__` docstrings (stdio / SSE / streamable HTTP / base) | **yes** | the overlapping part is one `cache_tools_list` explanation pasted four times |
| 23 | pydantic | 0.795 | `url_schema` vs `multi_host_url_schema` | **no** | overlap is confined to the `Args` table (identical parameter sets), while the summary and the worked example differ per constructor — criterion 1 **and** 2. The closest call in the sample; see §1.3 |
| 24 | requests | 0.793 | `Session.options` / `head` / `delete` | **yes** | same as #12: nothing but the verb distinguishes the blocks, so criterion 1 fails |

**precision = 21 / 24 = 0.875 ≥ 0.8 → AC1 met.**

### 1.3 Sensitivity

The number depends on one class only: API-reference docstrings for distinct callables that share a
parameter vocabulary — #5, #11, #12, #13, #23, #24, concentrated in
`pydantic-core/python/pydantic_core/core_schema.py` and `requests/src/requests/{api,sessions}.py`.
Strictest reading (all six **no**): **precision = 18 / 24 = 0.750**, below the AC. Loosest (all six
**yes**): **precision = 24 / 24 = 1.000**.

> **0.875 under the stated protocol; the whole uncertainty is one class of six clusters, and the
> band across the two extreme readings is 0.750 – 1.000.**

If the owner makes the strict reading the product's definition, the detector is below the AC on
API-reference prose; that is second-epic threshold/feature work. Not covered by the sample: exact
clusters (398 of the corpus's 646 at task 4a; 393 of 617 here) and recall.

### 1.4 Protocol migration — the same 24 re-judged under the accepted rule (2026-07-30)

§1.2 stays as the historical record. This is the protocol migration EPIC.md Decisions #16 called for
when it replaced §1's boundary rule; re-judging known cases is **not** held-out evidence.

**The rule** (Decisions #16): discard the reference scaffolding first — templated summary line,
`Args`/`Attributes`/`:param:`/returns/raises entries, callable-specific examples. The finding is
actionable **only if** what remains asserts the same thing in substance *and* a concrete canonical
owner or cross-reference is nameable that removes one copy without making either callable's
reference incomplete. The annotation must name the fix.

**Not blind:** the annotator (the supervisor) knew the detector's post-change behaviour on several
clusters. Against pure confirmation bias: #20 was marked `no` although the detector keeps it.

| # | §1.2 said | now | why, under the accepted rule | named owner |
|---|---|---|---|---|
| 1 | yes | **yes** | pure narrative rationale in two files, no scaffolding at all | one copy cites the other |
| 2 | yes | **yes** | shared `raw_decode`/braces implementation contract beyond the summary | `v0_9` cites `models` |
| 3 | yes | **yes** | substantive shared behaviour paragraph survives the strip | `BaseCheckpointSaver.get_tuple` |
| 4 | yes | **yes** | identical paragraph on subclass runtime and the `keys` argument | "async variant of `Computer`" |
| 5 | no | **no** | templated summary only (`…with a {function\|wrap function}`) | — |
| 6 | yes | **yes** | override repeating its base; the base class is a concrete owner | `BaseAdapter.send` |
| 7 | yes | **yes** | pure narrative rationale, as #1 | one copy cites the other |
| 8 | yes | **NO — flipped** | after the strip only `…support (sync)`/`(async)` remains | none without breaking `help()` |
| 9 | yes | **yes** | shared parent-config contract paragraph survives | `BaseCheckpointSaver.put` |
| 10 | yes | **yes** | three identical substantive sentences, no `Args` at all | async cites sync |
| 11 | no | **no** | templated summary only (`a {float\|decimal} value`) | — |
| 12 | no | **no** | templated summary only (`Sends a {POST\|PUT\|PATCH} request`) | — |
| 13 | no | **no** | templated summary only (`{Update\|Delete} a webhook entry…`) | — |
| 14 | yes | **NO — flipped** | after the strip only `…(sync path)`/`(async path)` remains | none without breaking `help()` |
| 15 | yes | **yes** | *boundary.* Summary byte-identical across six helpers, not a per-callable template | a shared mixin/base |
| 16 | yes | **NO — flipped** | after the strip only `Initialize the {async }SQLite session` remains | none without breaking `help()` |
| 17 | yes | **yes** | *boundary.* Summary byte-identical; all that distinguishes them is the example | v3 cites v1 |
| 18 | yes | **yes** | three identical substantive sentences, no `Args` | `ok` owns it |
| 19 | yes | **yes** | *boundary.* Summary byte-identical across a service and its store | the store owns it |
| 20 | yes | **NO — flipped** | after the strip only `…with the agent{ asynchronously}` remains | none without breaking `help()` |
| 21 | yes | **yes** | shared ordering-contract paragraph survives the strip | `BaseCheckpointSaver.alist` |
| 22 | yes | **NO — flipped** | its first member is `"""` + `Args:` and nothing else — **no narrative exists** | — |
| 23 | no | **no** | templated summary only (`…with possibly multiple hosts`) | — |
| 24 | no | **no** | templated summary only (`Sends a {OPTIONS\|HEAD\|DELETE} request`) | — |

**Corrected ground truth: 13 actionable, 11 not.** Five verdicts flipped `yes → no`
(#8, #14, #16, #20, #22), none the other way. Three (#15, #17, #19) are boundary calls: their summary is
byte-identical rather than a per-callable template, marked `yes` because an owner is nameable. Under
the strict reading they are `no`, giving **10 actionable / 14 not**.

### 1.5 The narrative-only detector measured against the corrected ground truth

Detector at `feat/narrative-only-tpx003`. Of the 24 sampled clusters it emits **15** and drops **9**
(#5, #8, #11, #12, #14, #16, #22, #23, #24).

| reading | before (all 24 emitted) | after (15 emitted) | recall |
|---|---|---|---|
| **main** (13 actionable) | 13/24 = **0.542** | 13/15 = **0.867** | 13/13 = **1.000** |
| **strict** (10 actionable) | 10/24 = **0.417** | 10/15 = **0.667** | 10/10 = **1.000** |

Recall on this sample is 1.000 before and after: the detector drops no cluster the accepted rule calls
actionable.

**The residual is not closable by the threshold.** Two false positives survive, #13 and #20, both a
templated summary whose copies differ by one token, scoring **0.800**:

| cluster | verdict | post-change weakest |
|---|---|---|
| #13 `gitlab_webhook_store` update/delete | **not actionable** | **0.800** |
| #20 `execute_task` sync/async | **not actionable** | **0.800** |
| **#7 copied rationale, two files, zero scaffolding** | **actionable** | **0.800** |
| #2 versioned copy | actionable | 0.760 |
| #21 `list`/`alist`, four backends | actionable | 0.769 |
| #3 `get_tuple`, six backends | actionable | 0.772 |

Any threshold that removes #13 and #20 removes #7 as well; one above 0.769 also removes #2, #3
and #21.

The same class has a 1.000 form: two unrelated functions with *identical* templated summaries
(constructed: `"""Sends the prepared request now.` above different `Args:` tables) are one finding on
the exact path. The floor in `is_compared` is `SHINGLE_K`-sized and this narrative is five words.
Closing it needs a rule about templated summary lines, a judgement outside this task.

---

## 2. AC1b — which unit of volume is more precise

### Protocol

* **Blocks from the shipped extractor:** `tooprolix.prose_blocks(path, source)`, the pyo3 export of
  `extract()`, same `>= 2 lines AND >= 8 words` filter.
* **Validated against the CLI first:** `corpus/units.py --verify` replays the shipped limits (200
  docstring / 150 comment, strictly greater) and requires the addresses to equal the
  `TPX001`/`TPX002` findings in `corpus/runs/`: **173 volume findings reproduced exactly** from
  11 574 blocks over the six runs. A mismatch aborts.
* **Equal alert volume:** each alternative unit gets the threshold that fires on as many blocks, per
  kind, as words:

  | unit | comment threshold | comment alerts | docstring threshold | docstring alerts |
  |---|---|---|---|---|
  | words (shipped) | 150 | 8 | 200 | 165 |
  | `chars_norm` | 810 | 8 | 1261 | 165 |
  | `tokens_norm` (cl100k) | 157 | 8 | 221 | 165 |
  | `tokens_raw` (cl100k) | 248 | 8 | 338 | **164** |

  No `tokens_raw` threshold fires on exactly 165 of the 7 980 docstring blocks (counts step
  164 → 166), so calibration takes the nearest count within one alert, ties toward fewer; beyond one
  it aborts (`MAX_ALERT_DRIFT` in `corpus/units.py`, tested both ways).

* **Disagreement set**, the union of the symmetric differences against words:

  | unit | fires | agrees with words | disagrees |
  |---|---|---|---|
  | `chars_norm` | 173 | 160 | 26 |
  | `tokens_norm` | 173 | 161 | 24 |
  | `tokens_raw` | 172 | 156 | 33 |

  **Union: 51 blocks.** The AC's "fewer than 10 disagreements" escape did not apply.

### The blindness mechanism

Annotator and calibrator are the same agent, so blindness is built as data:

* `corpus/units.py --emit` writes the 58 blocks with the proposing unit stripped, identified by a
  12-character SHA-256 prefix of `(normalised text, path, line)` and ordered by that digest.
* Verdicts went into `corpus/unit_labels.tsv` (digest → yes/no) from that file only.
* `corpus/units.py --join corpus/unit_labels.tsv` joins afterwards and fails closed: exactly one
  `yes`/`no` per block of the set, no extras, else a non-zero exit naming the digest. Proved with a
  removed label, an extra label and a `probably`.
* `load_blocks` asserts the walked `.py` count per run against the column `corpus/run_all.sh`
  records, because `--verify` checks only finding addresses: a walk that dropped one finding-free file
  (44 blocks) still printed "183 volume findings reproduced exactly".
* The alerts column above is counted from the firing set; `CalibrationError` enforces the match.

**Guaranteed:** order and identifiers carry no information about the proposing unit, and a revised
label shows as a change to a committed file. **Not guaranteed:** the annotator can still recognise a
block type (blindness to the unit, not the block), and there is a single annotator, so no
inter-annotator agreement.

### The annotation question

**"Is this verbose PROSE?"**, not "is this a long block". Parameter and attribute tables, pasted JSON,
ASCII tables, code examples and commented-out code have length set by the symbol, not the author.
**40 of the 51 blocks are of that kind and were labelled `no`.**

### Result

| unit | proposed (of the 51) | annotated verbose prose | precision |
|---|---|---|---|
| `tokens_norm` (cl100k) | 26 | 7 | **0.269** |
| **words** (shipped) | 26 | 6 | **0.231** |
| `chars_norm` | 26 | 6 | 0.231 |
| `tokens_raw` (cl100k) | 25 | 2 | 0.080 |

`tokens_norm` leads words by one block of 26, a margin this sample cannot resolve. `tokens_raw`
scores about a third of the normalised units, dragged up by embedded code, JSON and argument tables.
On normalised text cl100k charges about one token per word (p50 = 1.056), so words and `tokens_norm`
are nearly one unit; what separates them is portability: **2.14 tokens per word on Cyrillic against
1.01 on English**. The unit is frozen in the JSON schema and in user `pyproject.toml` limits;
changing it is an owner decision.

**0.231 is not the volume rule's precision.** The disagreement set is the hardest 51 of 11 574
blocks, at the calibrated boundary. It ranks units; it is not a floor for `TPX001`/`TPX002`.

**AC1b met.** No unit change is made or proposed.

**Label provenance.** Labels are keyed by digest, so a label follows its block. Of the 51 blocks,
**47 already carried a label**, **4 were new** (labelled through the same blind `--emit`), and
**11 labels became unused** and were dropped from `corpus/unit_labels.tsv`.

---

## 3. The anti-false-positive gate (issue AC4/AC5) is NOT closed by this task

> **Superseded by §7**: the gate was closed later on ten held-out repositories (PASS, 0.275
> against a pre-registered 0.40). Kept as the record of that state.

The gate needs a repository whose prose a human has already cleaned by hand; only there can a false
positive be told from a real finding. The pinned corpus has none, so the gate moves to the second
epic. Deliberately not offered as substitutes:

* a run on an unaudited repository: its findings are unlabelled, so any count is uninformative;
* an uncommittable local measurement: a transcript, not an artifact.

AC1, AC1b, AC2 and AC3 are defined over the pinned corpus and are closed on it.

---

## 4. Dry run — the artifact schema and the marking rule, rehearsed on calibration data (2026-07-30)

**A dry run on calibration data: not held-out evidence, and not citable as any part of the
anti-false-positive gate.** Every cluster comes from `corpus/runs/*.json`, the six repositories that
calibrated the 150 / 200 word limits and the 0.75 Jaccard threshold. Purpose: test the record format
and the marking rule before they count, and inform the gate's threshold.

**Not blind:** the corpus numbers were visible, §1.4 had been read, and nine of the ten near clusters
are ones §1.4 had judged.

### 4.1 What was measured on

**Detector: `v0.4.0`.** Runs regenerated at `7de4c6e`; the tag `v0.4.0` is `cf65fd6`; `main` is
`e6adfed`. `git diff 7de4c6e e6adfed -- src/` is empty (only the version in `Cargo.toml`/`Cargo.lock`
differs), so all three carry the detector shipped to PyPI. AC9's tag is `v0.4.0`.

### 4.2 Population at `v0.4.0`

Re-measured from `corpus/runs/*.json`; matches the near 160 / exact 457 / total 617 carried forward
from task 13:

| repo | near (`weakest < 1.0`) | exact (`== 1.0`) | total |
|---|---|---|---|
| OpenHands | 21 | 43 | 64 |
| crewAI | 51 | 43 | 94 |
| langgraph | 47 | 213 | 260 |
| openai-agents-python | 12 | 60 | 72 |
| pydantic | 27 | 94 | 121 |
| requests | 2 | 4 | 6 |
| **total** | **160** | **457** | **617** |

### 4.3 The draw

`corpus/sample_clusters.py`, extended with `--population` and `--limit`: clusters ordered inside each
repository by the finding's own `(path, line)`, repositories interleaved round-robin in ASCII order of
the run name, and the interleaved sequence (never the individual pools) truncated to the sample size.

```bash
CORPUS_ROOT=… uv run python3 corpus/sample_clusters.py --population exact --per-repo 20 --limit 20
CORPUS_ROOT=… uv run python3 corpus/sample_clusters.py --population near  --per-repo 10 --limit 10
```

**20 exact and 10 near.** Exact is 457 of 617 clusters and its precision had never been measured:
0.875, 0.750, 0.867 and the 0.667–0.867 band are near-only numbers. The near half re-draws §1.4 —
nine of ten are §1.4's #1, #2, #3, #4, #7, #10, #18, #20 and #21, only near 5 is new — so it is a
consistency check, not evidence.

### 4.4 The marking rule, and the two readings it is reported under

EPIC.md Decisions #16 as restated in §1.4, applied unchanged:

1. discard `Args` / `Attributes` / `Returns` / `Raises` / `Yields` / `:param:` / `:rtype:` entries
   and callable-specific examples and doctests;
2. discard a summary line that is a **per-callable template** — the copies differing exactly in the
   token that names their own callable, verb or version;
3. **main reading:** keep a summary line that is **byte-identical** across copies (as §1.4 treated
   #15/#17/#19). **Strict reading:** discard every summary line;
4. the finding is actionable only if what remains asserts the same thing in substance **and** a
   concrete canonical owner or cross-reference is nameable that removes one copy without leaving
   either callable's reference incomplete. Every `TP` in the artifact names that fix, and
   `corpus/classification.py` refuses to load one that does not.

Five verdicts turn on one verified fact: `inspect.getdoc` walks the MRO, so deleting an override's
docstring leaves `help()` complete when the base carries it (checked for a plain method and
`__init__`). It separates *override repeats its base* (actionable) from *two unrelated callables
share a summary* (not).

### 4.5 The 30 verdicts

Full records — members, reason, named fix, FP shape, attributes — are in
`corpus/dry_run_classification.json`; the table is the index. *(boundary)* marks a boundary call.

#### Exact (20)

| # | repo | first member | verdict |
|---|---|---|---|
| 1 | OpenHands | `enterprise/migrations/env.py:5-6` (+1) | **TP** |
| 2 | crewAI | `a2a/extensions/base.py:179-183` (+1) | **FP** |
| 3 | langgraph | `checkpoint/postgres/__init__.py:86-91` (+3) | **TP** |
| 4 | openai-agents-python | `examples/agent_patterns/human_in_the_loop.py:20-27` (+2) | **FP** |
| 5 | pydantic | `pydantic_core/core_schema.py:3587-3606` (+1) | **TP** *(boundary)* |
| 6 | requests | `src/requests/adapters.py:137-150` (+1) | **TP** |
| 7 | OpenHands | `enterprise/migrations/env.py:86-87` (+1) | **FP** |
| 8 | crewAI | `agent/core.py:1985-1996` (+1) | **FP** |
| 9 | langgraph | `checkpoint/postgres/__init__.py:309-310` (+1) | **TP** |
| 10 | openai-agents-python | `examples/agent_patterns/human_in_the_loop.py:41-48` (+1) | **FP** |
| 11 | pydantic | `tests/serializers/test_dataclasses.py:261-266` (+2) | **TP** *(boundary)* |
| 12 | requests | `src/requests/cookies.py:584-591` (+1) | **TP** *(boundary)* |
| 13 | OpenHands | `enterprise/migrations/env.py:90-91` (+1) | **FP** |
| 14 | crewAI | `agent_adapters/base_agent_adapter.py:42-46` (+1) | **TP** |
| 15 | langgraph | `checkpoint/postgres/__init__.py:406-412` (+6) | **TP** *(boundary)* |
| 16 | openai-agents-python | `examples/agent_patterns/human_in_the_loop.py:66-73` (+1) | **FP** |
| 17 | pydantic | `tests/serializers/test_simple.py:67-69` (+1) | **FP** |
| 18 | requests | `tests/test_requests.py:2252-2254` (+1) | **FP** |
| 19 | OpenHands | `enterprise/migrations/env.py:103-112` (+1) | **FP** *(boundary)* |
| 20 | crewAI | `agent_adapters/langgraph/langgraph_tool_adapter.py:23-27` (+1) | **TP** *(boundary)* |

#### Near (10)

| # | repo | first member | weakest | verdict | same cluster as |
|---|---|---|---|---|---|
| 1 | OpenHands | `enterprise/server/routes/org_profiles.py:103-104` (+1) | 0.885 | **TP** | §1.4 #1 |
| 2 | crewAI | `a2a/extensions/a2ui/models.py:258-262` (+1) | 0.760 | **TP** | §1.4 #2 |
| 3 | langgraph | `checkpoint/postgres/__init__.py:120-151` (+5) | 0.769 | **TP** | §1.4 #21 |
| 4 | openai-agents-python | `src/agents/computer.py:9-14` (+1) | 0.829 | **TP** | §1.4 #4 |
| 5 | pydantic | `pydantic_core/core_schema.py:2370-2398` (+1) | 0.780 | **FP** | — (new) |
| 6 | requests | `src/requests/models.py:838-844` (+2) | 0.889 | **TP** | §1.4 #18 |
| 7 | OpenHands | `enterprise/server/routes/org_profiles.py:255-256` (+1) | 0.800 | **TP** | §1.4 #7 |
| 8 | crewAI | `agent/core.py:766-780` (+1) | 0.800 | **FP** | §1.4 #20 |
| 9 | langgraph | `checkpoint/postgres/__init__.py:193-226` (+5) | 0.772 | **TP** | §1.4 #3 |
| 10 | openai-agents-python | `src/agents/extensions/memory/async_sqlite_session.py:22-27` (+1) | 0.971 | **TP** | §1.4 #10 |

### 4.6 The rates

Computed by `corpus/classification.py` from the records, never stored in the artifact. 95% Wilson
score intervals.

| population | FP | clusters | FP rate | 95% Wilson |
|---|---|---|---|---|
| **exact** | 10 | 20 | **0.500** | 0.299 – 0.701 |
| **near** | 2 | 10 | **0.200** | 0.057 – 0.510 |
| **combined** | 12 | 30 | **0.400** | 0.246 – 0.577 |

Under the strict reading of step 3, records 5, 6, 12, 14, 15 and 20 flip to FP and no near record
moves:

| population | FP | clusters | FP rate | 95% Wilson |
|---|---|---|---|---|
| exact (strict) | 16 | 20 | **0.800** | 0.584 – 0.919 |
| near (strict) | 2 | 10 | 0.200 | 0.057 – 0.510 |
| combined (strict) | 18 | 30 | **0.600** | 0.423 – 0.754 |

The first measurement of the exact half: 0.500 under the stated reading, 0.800 under the strict one.
Near, on a sample 90 % re-judged from §1.4, agrees with §1.4's 13/15 precision and is not independent
evidence.

### 4.7 The false-positive shapes, and the three that are not in §1.5

1. **Templated / identical summary line, nothing else surviving** — §1.5's class, in both its 0.800
   and 1.000 forms: exact 2, 4, 8, 10, 16 and near 5, 8. The 1.000 form §1.5 had only constructed
   appears five times in twenty exact clusters, the largest FP shape. Near 8 is §1.5's named
   residual, counted in the numerator as Decisions #17 requires.
2. **Third-party generated scaffolding** (new, exact-only): records 7, 13, 19, three of OpenHands'
   four exact clusters — the `alembic init` template in two directories. The owner is upstream, and a
   cross-reference is overwritten on regeneration. Record 19 is a boundary call: a substantive
   paragraph survives the strip, so only the rule's second clause fails.
3. **A bare external cross-reference used as a docstring** (new): record 17, two adjacent tests whose
   whole docstring is `See https://github.com/pydantic/pydantic-core/pull/866` — per-callable
   provenance, nothing to own.
4. **Normalisation collapses a load-bearing token** (new): record 18, two tests asserting `with size
   0` and `with size > 0`, one cluster at **1.000** because `extract::normalize` erased the `>`.
   Unlike the other shapes, the detector reported an identity that does not exist in the source.
   **Fixed in the same session by the owner's decision (§5):** the cluster now scores 0.750. The rest
   of §4 describes the pre-fix detector.

### 4.8 One verdict changed during annotation

Record 12 (`requests` cookie jar helpers) was first read as an FP, like records 2 and 8. The body
showed `utils.add_dict_to_cookiejar` is `return cookiejar_from_dict(cookie_dict, cj)`, a one-line
wrapper, so an owner is nameable and it is TP, recorded as `flipped_during_annotation`. The flip
lowers the FP rate by one.

### 4.9 The artifact and the verification mechanism

* **`corpus/dry_run_classification.json`** — one record per classified finding: run, address, member
  list, weakest similarity, near/exact, class, reason, named fix (TP) or shape (FP), attributes.
* **`corpus/classification.py`** — parses it, refuses anything malformed, and `verify()` grades it
  against the runs on disk: the SHA-256 of each run's bytes, the population re-drawn by
  `sample_clusters`, and every record's similarity, half and member list. Nothing it checks is read
  back out of a field the artifact wrote about itself.
* **`tests/unit/test_classification_artifact.py`** — 15 tests, run by `make test`, including the
  shipped artifact verifying against the shipped runs.

**Exactly two classes:** `classification` is `TP` or `FP` and anything else is rejected by name, so
Decisions #17's third class cannot be opened by writing `intentional` there; `intentional` is allowed
in `attributes`, where it stays in the numerator. A `TP` without a named fix and an `FP` without a
named shape are refused at load time.

**Mutation-proved, both directions:**

| mutation | result |
|---|---|
| delete one record from the committed artifact | `make test` **6 failed, 183 passed** — `test_the_dry_run_artifact_verifies_against_corpus_runs` names the lost address. Restored from a `cp` backup → 189 passed. |
| append one byte to `corpus/runs/requests.json` | `corpus/classification.py` exits **1**: `requests: … hashes d8c6dd0d…, the artifact pins 70fdf84a…`. Restored → exit 0. |

The deletion reddens six tests: two guard the deletion, two the denominator, and two fail because
their fixtures are built from the shipped artifact.

---

## 5. Re-derivation on the fixed detector (2026-07-30, same session)

Still calibration data and a non-blind annotator; §4's disclosures apply. The operator-erasure fix
(§4.7 shape 4) leaves §4 describing a detector that no longer exists. This section is the delta: the
sample re-drawn by the identical rule and diffed against §4's 30 records.

### 5.0 What this was measured on

**Not a released detector:** a working-tree build of `test/anti-fp-gate-holdout` on `e6adfed` with
the fix uncommitted, recorded in the artifact as `v0.4.0 + normalize_comparable (UNCOMMITTED working
tree)` rather than as a tag (AC9). The release type for the change is the owner's decision.

### 5.1 What the fix was

`extract::normalize` served two contracts and only one wanted operators erased. It is now two
functions:

| form | function | read by | operators |
|---|---|---|---|
| counting | `normalize` | `size_words` → `MIN_BLOCK_WORDS`, `TPX001`, `TPX002` | erased, as calibrated |
| comparison | `normalize_comparable` | `narrative` → `TPX003` | `<`, `>`, `=` survive as words |

Over the 457 exact clusters, 138 have members whose raw text differs; `>` is the sole distinguishing
character in **exactly one**, record 18. The characters that fuse the most clusters are `_` (11), `.`
(7) and `` ` `` (4), all erasures the comparison depends on.

A first attempt inside `normalize` moved `OpenHands` `TPX001` **3 → 35** and `langgraph` `TPX002`
**74 → 79**, because surviving operators were counted. After the split, `TPX001`/`TPX002` are
byte-identical on all seven rows and `corpus/units.py --verify` still reproduces **173 volume
findings exactly**.

### 5.2 Corpus delta

| | before | after |
|---|---|---|
| near | 160 | **162** |
| exact | 457 | **456** |
| total | 617 | **618** |

1 cluster appeared, **0** disappeared, 16 changed score, **0** changed membership: 17 of 617 (2.8%).
`requests/tests/test_requests.py:2252` moved **1.000 → 0.750**: off the exact path, which no
threshold reaches, but still emitted and still a false positive. Suppressing it is a
`SIMILARITY_THRESHOLD` decision, and §1.5 measured genuine findings at 0.760, 0.769 and 0.772.

### 5.3 Sample delta — 29 of 30 carried forward unchanged

Re-drawn by the identical rule (`--population exact --per-repo 20 --limit 20`, `--population near
--per-repo 10 --limit 10`).

* **29 carried forward**, each with identical score, members and population: exact 1–17, 19, 20
  and all 10 near.
* **1 dropped: exact 18** (`requests/tests/test_requests.py:2252`), no longer exact.
* **1 new: exact 18**, `requests/tests/test_testserver.py:153-154` / `:164-165` at 1.000, annotated
  **TP**: two adjacent test methods repeat one two-line rationale, the enclosing class is the owner.

### 5.4 The rates, old against new

| population | §4 (before) | §5 (after) | 95% Wilson (after) |
|---|---|---|---|
| **exact** | 0.500 (10/20) | **0.450** (9/20) | 0.258 – 0.658 |
| **near** | 0.200 (2/10) | **0.200** (2/10) | 0.057 – 0.510 |
| **combined** | 0.400 (12/30) | **0.367** (11/30) | 0.219 – 0.545 |

Strict reading: exact **0.750** (15/20, 0.531 – 0.888), near 0.200, combined **0.567** (17/30,
0.392 – 0.726).

Exact moved because the draw lost one FP and gained one TP, not because the FP left the corpus (it is
still there at 0.750, on the near path). At n = 20, 0.500 and 0.450 are indistinguishable.

---

## 6. Review round 1 — the operator rule became contextual (2026-07-30)

Still calibration data, non-blind.

### 6.1 The corpus was the wrong instrument

§5's operator set `['<', '>', '=']` came from a count over the 138 exact clusters whose raw text
differs, but the corpus cannot see this class, so a count over it cannot show a set is sufficient.
Two constructed pairs, both **1.000** on the released binary:

| pair | why it collided |
|---|---|
| `value != 0` ~ `value = 0` | `!` erased, so `!=` folded to `=` |
| `limit > -1` ~ `limit > 1` | `-` erased, so the sign vanished |

§5's reason for excluding `!` was wrong and is withdrawn. The mirror defect: keeping `>`
unconditionally let Markdown quoting rewrite prose; a paragraph and its `> `-quoted copy fell from
**1.000 to 0.778**, 0.028 above the threshold.

### 6.2 The rule

`is_operator_here` decides **per occurrence**, not by membership:

| character | kept when | erased when |
|---|---|---|
| `<`, `=` | always | — |
| `>` | something alphanumeric precedes it on the line | at line start — Markdown quoting, `doctest` prompt |
| `!` | immediately followed by `=` | everywhere else — sentence terminator |
| `-` | followed by a digit **and** not preceded by an alphanumeric | `non-blocking`, `utf-8` — prose hyphen |

Verified after the change: `!=`/`=` **1.000 → 0.773**, `> -1`/`> 1` **1.000 → 0.773**, and the
quoted paragraph **0.778 → 1.000**.

### 6.3 The guard that can express an inequality

`a_malformed_or_unrecognised_construct_leaves_the_narrative_unchanged` asserts
`narrative(text) == normalize_comparable(text)`; both sides move together, so a constant-returning
normaliser passes it (proved by mutation). Two tables now pin both directions,
`these_shapes_must_not_normalise_alike` and `these_shapes_must_normalise_alike`, with a row per clause
in each.

### 6.4 Corpus delta

| | §5 | §6 |
|---|---|---|
| near | 162 | **163** |
| exact | 456 | **456** |
| total | 618 | **619** |

One row moves, `pydantic` 122 → 123. `TPX001`/`TPX002` byte-identical on all seven rows and
`corpus/units.py --verify` still reproduces **173 volume findings exactly**. The drawn 30 are
unchanged, so §5.4's rates stand: exact **0.450** (0.258 – 0.658), near **0.200** (0.057 – 0.510),
combined **0.367** (0.219 – 0.545).

---

## 7. The held-out measurement — the gate (2026-07-30)

**Held-out evidence.** None of the ten repositories tuned anything; the sampling design, the
threshold and the pool query were on `origin` before the first was cloned.

### 7.1 AC7 — the holdout took no part in calibration

None of the ten is a `corpus.lock` repository or shares an owner with one (`openai`, `crewAIInc`,
`langchain-ai`, `All-Hands-AI`, `pydantic`, `psf` are excluded by filter 1). The 150 / 200 word
limits, `SIMILARITY_THRESHOLD` = 0.75 and `SHINGLE_K` = 3 were measured on the six corpus
repositories only (`corpus/REPORT.md`).

### 7.2 AC9 — what it was measured on

Detector commit **`53585f5`**, working tree **clean**, binary
`sha256 7538d48ab97e3c4fa22265440d5247e52c4508d21b5c48a398703d8a8bdaac01`, built from committed
source (`git diff 12f3e9a HEAD -- src/ Cargo.toml` is empty). The artifact pins the commit, which
`verify` requires to resolve here, and the binary hash, checked whenever the binary is present.

### 7.3 The blindness attestation

**Git proves:** the pool query, the ordered pool, the draw rule, the sample size, the annotation
protocol and the threshold **0.40** were pushed to `origin` before any repository was cloned —
amendments 1–3 at `6242f30`, `b7b3d29`, `297661f`/`53585f5`, each ahead of the scan it governs.

**Git cannot prove** that nobody ran the binary on these repositories locally beforehand; that half
is an attestation. Discretion is removed by construction: a pinned query plus mechanical filters,
findings by their own `(path, line)`, and a pass threshold frozen before the data.

### 7.4 The ten runs

| # | repository | SHA | `.py` walked | skipped | near | exact | total |
|---|---|---|---|---|---|---|---|
| 01 | EverMind-AI/Raven | `16bdca7d` | 855 | 0 | 4 | 8 | 12 |
| 02 | GetStream/Vision-Agents | `9f2eba64` | 537 | 0 | 3 | 27 | 30 |
| 03 | Graphify-Labs/graphify | `ecfcd160` | 274 | 0 | 3 | 20 | 23 |
| 04 | HKUDS/DeepTutor | `740ec413` | 1027 | 0 | 3 | 6 | 9 |
| 05 | HKUDS/nanobot | `6a1a45d0` | 617 | 0 | 0 | 3 | 3 |
| 06 | K-Dense-AI/claude-scientific-writer | `43aaecd6` | 184 | 1 | 1 | 31 | 32 |
| 07 | Klavis-AI/klavis | `45c9f7da` | 633 | 0 | 9 | 76 | 85 |
| 08 | MemMachine/MemMachine | `a681abf9` | 475 | 0 | 6 | 24 | 30 |
| 09 | MervinPraison/PraisonAI | `688d76a1` | 4255 | 5 | 53 | 288 | 341 |
| 10 | NVIDIA/skills | `17d96f11` | 330 | 0 | 5 | 16 | 21 |
| | **total** | | | 6 | **87** | **499** | **586** |

Each run's SHA-256 is pinned in `corpus/preregistration.json` and re-checked by `verify`. Raven's run
is byte-identical to the phase-3 run before amendment 2, modulo the directory rename.

### 7.5 The verdict

| population | FP | n | rate | 95% Wilson | ρ=0.10 | ρ=0.20 |
|---|---|---|---|---|---|---|
| exact | 7 | 30 | **0.233** | 0.118 – 0.409 | 0.110 – 0.427 | 0.104 – 0.444 |
| near | 4 | 10 | **0.400** | 0.168 – 0.687 | 0.167 – 0.689 | 0.167 – 0.690 |
| **combined** | **11** | **40** | **0.275** | **0.161 – 0.428** | 0.149 – 0.451 | 0.139 – 0.471 |

**`PASS: FP share 0.275 against the pre-registered threshold 0.400`, exit code 0.**

> Superseded by §10: pooled with round 2, the interval gate is RED.

**Strict reading, a band and not the gate:** exact 14/30 = 0.467, near 4/10 = 0.400, combined
**18/40 = 0.450**. **The strict reading would be RED:** 0.450 > 0.400. The gate is green because the
owner fixed the main reading as primary — a byte-identical summary line counts as a finding when a
canonical owner can be named — on `origin` before any of these repositories was cloned. Seven
clusters separate the readings (E6, E7, E12, E16, E17, E26, E27), each an override or duplicated
helper whose only surviving overlap is its summary line.

### 7.6 Per-repository rates

| repository | FP / n |
|---|---|
| 01-Raven | 0/5 = 0.000 |
| 02-Vision-Agents | 0/4 = 0.000 |
| 03-graphify | **3/4 = 0.750** |
| 04-DeepTutor | 0/4 = 0.000 |
| 05-nanobot | 0/3 = 0.000 |
| 06-claude-scientific-writer | 1/4 = 0.250 |
| 07-klavis | 1/4 = 0.250 |
| 08-MemMachine | 2/4 = 0.500 |
| 09-PraisonAI | 0/4 = 0.000 |
| 10-skills | **4/4 = 1.000** |

Six repositories contribute zero false positives and two contribute seven of the eleven, hence the
design-effect columns. Mean cluster size is 4, not the assumed 10, so `DEFF = 1 + 3ρ`; at ρ = 0.20
the combined interval widens to 0.139 – 0.471.

### 7.7 The false-positive shapes — three not previously named

The templated-summary class that supplied 7 of the dry run's 12 FPs accounts for one here (N6).

1. **SPDX / licence headers** (new) — E10 (**144 members**), E20 (12), N9 (135). Mandatory and
   machine-read per file; removing a copy is wrong. Three of eleven FPs, and the largest by member
   count.
2. **Upstream attribution notices** (new) — E8, N7: "This is adapted from Mem0 (URL)…". Removing a
   copy strips that file's provenance. Unlike §4.7's bare cross-reference, the notice is prose.
3. **A deliberately vendored copy of the repository's own source** (new) — E3, E13, E23, all in
   `graphify/worked/mixed-corpus/raw/`, a worked-example corpus; this one file produces graphify's
   3/4.
4. **Self-contained distributable bundles** (new) — E30, N5: a skill or plugin ships standalone, so
   each bundle carries its own helper.
5. **Templated summary line** (§1.5) — N6 only.

On unseen repositories the dominant false positive is licence and attribution boilerplate, which the
calibration corpus lacked and no threshold can separate, being byte-identical by design. Naming it is
inside this task; fixing it is not.

### 7.8 What this measurement does not claim

**No recall claim.** `tooprolix` does not read `.py` files under hidden directories (proved on a
constructed fixture), which is why `06` presents 184 of its 506 files. Users and the calibration
corpus get the same walk, so `FP / clusters emitted` is unbiased; a claim about missed findings would
not be.

### 7.9 Baseline — derived from the labels, after them

`baseline_from` returns the addresses classified `FP` in the classified artifact, so it cannot exist
before the labels: **11 entries**, matching the numerator. The order Decisions #17 requires is
enforced by the code: the unsuppressed runs saved and hashed, every drawn finding classified, then
the baseline derived.

---

## 8. Review round 2 — the mechanism that binds the number (2026-07-30)

§7's 0.275 is unchanged against the same ten runs. This round repaired the machinery that ties that
number to the committed runs, and one recall regression in shipping code.

### 8.1 F1 — the pre-registered hash was pinned and never read

`preregistration.json` pinned each run's SHA-256, but `RunExpectation` never loaded the field, and
`verify` compared the file on disk against `artifact.runs[].sha256`, a field of the artifact being
graded:

```
preregistration pin (external, authoritative): 35018b62c4a200a6
file on disk now hashes                      : 93a1f55e7f1439b8
-> PASS: FP share 0.275 ... exit 0            (FORGED RUN ACCEPTED)
```

The pre-registered pin is now the authority, and the artifact's echo of it must agree. Both halves
are mutation-proved.

### 8.2 F2 — the child key was hardened and the container left open

Round 1 made a missing `weakest` fatal but left the document unvalidated: renaming top-level
`findings` to `findings_v2` in one run dropped the population from 586 to 501 (07-klavis vanished)
with no error. `validate_run` now checks `schema_version`, `complete`, `skipped`, `excluded` and
`findings` for presence and type, and refuses unknown top-level keys.

### 8.3 F4 — a recall regression this task introduced, now fixed

`<` and `=` were kept unconditionally, so a reST or Markdown heading underline became content tokens
and destroyed the match beside it:

| underline | before | after |
|---|---|---|
| `# =====` | **`All checks passed!`** — genuine match killed | **1.0000** |
| `# <<<<<` | `All checks passed!` | **1.0000** |
| `# -----` | 1.0000 | 1.0000 |

The fix: **a line with no alphanumeric character carries no operators**. `size = 0` keeps its `=`; a
divider keeps nothing. All ten holdout repositories and the full corpus were re-run after the fix:

| | before | after | changed |
|---|---|---|---|
| holdout `TPX003` clusters | 586 | **586** | **0** |
| holdout run files byte-identical | — | **10 / 10** | — |
| corpus run files byte-identical | — | **7 / 7** | — |
| corpus totals | 619 (163 near / 456 exact) | unchanged | **0** |
| `units.py --verify` | 173 | **173** | — |

Zero clusters moved, so §7 still describes the shipped binary. `TestTheHoldoutPopulationIsPinned`
pins the per-repository near/exact split of all ten runs and the 586 total.

### 8.4 F5 — the gate's own numbers were asserted by nothing

Every artifact test targeted the dry run: relabelling one holdout row moved the gate from 0.275 to
0.300 with `make test` green. Now pinned: the 40 rows, the 30 / 10 split, the 29 / 11 classes, the
three published rates, the gate passing against 0.400, the baseline's 11 entries, and the strict
reading at **18 / 40 = 0.450**, above the threshold. Mutation-proved by relabelling E6: five named
tests redden.

---

## 9. Re-pinned to `v0.5.8` (2026-12-01)

#72 (blank-line gluing) changed eight clusters, all outside the drawn 30, so the draw and the rates
are unchanged. Runs were regenerated at `v0.5.8` (`3da8845`); `binary_sha256` is the executable in
the PyPI `macosx_11_0_arm64` wheel. Corpus: near 163, exact 456 -> 459, total 619 -> 622.

| run | change | cluster | weakest |
|---|---|---|---|
| OpenHands | new | `enterprise/tests/unit/server/routes/test_jira_dc_integration_routes.py:692-695` | 1.000 |
| langgraph | new | `libs/langgraph/tests/test_pregel.py:7672-7674` | 1.000 |
| langgraph | new | `libs/sdk-py/langgraph_sdk/_async/stream.py:1661-1663` | 1.000 |
| langgraph | gone | `libs/sdk-py/langgraph_sdk/_async/stream.py:70-71` | 1.000 |
| pydantic | new | `tests/mypy/outputs/mypy-plugin-strict_ini/plugin_fail.py:107-109` | 1.000 |
| pydantic | new | `tests/mypy/outputs/mypy-plugin-strict_ini/plugin_fail.py:140-142` | 1.000 |
| pydantic | gone | `pydantic/mypy.py:815-816` | 1.000 |
| openai-agents-python | rescored | `src/agents/usage.py:174-177` | 0.881 -> 0.771 |

The changed clusters are not labelled: the protocol labels the draw, not the population.

## 10. Round 2 and the pooled interval gate — RED (2026-12-05)

Pre-registered as `PREREGISTRATION.md` §8 (amendment 4, `a93d79b`). Both rounds on `ece8549`, binary
sha256 `7fb3d70f…`. Runs, artifacts and the pooled check are at `dd5430d` in `refs/pull/93/head` (the PR head reverts
them); at `dd5430d`,
`uv run python3 corpus/classification.py --artifact corpus/holdout2_classification.json --runs
corpus/holdout2_runs --profile holdout2` prints the RED line below.

### 10.1 Round 1 re-pinned

At `ece8549` the walk counts are identical and 37 of 40 drawn clusters are unchanged. N8 (TP) and N9
(FP) left the draw; fresh verdicts: N11 TP, E31 FP, N12 FP (below). Still **11/40 = 0.275**, strict
18/40. The committed round-1 runs stay at `32dfb82`, so §7 and its tests describe what is on disk.

### 10.2 Round 2 runs

| # | repository | `.py` walked | skipped | near | exact |
|---|---|---|---|---|---|
| 11 | NousResearch/hermes-agent | 3658 | 0 | 64 | 141 |
| 12 | Ontos-AI/knowhere | 624 | 0 | 2 | 0 |
| 13 | Project-N-E-K-O/N.E.K.O | 2526 | 0 | 13 | 66 |
| 14 | SolaceLabs/solace-agent-mesh | 973 | 0 | 14 | 35 |
| 15 | ag-ui-protocol/ag-ui | 441 | 0 | 12 | 33 |
| 16 | agentscope-ai/ReMe | 271 | 0 | 2 | 7 |
| 17 | agentuniverse-ai/agentUniverse | 1758 | 1 | 27 | 214 |
| 18 | agno-agi/agno | 4295 | 0 | 186 | 584 |
| 19 | airweave-ai/airweave | 1522 | 0 | 10 | 38 |
| 20 | browser-use/browser-use | 370 | 0 | 1 | 20 |

`knowhere` has no exact cluster, so the 30 exact come from nine repositories.

### 10.3 The verdict

Codex labelled the 40 blind and agreed on 34; all six disagreements were Claude FP / codex TP. The
owner took codex's reading on E9 and N2 and kept FP on E1, E22, N5, N8.

| population | round 2 | pooled 80 | 95% Wilson (pooled) | ρ=0.10 | ρ=0.20 |
|---|---|---|---|---|---|
| exact | 13/30 = 0.433 | 20/60 = 0.333 | 0.227 – 0.459 | 0.218 – 0.473 | 0.210 – 0.485 |
| near | 5/10 = 0.500 | 9/20 = 0.450 | 0.258 – 0.658 | 0.258 – 0.658 | 0.257 – 0.659 |
| **all** | **18/40 = 0.450** | **29/80 = 0.362** | **0.266 – 0.472** | 0.254 – 0.487 | 0.244 – 0.501 |

**`RED: 95% Wilson upper bound 0.472 of FP share 0.362 against the pre-registered threshold 0.400`,
exit code 1.** Red under codex's reading too: 25/80, upper bound 0.421. Strict: round 2 24/40, pooled
42/80 = 0.525.

FP shapes in round 2: per-file boilerplate (licence, author header, `alembic init` template) 8;
self-contained examples 7; templated summary 2; a per-site guard that already cites its owner 1.
`PREREGISTRATION.md` §5.4 applies: threshold, constants and labels stay. The cheapest lever is boilerplate (8 of 18 here,
4 of 11 in round 1); fixing it is a separate change measured on a fresh round.

### 10.4 Verdicts

Round 1, fresh:

| tag | location | weakest | main | strict |
|---|---|---|---|---|
| N11 | `09-PraisonAI/examples/python/general/memory_example.py:22` | 0.941 | TP | TP |
| E31 | `10-skills/skills/earth2studio-create-datasource/evals/targets/eval_4_target.py:156` | 1.000 | FP | FP |
| N12 | `10-skills/skills/accelerated-computing-cudf/evals/files/cudf-apply-udf/code/generate_data.py:1` | 0.789 | FP | FP |

Round 2 (exact clusters all score 1.000; `(owner)` marks a settled disagreement):

| tag | repo | location | main | strict | codex | fix or FP shape |
|---|---|---|---|---|---|---|
| E1 | hermes-agent | `acp_adapter/entry.py:16` | FP (owner) | FP | TP | per-site guard, already cites its owner |
| E2 | hermes-agent | `acp_adapter/entry.py:21` | TP | TP | TP | `hermes_bootstrap.py` owns the fallback rationale |
| E3 | hermes-agent | `acp_adapter/server.py:1912` | TP | TP | TP | `maybe_auto_title` owns the validator note |
| E4 | hermes-agent | `acp_adapter/server.py:2263` | TP | TP | TP | `estimate_request_tokens_rough` owns the note |
| E5 | N.E.K.O | `app/agent_server/api_runtime.py:1111` | TP | TP | TP | one delivery-mode helper states the rule |
| E6 | N.E.K.O | `app/main_server/web_app.py:202` | TP | FP | TP | one shared health route |
| E7 | N.E.K.O | `config/prompts/prompts_icebreaker.py:2` | FP | FP | FP | licence header |
| E8 | N.E.K.O | `launcher_core/runtime.py:1430` | TP | TP | TP | one uvicorn server helper |
| E9 | solace-agent-mesh | `cli/commands/task_cmd/sse_client.py:50` | TP (owner) | FP | TP | `SSEClient.subscribe` owns the summary |
| E10 | solace-agent-mesh | `src/solace_agent_mesh/agent/adk/alembic/env.py:6` | FP | FP | FP | `alembic init` template |
| E11 | solace-agent-mesh | `src/solace_agent_mesh/agent/adk/alembic/env.py:10` | FP | FP | FP | `alembic init` template |
| E12 | solace-agent-mesh | `src/solace_agent_mesh/agent/adk/alembic/env.py:16` | FP | FP | FP | `alembic init` template |
| E13 | ag-ui | `integrations/adk-middleware/python/examples/server/api/a2ui_fixed_schema.py:73` | FP | FP | FP | example; docstring is the LLM tool description |
| E14 | ag-ui | `integrations/adk-middleware/python/examples/server/api/a2ui_fixed_schema.py:93` | FP | FP | FP | example; docstring is the LLM tool description |
| E15 | ag-ui | `integrations/adk-middleware/python/examples/server/api/agentic_generative_ui.py:53` | FP | FP | FP | example; docstring is the LLM tool description |
| E16 | ReMe | `benchmark/beam/run.py:64` | TP | FP | TP | shared `setup_logging` |
| E17 | ReMe | `benchmark/beam/run.py:103` | TP | TP | TP | shared worker-logging helper |
| E18 | ReMe | `reme/steps/benchmark/beam/auto_memory.py:12` | TP | TP | TP | shared `_parse_iso_seconds` |
| E19 | agentUniverse | `agentuniverse/__init__.py:4` | FP | FP | FP | author/timestamp header |
| E20 | agentUniverse | `agentuniverse/agent/__init__.py:4` | FP | FP | FP | author/timestamp header |
| E21 | agentUniverse | `agentuniverse/agent/action/knowledge/__init__.py:4` | FP | FP | FP | author/timestamp header |
| E22 | agno | `cookbook/00_quickstart/agent_search_over_knowledge.py:44` | FP (owner) | FP | TP | self-contained cookbook recipe |
| E23 | agno | `cookbook/01_demo/agents/git_wiki.py:72` | TP | TP | TP | the demo's `run.py` owns the rationale |
| E24 | agno | `cookbook/02_agents/05_state_and_session/session_state_basic.py:23` | FP | FP | FP | section banner in a cookbook recipe |
| E25 | airweave | `backend/airweave/adapters/event_bus/in_memory.py:37` | TP | FP | TP | inherit from the `EventBus` protocol |
| E26 | airweave | `backend/airweave/adapters/pubsub/redis.py:38` | TP | FP | TP | inherit from the `PubSub` protocol |
| E27 | airweave | `backend/airweave/api/conftest.py:57` | TP | TP | TP | one shared fixture |
| E28 | browser-use | `browser_use/actor/element.py:461` | TP | TP | TP | one character-typing helper |
| E29 | browser-use | `browser_use/actor/element.py:833` | TP | FP | TP | one `_get_char_modifiers_and_vk` |
| E30 | browser-use | `browser_use/actor/element.py:868` | TP | TP | TP | one `_get_char_modifiers_and_vk` |

| tag | repo | location | weakest | main | strict | codex | fix or FP shape |
|---|---|---|---|---|---|---|---|
| N1 | hermes-agent | `agent/agent_init.py:1006` | 0.892 | TP | TP | TP | one ANTHROPIC_TOKEN fallback helper |
| N2 | knowhere | `packages/shared-python/shared/core/exceptions/domain_exceptions.py:872` | 0.750 | TP (owner) | TP | TP | `KnowhereException` owns the 5xx default |
| N3 | N.E.K.O | `app/__init__.py:2` | 0.750 | FP | FP | FP | licence header |
| N4 | solace-agent-mesh | `src/solace_agent_mesh/agent/adk/services.py:373` | 0.886 | TP | TP | TP | a wrapper base owns `__getattr__` |
| N5 | ag-ui | `integrations/adk-middleware/python/examples/server/api/a2ui_fixed_schema.py:38` | 0.848 | FP (owner) | FP | TP | self-contained integration example |
| N6 | ReMe | `reme/steps/benchmark/beam/agentic_answer.py:9` | 0.780 | TP | TP | TP | `BaseAgenticAnswerStep` owns the mechanism |
| N7 | agentUniverse | `agentuniverse/agent/action/knowledge/embedding/azureopenai_embedding.py:39` | 0.917 | FP | FP | FP | templated summary |
| N8 | agno | `cookbook/02_agents/05_state_and_session/search_session_history.py:1` | 0.774 | FP (owner) | FP | TP | self-contained cookbook recipe |
| N9 | airweave | `backend/airweave/api/v1/endpoints/admin.py:939` | 0.750 | FP | FP | FP | templated summary |
| N10 | browser-use | `browser_use/llm/tests/test_anthropic_cache.py:290` | 0.750 | TP | TP | TP | one cache_control counting helper |

## 11. Module headers leave TPX003 (2026-12-05)

A comment block that ends before a module's first statement, or sits in a file with none, is no
longer compared by TPX003; volume still counts it. Measured on the shipped detector before and
after:

| | before | after |
|---|---|---|
| labelled holdout clusters (80) | 29 FP / 51 TP | 9 FP gone, 0 TP gone, the other 71 unchanged |
| holdout population | 2052 clusters, 7293 locations | 1906 clusters, 5542 locations |
| calibration TPX001 / TPX002 | as pinned | unchanged on all 7 runs |
| calibration TPX003 | OpenHands 65, openai-agents-python 72 | 63, 70 (deprecation banners, a mypy directive, an MIT header; none labelled) |
| 20 holdout repos, wall time | 7.60 s | 7.62 s |

Post-hoc on the same 80 this is 20/71 = 0.282, upper bound 0.395. That is not a gate result: §5.4
holds, and only a fresh pre-registered round can grade the rule. Known residue: an author stamp that
follows code still clusters (one agentUniverse pair).

## 12. Round 4 after #98–#100 — RED (2026-12-06)

Pre-registered as `PREREGISTRATION.md` §9 (amendment 5, `d3382cd`) before any of the twenty was
cloned. Detector `354a7c9`, which `v0.5.12` ships, binary sha256 `29e6f5b7…`; baseline `01f6b3f`,
`05e96279…`. The `holdout4` profile pins every run; the runs are not committed. The artifact is at
`ad1223d` in `refs/pull/101/head` (the PR head reverts it); with the runs regenerated from the
pinned checkouts, `uv run python3 corpus/classification.py --artifact
corpus/holdout4_classification.json --runs <runs> --profile holdout4` prints the RED line below.

### 12.1 Runs

Near and exact are the gated detector's clusters; baseline and removed are §9.7's.

| # | repository | `.py` walked | skipped | near | exact | baseline | removed |
|---|---|---|---|---|---|---|---|
| 01 | Alpha-Dojo/DojoAgents | 693 | 0 | 0 | 0 | 0 | 0 |
| 02 | ApodexAI/FrontierAgent | 573 | 0 | 3 | 7 | 10 | 0 |
| 03 | HarnessRouter/harnessrouter | 574 | 0 | 7 | 20 | 27 | 0 |
| 04 | Human-Agent-Society/reef | 1432 | 0 | 1 | 3 | 27 | 23 |
| 05 | LeoYeAI/agent-master-skills | 4447 | 2 | 14 | 104 | 1440 | 1322 |
| 06 | Leonxlnx/earshot | 254 | 0 | 0 | 2 | 3 | 1 |
| 07 | OpenByteInc/QuantDinger | 1753 | 0 | 2 | 18 | 27 | 7 |
| 08 | Osmantic/ODS | 1426 | 0 | 4 | 23 | 27 | 0 |
| 09 | TencentCloud/Octop | 1460 | 0 | 0 | 0 | 0 | 0 |
| 10 | davila7/claude-code-templates | 914 | 2 | 2 | 186 | 315 | 127 |
| 11 | deepset-ai/haystack | 580 | 0 | 43 | 125 | 168 | 0 |
| 12 | doobidoo/mcp-memory-service | 1052 | 0 | 12 | 29 | 41 | 0 |
| 13 | earthtojake/text-to-cad | 1312 | 0 | 13 | 92 | 105 | 0 |
| 14 | future-agi/future-agi | 6534 | 0 | 56 | 250 | 321 | 15 |
| 15 | hummingbot/hummingbot | 1671 | 0 | 43 | 368 | 416 | 5 |
| 16 | kirodotdev/KiroCrew | 15367 | 0 | 559 | 1255 | 1815 | 1 |
| 17 | loopx-project/loopx | 4238 | 0 | 5 | 23 | 28 | 0 |
| 18 | moorcheh-ai/memanto | 421 | 0 | 1 | 43 | 55 | 11 |
| 19 | pipeshub-ai/pipeshub-ai | 12142 | 0 | 548 | 1025 | 1574 | 1 |
| 20 | reacher-z/Awesome-REA | 319 | 0 | 0 | 0 | 0 | 0 |

01, 09 and 20 have no `TPX003` cluster. `TPX001` and `TPX002` are identical under both detectors on
all twenty.

### 12.2 The verdict

Four Claude subagents labelled the 160 records of §9.4 and §9.7 in shuffled order, then codex
re-labelled them blind; they agreed on 136 under the main reading. The owner settled the 24 rule by
rule: a reading applies as written, and a case it does not name falls to §4 and the precedents of
rounds 1–3. Fifteen took codex's reading and nine Claude's; R4-86 differed only in strict and took
codex's.

| population | FP / n | rate | 95% Wilson | ρ=0.10 | ρ=0.20 |
|---|---|---|---|---|---|
| exact | 33/90 | 0.367 | 0.274 – 0.470 | 0.259 – 0.490 | 0.245 – 0.507 |
| near | 19/30 | 0.633 | 0.455 – 0.781 | 0.448 – 0.786 | 0.441 – 0.791 |
| **all** | **52/120** | **0.433** | **0.348 – 0.523** | 0.327 – 0.546 | 0.310 – 0.565 |

`DEFF = 1 + (m − 1)ρ`, with `m` the row's records per repository (120 over 17 for all).

**`RED: 95% Wilson upper bound 0.523 of FP share 0.433 against the pre-registered threshold 0.400
(52 FP / 120 clusters)`, exit code 1.** Red under every reading: strict 63/120, codex 53/120,
Claude 67/120. Two repositories carry 15 of the 52: claude-code-templates 8/8, KiroCrew 7/7.

FP shapes: a note that already cites its owner 13, vendored code 8, generated code 7, side-by-side
public API 6, templated summary 5, a copy shipped in a separate bundle or image 5, a self-contained
example 4, other 4. Twenty-four are the kinds #99 and #100 skip, in places their rules do not name.
§5.4 applies: threshold, constants and labels stay, and round 4 joins rounds 1–3 as development
data. The owner moved `TPX003` to preview until a fresh pre-registered round passes;
the README reports the red gate.

### 12.3 What #98–#100 removed (§9.7)

On the same checkouts the baseline emits 6399 clusters and the gated detector 4886: 1513 removed,
none changed, 1322 of them in agent-master-skills. All 40 drawn removed clusters (35 exact, 5 near,
ten repositories) are FP under every reading and by both annotators: 95% Wilson 0.912 – 1.000.
Shapes: self-contained example 11, a copy between bundles 11, commented-out code 11, parameter
declarations 5, vendored code 1, a note that already cites its owner 1.

| | baseline `01f6b3f` | `354a7c9` |
|---|---|---|
| clusters | 6399 | 4886 |
| FP share | 0.567, estimated by §9.7 | 0.433 |
| FP clusters, estimated | ≈ 3630 | ≈ 2117 |
| TP clusters, estimated | ≈ 2769 | ≈ 2769 |

The three changes removed false positives and no sampled finding; the gate stays red.

### 12.4 Verdicts

`(owner)` marks a settled disagreement; reasons and fixes are in the artifact. Gate, 90 exact then
30 near:

| tag | location | pop | main | strict | Claude | codex | FP shape |
|---|---|---|---|---|---|---|---|
| R4-132 | `02-FrontierAgent/apodex/task_runner.py:313` | exact | TP | TP | TP | TP |  |
| R4-71 | `02-FrontierAgent/benchmarks/frontier_search_bench/eval/verifiable/scorers/query_06/auto_scorer.py:724` | exact | TP | TP | TP | TP |  |
| R4-91 | `02-FrontierAgent/benchmarks/frontier_search_bench/eval/verifiable/scorers/query_08/auto_scorer.py:286` | exact | TP | FP | TP | TP |  |
| R4-90 | `02-FrontierAgent/benchmarks/frontier_search_bench/eval/verifiable/scorers/query_28/auto_scorer.py:972` | exact | FP | FP | FP | FP | per-site-note-cites-owner |
| R4-6 | `02-FrontierAgent/workflows/agent_team/nodes/main_agent.py:167` | exact | FP | FP | FP | FP | per-site-note-cites-owner |
| R4-152 | `02-FrontierAgent/workflows/agent_team/profile.py:362` | exact | TP | TP | TP | TP |  |
| R4-22 | `03-harnessrouter/gateway/app.py:14158` | exact | TP (owner) | TP | TP | FP |  |
| R4-103 | `03-harnessrouter/gateway/app.py:26201` | exact | TP | TP | TP | TP |  |
| R4-86 | `03-harnessrouter/gateway/app.py:5112` | exact | TP (owner) | TP | TP | TP |  |
| R4-76 | `03-harnessrouter/gateway/app.py:5145` | exact | TP | TP | TP | TP |  |
| R4-106 | `03-harnessrouter/gateway/app.py:5161` | exact | TP | TP | TP | TP |  |
| R4-109 | `03-harnessrouter/gateway/app.py:5185` | exact | TP | TP | TP | TP |  |
| R4-79 | `04-reef/reef/storage/sql/coordination/store.py:382` | exact | TP | TP | TP | TP |  |
| R4-98 | `04-reef/reef/train/slime_backend/objectives/__init__.py:31` | exact | FP | FP | FP | FP | per-site-note-cites-owner |
| R4-77 | `04-reef/tests/slime_backend/test_slime_objectives.py:184` | exact | TP (owner) | TP | FP | TP |  |
| R4-149 | `05-agent-master-skills/skills/1688-product-search/scripts/auth.py:60` | exact | TP | TP | TP | TP |  |
| R4-30 | `05-agent-master-skills/skills/agi-farm/auto-dispatch.py:2` | exact | TP | TP | TP | TP |  |
| R4-159 | `05-agent-master-skills/skills/anima-aios/anima_doctor.py:46` | exact | TP | FP | TP | TP |  |
| R4-75 | `05-agent-master-skills/skills/anima-aios/anima_doctor.py:58` | exact | TP | FP | TP | TP |  |
| R4-137 | `05-agent-master-skills/skills/anima-aios/anima_doctor.py:89` | exact | TP | FP | TP | TP |  |
| R4-8 | `05-agent-master-skills/skills/anima-aios/core/exp_tracker.py:89` | exact | FP | FP | FP | FP | templated-summary |
| R4-61 | `06-earshot/earshot/forge/tone.py:192` | exact | FP | FP | FP | FP | vendored |
| R4-92 | `06-earshot/earshot/forge/tone.py:197` | exact | FP | FP | FP | FP | vendored |
| R4-117 | `07-QuantDinger/backend_api_python/app/services/live_trading/binance.py:112` | exact | TP | TP | TP | TP |  |
| R4-55 | `07-QuantDinger/backend_api_python/app/services/live_trading/binance.py:75` | exact | TP | TP | TP | TP |  |
| R4-49 | `07-QuantDinger/backend_api_python/app/services/live_trading/binance.py:91` | exact | TP | TP | TP | TP |  |
| R4-17 | `07-QuantDinger/backend_api_python/app/services/live_trading/bitget.py:1` | exact | TP (owner) | TP | FP | TP |  |
| R4-46 | `07-QuantDinger/backend_api_python/app/services/live_trading/bitget.py:81` | exact | TP (owner) | TP | FP | TP |  |
| R4-26 | `07-QuantDinger/backend_api_python/app/services/live_trading/bitget.py:86` | exact | TP (owner) | TP | FP | TP |  |
| R4-68 | `08-ODS/ods/bin/ods-host-agent.py:23335` | exact | TP | TP | TP | TP |  |
| R4-65 | `08-ODS/ods/bin/pixel_provider/store.py:58` | exact | TP | TP | TP | TP |  |
| R4-60 | `08-ODS/ods/bin/portal_identity_contract.py:1` | exact | FP | FP | FP | FP | bundle-copy |
| R4-1 | `08-ODS/ods/extensions/services/dashboard-api/pixel_image_admission.py:45` | exact | TP (owner) | TP | FP | TP |  |
| R4-41 | `08-ODS/ods/extensions/services/dashboard-api/tests/test_host_agent.py:23` | exact | TP | TP | TP | TP |  |
| R4-135 | `08-ODS/ods/extensions/services/dashboard-api/tests/test_lemonade_removal_guard.py:41` | exact | FP (owner) | FP | FP | TP | per-site-table-note |
| R4-85 | `10-claude-code-templates/cli-tool/components/skills/ai-research/loki-mode/benchmarks/results/2026-01-05-00-49-17/humaneval-solutions/0.py:5` | exact | FP | FP | FP | FP | generated |
| R4-3 | `10-claude-code-templates/cli-tool/components/skills/ai-research/loki-mode/benchmarks/results/2026-01-05-00-49-17/humaneval-solutions/1.py:5` | exact | FP | FP | FP | FP | generated |
| R4-115 | `10-claude-code-templates/cli-tool/components/skills/ai-research/loki-mode/benchmarks/results/2026-01-05-00-49-17/humaneval-solutions/10.py:7` | exact | FP | FP | FP | FP | generated |
| R4-145 | `10-claude-code-templates/cli-tool/components/skills/ai-research/loki-mode/benchmarks/results/2026-01-05-00-49-17/humaneval-solutions/100.py:2` | exact | FP | FP | FP | FP | generated |
| R4-62 | `10-claude-code-templates/cli-tool/components/skills/ai-research/loki-mode/benchmarks/results/2026-01-05-00-49-17/humaneval-solutions/101.py:2` | exact | FP | FP | FP | FP | generated |
| R4-31 | `10-claude-code-templates/cli-tool/components/skills/ai-research/loki-mode/benchmarks/results/2026-01-05-00-49-17/humaneval-solutions/102.py:2` | exact | FP | FP | FP | FP | generated |
| R4-81 | `11-haystack/e2e/conftest.py:26` | exact | TP (owner) | TP | TP | FP |  |
| R4-47 | `11-haystack/haystack/components/agents/agent.py:1115` | exact | TP | TP | TP | TP |  |
| R4-78 | `11-haystack/haystack/components/agents/agent.py:1151` | exact | TP | TP | TP | TP |  |
| R4-138 | `11-haystack/haystack/components/agents/agent.py:714` | exact | TP (owner) | FP | FP | TP |  |
| R4-9 | `11-haystack/haystack/components/agents/agent.py:996` | exact | TP (owner) | TP | FP | TP |  |
| R4-12 | `11-haystack/haystack/components/agents/tool_calling.py:578` | exact | TP | TP | TP | TP |  |
| R4-128 | `12-mcp-memory-service/src/mcp_memory_service/cli/lifecycle.py:1044` | exact | TP | TP | TP | TP |  |
| R4-64 | `12-mcp-memory-service/src/mcp_memory_service/mcp_server.py:126` | exact | TP | FP | TP | TP |  |
| R4-36 | `12-mcp-memory-service/src/mcp_memory_service/mcp_server.py:154` | exact | TP | FP | TP | TP |  |
| R4-93 | `12-mcp-memory-service/src/mcp_memory_service/mcp_server.py:28` | exact | FP | FP | FP | FP | per-site-note-cites-owner |
| R4-95 | `12-mcp-memory-service/src/mcp_memory_service/server/handlers/documents.py:74` | exact | TP (owner) | TP | FP | TP |  |
| R4-140 | `12-mcp-memory-service/src/mcp_memory_service/storage/base.py:1076` | exact | FP (owner) | FP | FP | TP | side-by-side-api |
| R4-15 | `13-text-to-cad/models/assemblies/src/mechanical_iris_aperture/mechanical_iris_aperture.py:16` | exact | TP (owner) | TP | TP | FP |  |
| R4-99 | `13-text-to-cad/models/f14d/src/lib/context.py:50` | exact | FP | FP | FP | FP | bundle-copy |
| R4-43 | `13-text-to-cad/models/hypercar/src/lib/details.py:52` | exact | TP | TP | TP | TP |  |
| R4-94 | `13-text-to-cad/models/juno/src/lib/juno_lib.py:81` | exact | FP | FP | FP | FP | bundle-copy |
| R4-24 | `13-text-to-cad/models/moonwatch/src/lib/mvt_base.py:533` | exact | TP | FP | TP | TP |  |
| R4-129 | `13-text-to-cad/models/radial/src/lib/castings.py:59` | exact | FP | FP | FP | FP | bundle-copy |
| R4-80 | `14-future-agi/deploy/standalone/bin/bootstrap.py:669` | exact | TP (owner) | TP | FP | TP |  |
| R4-96 | `14-future-agi/deploy/tests/test_image_size_budget.py:15` | exact | TP (owner) | TP | FP | TP |  |
| R4-107 | `14-future-agi/futureagi/accounts/aws_marketplace_utils.py:38` | exact | TP | TP | TP | TP |  |
| R4-153 | `14-future-agi/futureagi/accounts/models/organization_membership.py:75` | exact | FP | FP | FP | FP | side-by-side-api |
| R4-27 | `14-future-agi/futureagi/accounts/models/user.py:380` | exact | TP | TP | TP | TP |  |
| R4-23 | `14-future-agi/futureagi/accounts/tests/test_comprehensive_login_rbac_e2e.py:130` | exact | TP | TP | TP | TP |  |
| R4-123 | `15-hummingbot/controllers/directional_trading/ai_livestream.py:61` | exact | TP | TP | TP | TP |  |
| R4-28 | `15-hummingbot/controllers/generic/grid_strike.py:16` | exact | FP (owner) | FP | FP | TP | templated-summary |
| R4-111 | `15-hummingbot/hummingbot/client/command/gateway_api_manager.py:133` | exact | TP (owner) | FP | TP | FP |  |
| R4-136 | `15-hummingbot/hummingbot/client/ui/interface_utils.py:38` | exact | TP | FP | TP | TP |  |
| R4-158 | `15-hummingbot/hummingbot/connector/client_order_tracker.py:46` | exact | TP | TP | TP | TP |  |
| R4-105 | `16-KiroCrew/evals/tasks/cases/medium/L1-ledger-eur/base/ledger/report.py:1` | exact | FP | FP | FP | FP | vendored |
| R4-18 | `16-KiroCrew/evals/tasks/cases/medium/L1-ledger-eur/base/ledger/tax.py:19` | exact | FP | FP | FP | FP | vendored |
| R4-88 | `16-KiroCrew/evals/tasks/cases/medium/M1-ics-feed/base/ics_feed.py:1` | exact | FP | FP | FP | FP | vendored |
| R4-2 | `16-KiroCrew/evals/tasks/cases/medium/M1-ics-feed/base/ics_feed.py:36` | exact | FP | FP | FP | FP | vendored |
| R4-67 | `16-KiroCrew/evals/tasks/cases/medium/M1-ics-feed/base/ics_feed.py:55` | exact | FP | FP | FP | FP | vendored |
| R4-126 | `17-loopx/benchmark/swe-marathon/agents/codex_goal_agent.py:1` | exact | FP | FP | FP | FP | per-site-note-cites-owner |
| R4-29 | `17-loopx/loopx/authority.py:30` | exact | FP | FP | FP | FP | per-site-note-cites-owner |
| R4-44 | `17-loopx/loopx/capabilities/content_ops/cli.py:77` | exact | TP | TP | TP | TP |  |
| R4-150 | `17-loopx/loopx/capabilities/machine_configuration/cli.py:279` | exact | TP | TP | TP | TP |  |
| R4-142 | `17-loopx/loopx/cli_commands/explore.py:763` | exact | TP | TP | TP | TP |  |
| R4-157 | `18-memanto/examples/langgraph-memanto/memanto_base_store/memanto_store.py:162` | exact | FP | FP | FP | FP | self-contained-example |
| R4-146 | `18-memanto/examples/langgraph-memanto/memanto_base_store/memanto_store.py:205` | exact | FP | FP | FP | FP | self-contained-example |
| R4-10 | `18-memanto/examples/langgraph-memanto/memanto_base_store/memanto_store.py:98` | exact | FP | FP | FP | FP | self-contained-example |
| R4-32 | `18-memanto/memanto/app/services/agent_service.py:55` | exact | TP | TP | TP | TP |  |
| R4-45 | `18-memanto/memanto/app/services/agent_service.py:70` | exact | TP (owner) | FP | FP | TP |  |
| R4-110 | `19-pipeshub-ai/backend/db/tests/test_kv_access_map.py:198` | exact | FP | FP | FP | FP | per-site-note-cites-owner |
| R4-37 | `19-pipeshub-ai/backend/db/versions/kg/0007_queue_release.py:19` | exact | TP (owner) | TP | FP | TP |  |
| R4-51 | `19-pipeshub-ai/backend/python/app/agent_loop_lib/agent/__init__.py:16` | exact | TP | TP | TP | TP |  |
| R4-101 | `19-pipeshub-ai/backend/python/app/agent_loop_lib/hooks/middleware/builtin/retry.py:29` | exact | FP (owner) | FP | FP | TP | per-site-note-cites-owner |
| R4-155 | `19-pipeshub-ai/backend/python/app/agent_loop_lib/sandbox/coding/docker.py:1904` | exact | TP (owner) | TP | TP | FP |  |
| R4-133 | `02-FrontierAgent/apodex/task_runner.py:364` | near | TP | TP | TP | TP |  |
| R4-114 | `02-FrontierAgent/workflows/agent_team/nodes/main_agent.py:463` | near | TP | TP | TP | TP |  |
| R4-70 | `03-harnessrouter/gateway/app.py:29236` | near | TP | TP | TP | TP |  |
| R4-63 | `03-harnessrouter/gateway/app.py:4946` | near | TP | TP | TP | TP |  |
| R4-113 | `04-reef/reef/samples/generated_tasks/generator.py:175` | near | FP | FP | FP | FP | self-contained-example |
| R4-102 | `05-agent-master-skills/skills/anima-aios/core/level_system.py:66` | near | TP | TP | TP | TP |  |
| R4-119 | `05-agent-master-skills/skills/anti-seo-researcher/scripts/brand_scorer.py:61` | near | TP | TP | TP | TP |  |
| R4-73 | `07-QuantDinger/backend_api_python/app/data_sources/cn_stock.py:1` | near | FP | FP | FP | FP | side-by-side-api |
| R4-21 | `07-QuantDinger/library/indicators/162_quantdinger_auto_structure_fibonacci.py:13` | near | FP | FP | FP | FP | param-declarations |
| R4-154 | `08-ODS/ods/bin/ods-host-agent.py:9228` | near | TP (owner) | TP | FP | TP |  |
| R4-16 | `08-ODS/ods/extensions/services/token-spy/db.py:414` | near | FP | FP | FP | FP | side-by-side-api |
| R4-141 | `10-claude-code-templates/cli-tool/components/skills/enterprise-communication/capa-officer/scripts/example.py:2` | near | FP | FP | FP | FP | generated |
| R4-58 | `10-claude-code-templates/cli-tool/components/skills/scientific/pytorch-lightning/scripts/template_datamodule.py:174` | near | FP | FP | FP | FP | commented-code |
| R4-144 | `11-haystack/haystack/components/caching/cache_checker.py:147` | near | FP | FP | FP | FP | side-by-side-api |
| R4-4 | `11-haystack/haystack/components/classifiers/openai_decisions_document_classifier.py:240` | near | FP | FP | FP | FP | templated-summary |
| R4-39 | `12-mcp-memory-service/run_server.py:17` | near | FP | FP | FP | FP | per-site-note-cites-owner |
| R4-42 | `12-mcp-memory-service/run_server.py:36` | near | FP | FP | FP | FP | per-site-note-cites-owner |
| R4-84 | `13-text-to-cad/models/f1/src/f1.py:473` | near | FP | FP | FP | FP | bundle-copy |
| R4-19 | `13-text-to-cad/models/f1/src/lib/mono_tub.py:116` | near | TP | TP | TP | TP |  |
| R4-116 | `14-future-agi/deploy/update/apply.py:2438` | near | FP | FP | FP | FP | per-site-note-cites-owner |
| R4-50 | `14-future-agi/futureagi/agent_playground/services/engine/utils/json_path.py:283` | near | FP | FP | FP | FP | templated-summary |
| R4-56 | `15-hummingbot/hummingbot/connector/derivative/backpack_perpetual/backpack_perpetual_auth.py:56` | near | TP (owner) | TP | FP | TP |  |
| R4-34 | `15-hummingbot/hummingbot/connector/derivative/binance_perpetual/binance_perpetual_api_order_book_data_source.py:316` | near | FP | FP | FP | FP | side-by-side-api |
| R4-121 | `16-KiroCrew/evals/tasks/cases/long/L1v2-ledger-eu/base/ledger/totals.py:14` | near | FP | FP | FP | FP | fixture-copy |
| R4-40 | `16-KiroCrew/evals/tasks/cases/simple/S1-image-name-cap/ref/attach_names.py:23` | near | FP | FP | FP | FP | vendored |
| R4-74 | `17-loopx/loopx/capabilities/decision_context/packets.py:45` | near | FP | FP | FP | FP | per-site-note-cites-owner |
| R4-151 | `17-loopx/loopx/capabilities/explore/todo_branch_plan.py:527` | near | TP | TP | TP | TP |  |
| R4-69 | `18-memanto/memanto/cli/analyze/mem0_compare.py:1` | near | TP (owner) | TP | FP | TP |  |
| R4-124 | `19-pipeshub-ai/backend/db/tests/test_kg_downgrade.py:664` | near | FP | FP | FP | FP | templated-summary |
| R4-148 | `19-pipeshub-ai/backend/python/app/agent_loop_lib/agent/__init__.py:1` | near | FP | FP | FP | FP | per-site-note-cites-owner |

Removed by #98–#100 (§9.7):

| tag | location | pop | main | strict | Claude | codex | FP shape |
|---|---|---|---|---|---|---|---|
| R4-7 | `04-reef/recipes/basic/harness/report.py:19` | exact | FP | FP | FP | FP | self-contained-example |
| R4-48 | `04-reef/recipes/beta/autoenvscaling/generator.py:1206` | exact | FP | FP | FP | FP | self-contained-example |
| R4-5 | `04-reef/recipes/openclawrl/examples/openclawrl/results/learning_curve.py:65` | exact | FP | FP | FP | FP | self-contained-example |
| R4-97 | `04-reef/recipes/openclawrl/slime/distillation.py:264` | exact | FP | FP | FP | FP | self-contained-example |
| R4-130 | `04-reef/recipes/openclawrl/slime/distillation.py:296` | exact | FP | FP | FP | FP | vendored |
| R4-72 | `04-reef/recipes/openclawrl/slime/worker.py:218` | exact | FP | FP | FP | FP | self-contained-example |
| R4-52 | `05-agent-master-skills/skills/ad-ready/scripts/generate.py:64` | exact | FP | FP | FP | FP | bundle-copy |
| R4-120 | `05-agent-master-skills/skills/ad-ready/scripts/generate.py:9` | exact | FP | FP | FP | FP | bundle-copy |
| R4-66 | `05-agent-master-skills/skills/agent-council/scripts/rename_channel.py:2` | exact | FP | FP | FP | FP | bundle-copy |
| R4-112 | `05-agent-master-skills/skills/agent-council/scripts/setup_channel.py:2` | exact | FP | FP | FP | FP | bundle-copy |
| R4-35 | `05-agent-master-skills/skills/ai-flight/scripts/common.py:136` | exact | FP | FP | FP | FP | bundle-copy |
| R4-160 | `05-agent-master-skills/skills/ai-flight/scripts/common.py:31` | exact | FP | FP | FP | FP | bundle-copy |
| R4-122 | `06-earshot/earshot/forge/recipes/swipe.py:108` | exact | FP | FP | FP | FP | self-contained-example |
| R4-131 | `07-QuantDinger/library/strategies/009_quantdinger_support_resistance.py:6` | exact | FP | FP | FP | FP | param-declarations |
| R4-33 | `07-QuantDinger/library/strategies/016_quantdinger_dual_ema_cross.py:6` | exact | FP | FP | FP | FP | param-declarations |
| R4-156 | `07-QuantDinger/library/strategies/025_quantdinger_ut_bot.py:6` | exact | FP | FP | FP | FP | param-declarations |
| R4-134 | `07-QuantDinger/library/strategies/032_quantdinger_alpha_trend.py:3` | exact | FP | FP | FP | FP | param-declarations |
| R4-104 | `10-claude-code-templates/cli-tool/components/skills/creative-design/slack-gif-creator/core/easing.py:123` | exact | FP | FP | FP | FP | bundle-copy |
| R4-82 | `10-claude-code-templates/cli-tool/components/skills/creative-design/slack-gif-creator/core/easing.py:166` | exact | FP | FP | FP | FP | bundle-copy |
| R4-25 | `10-claude-code-templates/cli-tool/components/skills/creative-design/slack-gif-creator/core/easing.py:198` | exact | FP | FP | FP | FP | bundle-copy |
| R4-54 | `10-claude-code-templates/cli-tool/components/skills/creative-design/slack-gif-creator/core/easing.py:2` | exact | FP | FP | FP | FP | bundle-copy |
| R4-87 | `10-claude-code-templates/cli-tool/components/skills/creative-design/slack-gif-creator/core/easing.py:216` | exact | FP | FP | FP | FP | bundle-copy |
| R4-127 | `14-future-agi/futureagi/ee/agenthub/synthetic_data_agent/synthetic_data_agent.py:1674` | exact | FP | FP | FP | FP | commented-code |
| R4-125 | `14-future-agi/futureagi/ee/agenthub/synthetic_data_agent/synthetic_data_agent.py:3503` | exact | FP | FP | FP | FP | commented-code |
| R4-100 | `14-future-agi/futureagi/ee/agenthub/synthetic_data_agent/synthetic_data_agent.py:3534` | exact | FP | FP | FP | FP | commented-code |
| R4-139 | `14-future-agi/futureagi/ee/agenthub/synthetic_data_agent/synthetic_data_agent.py:3539` | exact | FP | FP | FP | FP | commented-code |
| R4-14 | `15-hummingbot/test/hummingbot/connector/exchange/bing_x/test_bing_x_api_user_stream_data_source.py:42` | exact | FP | FP | FP | FP | commented-code |
| R4-20 | `15-hummingbot/test/hummingbot/strategy/spot_perpetual_arbitrage/test_spot_perpetual_arbitrage.py:299` | exact | FP | FP | FP | FP | commented-code |
| R4-147 | `16-KiroCrew/src/kiro_crew/apps/builtins/dev_fleet/skills/feature-demo-recording/references/narrate.py:317` | exact | FP | FP | FP | FP | per-site-note-cites-owner |
| R4-38 | `18-memanto/examples/langgraph-memanto/research_pipeline/langgraph_memanto/__init__.py:1` | exact | FP | FP | FP | FP | self-contained-example |
| R4-89 | `18-memanto/examples/langgraph-memanto/research_pipeline/langgraph_memanto/graph.py:1` | exact | FP | FP | FP | FP | self-contained-example |
| R4-83 | `18-memanto/examples/langgraph-memanto/research_pipeline/langgraph_memanto/graph.py:17` | exact | FP | FP | FP | FP | self-contained-example |
| R4-108 | `18-memanto/examples/langgraph-memanto/research_pipeline/langgraph_memanto/graph.py:92` | exact | FP | FP | FP | FP | self-contained-example |
| R4-118 | `18-memanto/examples/langgraph-memanto/research_pipeline/langgraph_memanto/nodes.py:1` | exact | FP | FP | FP | FP | self-contained-example |
| R4-143 | `19-pipeshub-ai/backend/python/app/connectors/sources/dropbox/connector.py:232` | exact | FP | FP | FP | FP | commented-code |
| R4-13 | `07-QuantDinger/library/strategies/031_quantdinger_parabolic_sar_close.py:3` | near | FP | FP | FP | FP | param-declarations |
| R4-57 | `14-future-agi/futureagi/ee/agenthub/synthetic_data_agent/synthetic_data_agent.py:3516` | near | FP | FP | FP | FP | commented-code |
| R4-59 | `15-hummingbot/test/hummingbot/connector/derivative/dydx_v4_perpetual/test_dydx_v4_perpetual_derivative.py:1310` | near | FP | FP | FP | FP | commented-code |
| R4-11 | `15-hummingbot/test/hummingbot/connector/exchange/coinbase_advanced_trade/test_coinbase_advanced_trade_exchange.py:2010` | near | FP | FP | FP | FP | commented-code |
| R4-53 | `15-hummingbot/test/hummingbot/connector/exchange/derive/test_derive_exchange.py:1796` | near | FP | FP | FP | FP | commented-code |
