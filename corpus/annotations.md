# Annotations — validate-detectors-on-reference-corpus (2026-07-26)

Every number comes from the shipped `tooprolix` binary via runs `corpus/run_all.sh` regenerates
into `corpus/runs/` (holdout round 1: `corpus/holdout_runs/` at `32dfb82`), or from the pyo3 export
`tooprolix.prose_blocks` of early builds, never from a re-implementation. Each section names its
build; `corpus/runs.sha256` pins the current runs.
Rounds 2 and 4 keep their runs and artifacts in PR refs (§10, §12). Condensed on 2026-12-06; the
full text before that is at `eb8651e`.

```bash
cargo build --release --locked
CORPUS_ROOT=<a directory with no ancestor .gitignore> ./corpus/run_all.sh
```

Why no ancestor `.gitignore`: the header of `corpus/run_all.sh` and `corpus/REPORT.md` §7.1.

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

### 1.1 Population

617 clusters, 224 near: OpenHands 65/28, crewAI (`lib/crewai`) 90/58, langgraph 264/88,
openai-agents-python 70/13, pydantic 120/31, requests 8/6; four sampled from each.

### 1.2 The 24 verdicts

Drawn at `772c1c3` / `v0.3.8`; the current runs no longer reproduce them. The per-cluster verdicts
are in §1.4's table, column "§1.2". **Precision 21/24 = 0.875 ≥ 0.8: AC1 met.** The templated
`requests.post`/`put`/`patch` docstrings (#12), identical bar the verb, score 0.898, while genuine
findings go down to 0.750 (#9).

### 1.3 Sensitivity

The number turns on one class, API-reference docstrings of distinct callables sharing a parameter
vocabulary (#5, #11, #12, #13, #23, #24, in `pydantic_core/core_schema.py` and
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

**Corrected ground truth: 13 actionable, 11 not**; five flipped `yes → no`, none the other way. #15,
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

The disagreement set, the union of each unit's symmetric difference with words, is **51 blocks**.
Blindness is built as data: `--emit` writes the blocks without the proposing unit, keyed and ordered
by a SHA-256 prefix; labels go to `corpus/unit_labels.tsv`; `--join` fails closed on a missing, extra
or invalid label. Not guaranteed: a single annotator can still recognise a block type. The question
was "is this verbose **prose**?": 40 of the 51 are tables, JSON, code or commented-out code, all `no`.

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

## 3. The anti-false-positive gate was not closed by this task

> Superseded by §7, which closed it on ten held-out repositories.

The pinned corpus has no hand-cleaned repository, so a false positive cannot be told from a finding
there; a run on an unaudited repository or an uncommitted local measurement was not offered instead.
AC1, AC1b, AC2 and AC3 are closed on the corpus.

## 4. Dry run — the artifact schema and the marking rule, rehearsed on calibration data (2026-07-30)

**Calibration data, not held-out evidence and no part of the gate**, and not blind: nine of the ten
near clusters had been judged in §1.4. Purpose: test the record format and the rule, and inform the
threshold.

### 4.1 What was measured on

`v0.4.0` (`cf65fd6`); runs regenerated at `7de4c6e`, whose `src/` equals `main` `e6adfed`.

### 4.2 Population at `v0.4.0`

617 clusters: 160 near, 457 exact (OpenHands 21/43, crewAI 51/43, langgraph 47/213,
openai-agents-python 12/60, pydantic 27/94, requests 2/4).

### 4.3 The draw

`sample_clusters.py --population exact --per-repo 20 --limit 20` and `--population near --per-repo
10 --limit 10`: round-robin over repositories in ASCII order, each in `(path, line)` order, the
interleaved sequence truncated. Exact had never been measured; the near half re-draws §1.4.

### 4.4 The marking rule, and the two readings it is reported under

EPIC.md Decisions #16 as restated in §1.4:

1. discard `Args` / `Attributes` / `Returns` / `Raises` / `Yields` / `:param:` / `:rtype:` entries
   and callable-specific examples and doctests;
2. discard a summary line that is a **per-callable template** — the copies differing exactly in the
   token that names their own callable, verb or version;
3. **main reading:** keep a summary line that is **byte-identical** across copies (as §1.4 treated
   #15/#17/#19). **Strict reading:** discard every summary line;
4. the finding is actionable only if what remains asserts the same thing in substance **and** a
   concrete canonical owner or cross-reference is nameable that removes one copy without leaving
   either callable's reference incomplete. Every `TP` names that fix, and
   `corpus/classification.py` refuses one that does not.

`inspect.getdoc` walks the MRO, so deleting an override's docstring leaves `help()` complete when the
base carries it: *an override repeating its base* is actionable, *two unrelated callables sharing a
summary* is not.

### 4.5 The 30 verdicts

Members, reason, fix or shape and attributes are in `corpus/dry_run_classification.json`. Record 12
was first read as FP; its helper turned out to be a one-line wrapper with a nameable owner, so it is
TP, marked `flipped_during_annotation`.

### 4.6 The rates

Exact 10/20 = **0.500** (0.299 – 0.701), near 2/10 = **0.200** (0.057 – 0.510), combined 12/30 =
**0.400** (0.246 – 0.577); strict 16/20, 2/10, 18/30. Rates are computed by `classification.py`,
never stored in the artifact.

### 4.7 The false-positive shapes, and the three that are not in §1.5

1. **Templated or identical summary, nothing else surviving** (§1.5): exact 2, 4, 8, 10, 16, near
   5, 8. The 1.000 form appears five times in twenty exact clusters, the largest shape.
2. **Third-party generated scaffolding** (new): records 7, 13, 19, the `alembic init` template in two
   directories; the owner is upstream.
3. **A bare external cross-reference as a docstring** (new): record 17, two tests whose docstring is
   one pull-request URL.
4. **Normalisation collapsing a load-bearing token** (new): record 18, `with size 0` and `with size
   > 0` at 1.000 because `extract::normalize` erased `>`. Fixed by the owner's decision (§5).

### 4.8 One verdict changed during annotation

Record 12, §4.5.

### 4.9 The artifact and the verification mechanism

`corpus/dry_run_classification.json` holds one record per finding; `corpus/classification.py`
parses it, refuses anything malformed, and `verify()` grades it against the runs: each run's
SHA-256, the population re-drawn by `sample_clusters`, and every record's similarity, half and
members. `classification` is `TP` or `FP` only; `intentional` may sit in `attributes`, inside the
numerator. Mutation-proved both ways: deleting one record reddens six tests; one byte appended to
`corpus/runs/requests.json` makes `classification.py` exit 1 on the hash.

## 5. Re-derivation on the fixed detector (2026-07-30)

Calibration data, non-blind. A working-tree build on `e6adfed`, recorded as `v0.4.0 +
normalize_comparable (UNCOMMITTED working tree)`. `extract::normalize` served two contracts and is
now two functions: `normalize` (counting: `MIN_BLOCK_WORDS`, `TPX001`, `TPX002`; operators erased)
and `normalize_comparable` (`TPX003`; `<`, `>`, `=` kept). `>` was the sole distinguishing character
in exactly one of 138 exact clusters with differing raw text, record 18. `TPX001`/`TPX002` stay
byte-identical and `units.py --verify` still reproduces 173 findings.

Corpus: near 160 → 162, exact 457 → 456, total 617 → 618; record 18 moved 1.000 → 0.750, still
emitted. 29 of 30 records carried forward; the new exact 18 (`requests/tests/test_testserver.py`) is
TP.

| population | §4 | §5 | 95% Wilson | strict |
|---|---|---|---|---|
| exact | 10/20 | **9/20 = 0.450** | 0.258 – 0.658 | 15/20 = 0.750 |
| near | 2/10 | **2/10 = 0.200** | 0.057 – 0.510 | 2/10 |
| combined | 12/30 | **11/30 = 0.367** | 0.219 – 0.545 | 17/30 = 0.567 |

## 6. Review round 1 — the operator rule became contextual (2026-07-30)

The corpus could not show §5's operator set was sufficient: `value != 0` ~ `value = 0` and
`limit > -1` ~ `limit > 1` scored 1.000, and keeping `>` everywhere let Markdown quoting drop a
paragraph and its quoted copy to 0.778. `is_operator_here` now decides per occurrence:

| character | kept when | erased when |
|---|---|---|
| `<`, `=` | always | — |
| `>` | something alphanumeric precedes it on the line | at line start: quoting, doctest prompt |
| `!` | immediately followed by `=` | elsewhere |
| `-` | followed by a digit and not preceded by an alphanumeric | `non-blocking`, `utf-8` |

After the change: both pairs 1.000 → 0.773, the quoted paragraph 0.778 → 1.000. Two tables pin both
directions (`these_shapes_must_not_normalise_alike`, `these_shapes_must_normalise_alike`). Corpus
619 (163 near, 456 exact); the drawn 30 and §5's rates are unchanged.

## 7. The held-out measurement — the gate (2026-07-30)

**Held-out evidence.** The sampling design, threshold and pool query were on `origin` before the
first repository was cloned.

### 7.1 AC7 — the holdout took no part in calibration

None of the ten is a `corpus.lock` repository or shares an owner with one; the word limits,
`SIMILARITY_THRESHOLD` = 0.75 and `SHINGLE_K` = 3 came from the corpus only.

### 7.2 AC9 — what it was measured on

Detector `53585f5`, clean tree, binary sha256
`7538d48ab97e3c4fa22265440d5247e52c4508d21b5c48a398703d8a8bdaac01`. `verify` requires the commit to
resolve here and checks the binary hash when the binary is present.

### 7.3 The blindness attestation

Git proves the pool query, ordered pool, draw, sample size, protocol and threshold were pushed before
any clone (`PREREGISTRATION.md` header). It cannot prove nobody ran the binary locally before; that
half is an attestation.

### 7.4 The ten runs

Pool entries 1–10 at the SHAs of `PREREGISTRATION.md` §3.0.1: 586 clusters, 87 near and 499
exact, from 3 (nanobot) to 341 (PraisonAI); 1 file skipped in `06`, 5 in `09`. Each run's SHA-256,
walk and skips are pinned in `corpus/preregistration.json`, the per-repository split in
`TestTheHoldoutPopulationIsPinned`.

### 7.5 The verdict

| population | FP | n | rate | 95% Wilson | ρ=0.10 | ρ=0.20 |
|---|---|---|---|---|---|---|
| exact | 7 | 30 | **0.233** | 0.118 – 0.409 | 0.110 – 0.427 | 0.104 – 0.444 |
| near | 4 | 10 | **0.400** | 0.168 – 0.687 | 0.167 – 0.689 | 0.167 – 0.690 |
| **combined** | **11** | **40** | **0.275** | **0.161 – 0.428** | 0.149 – 0.451 | 0.139 – 0.471 |

**`PASS: FP share 0.275 against the pre-registered threshold 0.400`, exit code 0** — superseded by
§10, where the pooled interval gate is RED. Strict: 18/40 = 0.450, which would be red; seven
clusters separate the readings (E6, E7, E12, E16, E17, E26, E27).

### 7.6 Per-repository rates

0/5, 0/4, **3/4** (graphify), 0/4, 0/3, 1/4, 1/4, 2/4, 0/4, **4/4** (NVIDIA/skills), in run order:
six repositories have no FP and two carry seven of eleven. `DEFF = 1 + (m − 1)ρ` with `m` = 4.

### 7.7 The false-positive shapes — three not previously named

1. **SPDX / licence headers** (new): E10 (144 members), E20, N9.
2. **Upstream attribution notices** (new): E8, N7.
3. **A vendored copy of the repository's own source** (new): E3, E13, E23, all in graphify's
   worked-example corpus.
4. **Self-contained bundles** (new): E30, N5, a skill or plugin shipping its own helper.
5. **Templated summary** (§1.5): N6.

### 7.8 What this measurement does not claim

No recall: the walker skips hidden directories (`06` presents 184 of 506 files). Users get the same
walk, so `FP / clusters emitted` is unbiased.

### 7.9 Baseline — derived from the labels, after them

`baseline_from` returns the 11 FP addresses; the code enforces run, hash, label, then baseline.

## 8. Review round 2 — the mechanism that binds the number (2026-07-30)

§7's 0.275 is unchanged against the same runs.

* **F1:** `verify` compared each run with the artifact's own hash field and never read the
  pre-registered pin, so a forged run passed. The pin is now the authority, and the artifact must
  agree with it.
* **F2:** renaming top-level `findings` in one run silently dropped 07-klavis (586 → 501).
  `validate_run` now checks every top-level field and refuses unknown keys.
* **F4:** keeping `<` and `=` unconditionally made a `# =====` underline kill a genuine match. **A
  line with no alphanumeric character carries no operators.** All ten holdout runs and the corpus
  stayed byte-identical (586 clusters, 173 volume findings).
* **F5:** relabelling one holdout row moved the gate with the tests green. The 40 rows, the split,
  the classes, the rates, the gate, the baseline and the strict 18/40 are now pinned.

## 9. Re-pinned to `v0.5.8` (2026-12-01)

#72 (blank-line gluing) changed eight corpus clusters, none in the drawn 30: five new, two gone, one
rescored (`openai-agents-python` `src/agents/usage.py:174`, 0.881 → 0.771). Runs regenerated at
`v0.5.8` (`3da8845`); `binary_sha256` is the executable of the PyPI `macosx_11_0_arm64` wheel. Corpus
near 163, exact 456 → 459, total 619 → 622. Changed clusters are not labelled: the protocol labels
the draw.

## 10. Round 2 and the pooled interval gate — RED (2026-12-05)

`PREREGISTRATION.md` §8 (amendment 4). Both rounds on `ece8549`, binary sha256 `7fb3d70f…`. Runs,
artifacts and the pooled check are at `dd5430d` in `refs/pull/93/head` (the PR head reverts them);
there, `uv run python3 corpus/classification.py --artifact corpus/holdout2_classification.json --runs
corpus/holdout2_runs --profile holdout2` prints the RED line below.

### 10.1 Round 1 re-pinned

At `ece8549` 37 of 40 drawn clusters are unchanged; N8 (TP) and N9 (FP) left the draw, and the
newcomers are N11 TP, E31 FP, N12 FP. Still 11/40, strict 18/40.

### 10.2 Round 2 runs

Entries 11–20: 1469 clusters, 331 near and 1138 exact, from 2 (knowhere, no exact) to 770
(agno); one file skipped in agentUniverse.

### 10.3 The verdict

Codex labelled the 40 blind and agreed on 34; all six disagreements were Claude FP / codex TP.

| population | round 2 | pooled 80 | 95% Wilson (pooled) | ρ=0.10 | ρ=0.20 |
|---|---|---|---|---|---|
| exact | 13/30 | 20/60 = 0.333 | 0.227 – 0.459 | 0.218 – 0.473 | 0.210 – 0.485 |
| near | 5/10 | 9/20 = 0.450 | 0.258 – 0.658 | 0.258 – 0.658 | 0.257 – 0.659 |
| **all** | **18/40 = 0.450** | **29/80 = 0.362** | **0.266 – 0.472** | 0.254 – 0.487 | 0.244 – 0.501 |

**`RED: 95% Wilson upper bound 0.472 of FP share 0.362 against the pre-registered threshold 0.400`,
exit code 1.** Codex: 25/80, upper bound 0.421. Strict: 42/80. FP shapes: per-file boilerplate
(licence, author header, `alembic init`) 8, self-contained examples 7, templated summary 2, a guard
that already cites its owner 1. `PREREGISTRATION.md` §5.4 holds.

### 10.4 Verdicts

All 40 are in the artifact at `dd5430d`. The six settled disagreements are the precedents of
amendment 5:

| tag | location | owner's verdict | shape or owner |
|---|---|---|---|
| E1 | `hermes-agent/acp_adapter/entry.py:16` | FP | per-site guard, already cites its owner |
| E9 | `solace-agent-mesh/cli/commands/task_cmd/sse_client.py:50` | TP | `SSEClient.subscribe` owns the summary |
| E22 | `agno/cookbook/00_quickstart/agent_search_over_knowledge.py:44` | FP | self-contained cookbook recipe |
| N2 | `knowhere/packages/shared-python/shared/core/exceptions/domain_exceptions.py:872` | TP | `KnowhereException` owns the 5xx default |
| N5 | `ag-ui/integrations/adk-middleware/python/examples/server/api/a2ui_fixed_schema.py:38` | FP | self-contained example |
| N8 | `agno/cookbook/02_agents/05_state_and_session/search_session_history.py:1` | FP | self-contained cookbook recipe |

## 11. Module headers leave TPX003 (2026-12-05)

A comment block that ends before a module's first statement, or sits in a file with none, is no
longer compared; volume still counts it.

On the 80 labelled holdout clusters 9 FP and no TP left; the 20 holdout repositories went from 2052
to 1906 clusters (7293 to 5542 locations) at the same wall time (7.60 s, 7.62 s); calibration
TPX001/TPX002 are unchanged and TPX003 moved OpenHands 65 → 63, openai-agents-python 72 → 70.

Post-hoc 20/71 = 0.282 (upper bound 0.395) is not a gate result (`PREREGISTRATION.md` §5.4). Residue: an author stamp
after code still clusters.

## 12. Round 4 after #98–#100 — RED (2026-12-06)

`PREREGISTRATION.md` §9 (amendment 5, `d3382cd`). Detector `354a7c9`, which `v0.6.0` ships, binary
sha256 `29e6f5b7…`; baseline `01f6b3f`, `05e96279…`. The `holdout4` profile pins every run; the runs
are not committed. The artifact is at `ad1223d` in `refs/pull/101/head` (the PR head reverts it);
with the runs regenerated from the pinned checkouts, `uv run python3 corpus/classification.py
--artifact corpus/holdout4_classification.json --runs <runs> --profile holdout4` prints the RED line.

### 12.1 Runs

The `holdout4` profile pins each run's hash and walk; 2 files are skipped in agent-master-skills and
2 in claude-code-templates. The gated detector emits 4886 clusters; DojoAgents, Octop and Awesome-REA
have none. Removed per repository: agent-master-skills 1322, claude-code-templates 127, reef 23,
future-agi 15, memanto 11, QuantDinger 7, hummingbot 5, earshot, KiroCrew and pipeshub-ai 1 each.
`TPX001` and `TPX002` are identical under both detectors.

### 12.2 The verdict

Four Claude subagents labelled the 160 records in shuffled order, then codex re-labelled them blind;
they agreed on 136 under the main reading. The owner settled the 24 by rule: a reading applies as
written, and a case it does not name falls to §4 and the precedents of rounds 1–3. Codex's reading:
R4-1, 9, 17, 26, 37, 45, 46, 56, 69, 77, 80, 95, 96, 138, 154; Claude's: R4-15, 22, 28, 81, 101, 111,
135, 140, 155; R4-86 differed only in strict and took codex's.

| population | FP / n | rate | 95% Wilson | ρ=0.10 | ρ=0.20 |
|---|---|---|---|---|---|
| exact | 33/90 | 0.367 | 0.274 – 0.470 | 0.259 – 0.490 | 0.245 – 0.507 |
| near | 19/30 | 0.633 | 0.455 – 0.781 | 0.448 – 0.786 | 0.441 – 0.791 |
| **all** | **52/120** | **0.433** | **0.348 – 0.523** | 0.327 – 0.546 | 0.310 – 0.565 |

`DEFF = 1 + (m − 1)ρ`, `m` the row's records per repository (120 over 17 for all).

**`RED: 95% Wilson upper bound 0.523 of FP share 0.433 against the pre-registered threshold 0.400
(52 FP / 120 clusters)`, exit code 1.** Strict 63/120, codex 53/120, Claude 67/120. claude-code-
templates (8/8) and KiroCrew (7/7) carry 15 of the 52. Twenty-four are the kinds #99 and #100 skip,
in places their rules do not name. `PREREGISTRATION.md` §5.4 applies, and round 4 joins rounds 1–3
as development data. The owner moved `TPX003` to preview until a fresh pre-registered round passes.

### 12.3 What #98–#100 removed (`PREREGISTRATION.md` §9.7)

On the same checkouts the baseline emits 6399 clusters and the gated detector 4886: 1513 removed,
none changed, 1322 of them in agent-master-skills. All 40 drawn removed clusters (35 exact, 5 near,
ten repositories) are FP under every reading and by both annotators: 95% Wilson 0.912 – 1.000.

| | baseline `01f6b3f` | `354a7c9` |
|---|---|---|
| clusters | 6399 | 4886 |
| FP share | 0.567, estimated | 0.433 |
| FP clusters, estimated | ≈ 3630 | ≈ 2117 |
| TP clusters, estimated | ≈ 2769 | ≈ 2769 |

### 12.4 Verdicts

Gate: every record not listed here is TP; locations, reasons and fixes are in the artifact. FP by
shape:

* a note that already cites its owner (13): R4-6, R4-29, R4-39, R4-42, R4-74, R4-90, R4-93, R4-98, R4-101, R4-110, R4-116, R4-126, R4-148
* vendored code (8): R4-2, R4-18, R4-40, R4-61, R4-67, R4-88, R4-92, R4-105
* generated code (7): R4-3, R4-31, R4-62, R4-85, R4-115, R4-141, R4-145
* side-by-side public API (6): R4-16, R4-34, R4-73, R4-140, R4-144, R4-153
* templated summary (5): R4-4, R4-8, R4-28, R4-50, R4-124
* a copy shipped in a separate bundle or image (5): R4-60, R4-84, R4-94, R4-99, R4-129
* a self-contained example (4): R4-10, R4-113, R4-146, R4-157
* parameter declarations (1): R4-21
* commented-out code (1): R4-58
* an eval fixture copy (1): R4-121
* a per-site table note (1): R4-135

Removed by #98–#100, all FP: self-contained example 11, a copy between bundles 11, commented-out
code 11, parameter declarations 5, vendored code 1, a note that already cites its owner 1.

* **04-reef** (6): `recipes/basic/harness/report.py:19` (R4-7); `recipes/beta/autoenvscaling/generator.py:1206` (R4-48); `recipes/openclawrl/examples/openclawrl/results/learning_curve.py:65` (R4-5); `recipes/openclawrl/slime/distillation.py:264` (R4-97); `recipes/openclawrl/slime/distillation.py:296` (R4-130); `recipes/openclawrl/slime/worker.py:218` (R4-72)
* **05-agent-master-skills** (6): `skills/ad-ready/scripts/generate.py:9` (R4-120); `skills/ad-ready/scripts/generate.py:64` (R4-52); `skills/agent-council/scripts/rename_channel.py:2` (R4-66); `skills/agent-council/scripts/setup_channel.py:2` (R4-112); `skills/ai-flight/scripts/common.py:31` (R4-160); `skills/ai-flight/scripts/common.py:136` (R4-35)
* **06-earshot** (1): `earshot/forge/recipes/swipe.py:108` (R4-122)
* **07-QuantDinger** (5): `library/strategies/009_quantdinger_support_resistance.py:6` (R4-131); `library/strategies/016_quantdinger_dual_ema_cross.py:6` (R4-33); `library/strategies/025_quantdinger_ut_bot.py:6` (R4-156); `library/strategies/031_quantdinger_parabolic_sar_close.py:3` (R4-13); `library/strategies/032_quantdinger_alpha_trend.py:3` (R4-134)
* **10-claude-code-templates** (5): `cli-tool/components/skills/creative-design/slack-gif-creator/core/easing.py:2` (R4-54); `cli-tool/components/skills/creative-design/slack-gif-creator/core/easing.py:123` (R4-104); `cli-tool/components/skills/creative-design/slack-gif-creator/core/easing.py:166` (R4-82); `cli-tool/components/skills/creative-design/slack-gif-creator/core/easing.py:198` (R4-25); `cli-tool/components/skills/creative-design/slack-gif-creator/core/easing.py:216` (R4-87)
* **14-future-agi** (5): `futureagi/ee/agenthub/synthetic_data_agent/synthetic_data_agent.py:1674` (R4-127); `futureagi/ee/agenthub/synthetic_data_agent/synthetic_data_agent.py:3503` (R4-125); `futureagi/ee/agenthub/synthetic_data_agent/synthetic_data_agent.py:3516` (R4-57); `futureagi/ee/agenthub/synthetic_data_agent/synthetic_data_agent.py:3534` (R4-100); `futureagi/ee/agenthub/synthetic_data_agent/synthetic_data_agent.py:3539` (R4-139)
* **15-hummingbot** (5): `test/hummingbot/connector/derivative/dydx_v4_perpetual/test_dydx_v4_perpetual_derivative.py:1310` (R4-59); `test/hummingbot/connector/exchange/bing_x/test_bing_x_api_user_stream_data_source.py:42` (R4-14); `test/hummingbot/connector/exchange/coinbase_advanced_trade/test_coinbase_advanced_trade_exchange.py:2010` (R4-11); `test/hummingbot/connector/exchange/derive/test_derive_exchange.py:1796` (R4-53); `test/hummingbot/strategy/spot_perpetual_arbitrage/test_spot_perpetual_arbitrage.py:299` (R4-20)
* **16-KiroCrew** (1): `src/kiro_crew/apps/builtins/dev_fleet/skills/feature-demo-recording/references/narrate.py:317` (R4-147)
* **18-memanto** (5): `examples/langgraph-memanto/research_pipeline/langgraph_memanto/__init__.py:1` (R4-38); `examples/langgraph-memanto/research_pipeline/langgraph_memanto/graph.py:1` (R4-89); `examples/langgraph-memanto/research_pipeline/langgraph_memanto/graph.py:17` (R4-83); `examples/langgraph-memanto/research_pipeline/langgraph_memanto/graph.py:92` (R4-108); `examples/langgraph-memanto/research_pipeline/langgraph_memanto/nodes.py:1` (R4-118)
* **19-pipeshub-ai** (1): `backend/python/app/connectors/sources/dropbox/connector.py:232` (R4-143)

## 13. Re-pinned to `v0.6.0` (2026-12-06)

The committed runs had drifted from the shipped detector while `run_all.sh` stayed green on counts:
#96 moved one crewAI weakest edge (0.806 → 0.833, both crewAI runs), and OpenHands went 80 → 69 and
openai-agents-python 88 → 70 findings: module headers left with #95 (2 + 2), migrations and examples
with #100 (9 + 16). Runs regenerated at `v0.6.0` (`8086263`);
`binary_sha256` is the executable of the PyPI `macosx_11_0_arm64` wheel.

#100 removed six drawn clusters: four alembic `env.py` copies (1 TP, 3 FP) and two
`examples/agent_patterns` ones (2 FP). The draw put six exact clusters in their place, labelled by
Claude under §1.4 and accepted by the owner: five TP (seeding scripts, boundary; `returnTo`
rationale; `build_invitation_url`; `clone`; call-then-await) and one FP (Jira link refusal,
boundary). The other 24 records carry forward.

| population | FP / n before | FP / n now | 95% Wilson now |
|---|---|---|---|
| exact | 9/20 = 0.450 | 5/20 = 0.250 | 0.112 – 0.469 |
| near | 2/10 = 0.200 | 2/10 = 0.200 | 0.057 – 0.510 |
| all | 11/30 = 0.367 | 7/30 = 0.233 | 0.118 – 0.409 |

Calibration data, not held-out evidence: the 0.40 bar set against 0.367 does not move.

## 14. Round 5 — RED (2026-12-10)

`PREREGISTRATION.md` §11 (amendment 7, `fb97005`). Detector `3db9200`, binary sha256 `6304ee0c…`;
no release ships it yet. The `holdout5` profile pins every run; the runs are not committed. The
artifact is at `12041bc` and the next commit removes it; with the runs regenerated from the pinned
checkouts, `uv run python3 corpus/classification.py --artifact corpus/holdout5_classification.json
--runs <runs> --profile holdout5` prints the RED line.

### 14.1 Runs

Checkouts are blobless and sparse: `*.py`, `*.pyi`, `.gitattributes`, `.gitignore` and
`pyproject.toml`, all the detector reads. The detector emits 1405 clusters (1152 exact, 253 near);
`v0.7.0` emits 2615 on the same checkouts. Yuxi, yao-meta-skill and full-stack-ai-agent-template have
none. full-stack-ai-agent-template skips 279 of its 392 files (Jinja-templated Python), past §9.4's
1%, so it is not a measurement; it has no cluster to draw. agentic-awesome-skills skips 3 files,
trustgraph and crawl4ai 1 each.

### 14.2 The verdict

Four Claude subagents labelled the 120 records in shuffled order, then codex re-labelled them blind;
they agreed on 106 under the main reading. The owner settled the 14: Claude's reading for R5-16, 30,
87; codex's for R5-31, 33, 39, 44, 58, 59, 67, 89, 100, 102, 114. R5-33, 44, 100, 102 and 114 were one
ruling, that a generated file is not where the fix goes; amendment 8 writes it down.

| population | FP / n | rate | 95% Wilson | ρ=0.10 | ρ=0.20 |
|---|---|---|---|---|---|
| exact | 27/90 | 0.300 | 0.215 – 0.401 | 0.200 – 0.423 | 0.188 – 0.442 |
| near | 12/30 | 0.400 | 0.246 – 0.577 | 0.240 – 0.585 | 0.234 – 0.593 |
| **all** | **39/120** | **0.325** | **0.248 – 0.413** | 0.230 – 0.437 | 0.216 – 0.458 |

`DEFF = 1 + (m − 1)ρ`, `m` the row's records per repository (120 over 17 for all).

**`RED: 95% Wilson upper bound 0.413 of FP share 0.325 against the pre-registered threshold 0.400
(39 FP / 120 clusters)`, exit code 1.** Strict 46/120, Claude 30/120, codex 40/120. OpenContracts
(7/9), ADR (5/9) and rocketride-server (5/10) carry 17 of the 39. `PREREGISTRATION.md` §5.4 applies:
round 5 joins rounds 1–4 as development data, and `TPX003` stays in preview.

### 14.3 Disclosed

* **The owner saw both annotators' totals before settling.** §11.3 has disagreements settled before
  anything is counted; the owner was told Claude 30, codex 40, 28 shared and the limit of 37 first.
* **The annotators' brief went beyond §4 and §9.5.** It added a list of settled precedents and the
  sentence "If an owner can be named, the cost of the fix does not matter".
* **The draw represents a large repository by its first directory.** All nine OpenContracts records
  are in `config/` (32 of 140 clusters, generated modules), all nine cognee records in
  `cognee-connectors/` (14 of 595). An independent review found this after the result; amendment 8
  shuffles each pool by a pre-registered seed.
* **R5-1 and R5-3 stay TP.** Both annotators labelled them TP before the ruling on generated files,
  under which they are FP (41/120). Round 5 is not re-labelled.

### 14.4 Verdicts

Every record not listed here is TP; locations, reasons and fixes are in the artifact. FP by shape:

* side-by-side public API (12): R5-23, R5-35, R5-37, R5-45, R5-46, R5-73, R5-74, R5-85, R5-95, R5-96, R5-101, R5-113
* a note that already cites its owner (10): R5-6, R5-16, R5-17, R5-31, R5-39, R5-58, R5-59, R5-75, R5-83, R5-89
* generated code (6): R5-33, R5-44, R5-92, R5-100, R5-102, R5-114
* a docstring the model reads as its prompt or tool description (4): R5-24, R5-77, R5-104, R5-112
* commented-out code (2): R5-32, R5-86
* a self-contained skill (2): R5-65, R5-91
* scaffolded from a template (1): R5-60
* templated summary (1): R5-88
* a section banner (1): R5-4

## 15. Round 6 — RED (2026-12-12)

`PREREGISTRATION.md` §12 (amendment 8, `1d7856f`, pushed before any repository was cloned). Detector
`3db9200`, binary sha256 `6304ee0c…`. The `holdout6` profile pins every run; the runs are not
committed. The artifact is at `197c272` and the next commit removes it; with the runs regenerated
from the pinned checkouts, `uv run python3 corpus/classification.py --artifact
corpus/holdout6_classification.json --runs <runs> --profile holdout6` prints the RED line.

### 15.1 Runs

All twenty runs are complete with nothing skipped or excluded, so §12.2's 1% rule leaves none out.
The detector emits 677 clusters (534 exact, 143 near); `v0.7.0` emits 6459 on the same checkouts.
squadra, mobilerun and learn-agent-architecture have none, img2threejs one. The seeded draw takes the
120 records from 17 repositories; OpenAdapt's nine come from `packages/flow`, `packages/capture`,
`openadapt/` and `legacy/`.

### 15.2 The verdict

Four Claude subagents labelled the 120 records in shuffled order; codex (`gpt-6.3-astra`, high)
re-labelled them blind. They agreed on 91 under the main reading. The owner settled the 29 from the
records and both readings, with no count: TP for R6-1, 7, 24, 33, 42, 46, 57, 65, 78, 81, 88, 98; FP
for R6-9, 14, 21, 22, 23, 30, 52, 63, 64, 93, 105, 106, 107, 109, 112, 115, 119.

| population | FP / n | rate | 95% Wilson | ρ=0.10 | ρ=0.20 |
|---|---|---|---|---|---|
| exact | 34/90 | 0.378 | 0.285 – 0.481 | 0.268 – 0.501 | 0.255 – 0.519 |
| near | 15/30 | 0.500 | 0.332 – 0.668 | 0.324 – 0.676 | 0.318 – 0.682 |
| **all** | **49/120** | **0.408** | **0.325 – 0.498** | 0.304 – 0.522 | 0.288 – 0.541 |

`DEFF = 1 + (m − 1)ρ`, `m` the row's records per repository (120 over 17 for all).

**`RED: 95% Wilson upper bound 0.498 of FP share 0.408 against the pre-registered threshold 0.400
(49 FP / 120 clusters)`, exit code 1.** Strict 52/120, Claude 54/120, codex 39/120. No repository
carries it: the most FP are OpenAdapt (6/9), ai-engineering-from-scratch-zh (6/6), WebsiteBench
(5/8), neuro-san-studio (5/7) and innovation-lab-examples (5/6). §5.4 applies: round 6 joins
rounds 1–5 as development data, and `TPX003` stays in preview. Amendment 9 withdraws §12.4's "the
last round".

### 15.3 Disclosed

* **The brief carried more than §4, §9.5 and §12.3:** the passage of `docs/rules-and-configuration.md`
  that §9.5 cites, the checkout path and the output format.
* **The first listing of the disagreements named each reading's annotator** and added facts checked
  in the code: R6-1's docstring, R6-23's vendored path and licence header, and that R6-46 and R6-88
  are `#` comments rather than an `Attributes:` section. The questionnaire the owner answered dropped
  the names.
* **The orchestrator saw a few codex labels** while checking codex's log for reads outside its brief;
  nothing reached the Claude subagents after their brief.
* **The walked-file counts were first written as 0:** the run script called `rg` from bash, where it
  does not exist. They were recounted with `run_all.sh`'s command before the draw.

### 15.4 Verdicts

Every record not listed here is TP; locations, reasons and fixes are in the artifact. FP by shape:

* a note that already cites its owner (11): R6-18, R6-35, R6-40, R6-41, R6-62, R6-68, R6-69, R6-75, R6-83, R6-91, R6-120
* side-by-side public API (9): R6-6, R6-8, R6-22, R6-25, R6-27, R6-59, R6-96, R6-108, R6-115
* a per-site note with no owner to move it to (8): R6-9, R6-14, R6-21, R6-30, R6-93, R6-105, R6-106, R6-109
* a lesson's starter and solution, each linking the lesson (6): R6-3, R6-17, R6-38, R6-86, R6-102, R6-111
* templated or generic summary (5): R6-52, R6-80, R6-107, R6-112, R6-119
* vendored third-party code (4): R6-23, R6-63, R6-64, R6-118
* generated file (3): R6-31, R6-44, R6-95
* a section banner or boilerplate (3): R6-85, R6-89, R6-117
