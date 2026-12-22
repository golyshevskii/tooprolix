# Pre-registration — the anti-false-positive gate

**Status: pre-registered.** Every rule reached `origin` before `tooprolix` ran on the repositories it
governs; that commit order, not a sentence here, is the evidence. Amendments are append-only, and
each was written before any finding it governs was judged TP or FP.

| | what | registered at |
|---|---|---|
| original | §0–§7; the threshold 0.40 frozen | `6242f30`, `b3d82a0` |
| amendment 1 | the hand-built pool replaced by a pinned query (§3); the procedure enforced (§7.1) | `6762f94` |
| amendment 2 | ten fixed repositories instead of a walk (§5.0) | `b7b3d29` |
| amendment 3 | per-run health pins (§5.0.2) | `297661f` |
| amendment 4 | round 2 and a pooled interval gate (§8) | `a93d79b` |
| amendment 5 | round 4 on a fresh pool (§9) | `d3382cd` |
| amendment 6 | the four repositories added to `corpus.lock` excluded like the six (§10) | `a7162bc` |
| amendment 7 | round 5 on the rest of the pool (§11) | `fb97005` |
| amendment 8 | round 6, each pool drawn in seeded order (§12) | `1d7856f` |
| amendment 9 | later rounds stay open (§13) | `dd632c3` |
| amendment 10 | round 7 with a floor on the findings kept (§14) | the commit that adds §14 |

Amendments 1–3 are in `refs/pull/30/head`, amendment 4 in `refs/pull/93/head`, 7–9 in
`refs/pull/110/head`. This file was condensed on 2026-12-06 and on 2026-12-12 (the pools moved to
`preregistration.json`) without changing a rule; the full text is at `eb8651e` and `1838b19`.

Task: `close-anti-fp-gate-with-public-reference`. Rule of record: EPIC.md Decisions #16 (what counts
as a finding) and #17 (what the gate measures).

---

## 0. Decisions closed before the holdout

### 0.1 The threshold is 0.40, judged on the main reading

> **THRESHOLD = `0.40`**

Decided by the owner on 2026-07-30, before the detector saw the holdout. The gate is green iff the
primary rate of §5 is ≤ 0.40. The primary rate is the FP share under the **main** reading: a summary
line that is byte-identical rather than a per-callable template counts as a finding when a canonical
owner can be named. The **strict** reading counts every such cluster as FP; it is reported beside
the gate and never compared with it.

Why 0.40: the calibration dry run measured 0.367 on the fixed detector (`annotations.md` §5), so at
n = 40 (±0.15) the holdout could land on either side. 0.60 would pass under both readings, 0.30 would
pre-register a near-certain failure. A roughly even chance of red is deliberate. A red result follows
§5.4: report and stop, never revise the threshold.

### 0.2 The labelled set is the pre-registered sample

The drawn findings each carry exactly one class; the emitted population is declared, not labelled
one by one. This does not reopen the Decisions #17 loophole, which is a selection effect: the draw
reads only a finding's own `(path, line)` and its near/exact half, under a rule fixed before the run
exists, so no annotator can pull a finding in or keep it out. The artifact therefore carries every
run's SHA-256 and cluster counts, the draw comes from `preregistration.json` so `verify()` re-derives
the drawn set, and each drawn finding is `TP` or `FP`, nothing in between.

---

## 1. The population, and why none of the corpus repositories can be in it

Target: public open-source Python agent and LLM-framework repositories, the population
`corpus/corpus.lock` describes.

**AC7.** The six corpus repositories calibrated the 150 / 200 word limits and the 0.75 Jaccard
threshold (`corpus/REPORT.md`), so they are excluded by name: `openai/openai-agents-python`,
`crewAIInc/crewAI`, `langchain-ai/langgraph`, `All-Hands-AI/OpenHands`, `pydantic/pydantic`,
`psf/requests`. So is every repository of their owners (`openai`, `crewAIInc`, `langchain-ai`,
`All-Hands-AI`, `pydantic`, `psf`): documentation style is an organisational habit.

---

## 2. Inclusion filters — objective, and applied mechanically

Applied in this order. Each is a property a stranger can re-check without judgement; none mentions
prose or style, the criteria someone who knows where `TPX003` is weak would apply.

| # | filter | how it is checked | fails closed |
| --- | --- | --- | --- |
| 1 | not a `corpus.lock` repository, not owned by one of their owners | string comparison against §1 | — |
| 2 | public, not a fork, not archived | `gh api repos/<owner>/<name>` → `.fork`, `.archived` | a repository the API cannot describe |
| 3 | primary language Python | `.language == "Python"` | `null` |
| 4 | SPDX licence in `{MIT, Apache-2.0, BSD-3-Clause}` | `.license.spdx_id` | `NOASSERTION`, `null` |
| 5 | `pushed_at` within 90 days of the resolution date | `.pushed_at` | missing |
| 6 | at least **250** tracked `.py` files at the resolved SHA | `gh api repos/<o>/<n>/git/trees/<sha>?recursive=1`; `truncated` aborts | an uncountable tree |

**Where 250 comes from.** Over the six corpus repositories `TPX003` clusters per tracked `.py` file
range from 0.086 (`openai-agents-python`, 72 / 840) to 0.582 (`langgraph`, 260 / 447); at the middle
density, `requests` 0.162, about 247 files emit 40 clusters. It is a floor on the chance of yield,
not a guarantee.

**A SHA is resolved by exact match.** `git ls-remote <url> refs/heads/<branch>` matches on a suffix
(`letta-ai/letta` returns `refs/heads/main` and `refs/original/refs/heads/main`). Take the line
whose ref is exactly `refs/heads/<default_branch>`; zero or several exact matches abort.

---

## 3. The candidate pool — enumerated, resolved, and frozen

### 3.0 Amendment 1 — the pool is a pinned query

The original pool was twelve repositories assembled by hand (entry 1 `agno-agi/agno`). Whoever
chooses the membership chooses the holdout, so before any candidate was cloned it was replaced by a
query a stranger can re-run, on 2026-07-30:

```bash
gh api -X GET search/repositories \
  --raw-field 'q=language:python topic:ai-agents stars:>2000 pushed:>2026-05-01' \
  --field sort=stars --field order=desc --field per_page=100
```

`topic:ai-agents` is the one discretionary choice: it returns the population `corpus.lock` names
(`crewAI`, `langgraph`, `agno`, `mem0`, `browser-use`); `topic:llm` returns 269 repositories with
inference engines and tutorials. `total_count` is 92, under `per_page`, so sorting cannot change
membership. The pool is ordered ASCII ascending on the clone URL.

| stage | repositories |
| --- | --- |
| returned by the query | 92 |
| after filters 1–4 | 79 |
| after filters 5–6 | **45** |

The query admits skills collections and tutorials. A seventh filter, *an installable package at the
root*, was measured and rejected: it drops 13 of 45, among them the frameworks `agno`, `PraisonAI`,
`airweave` and `E2B`, and leaves entry 1 unchanged.

### 3.0.1 The pool, as the query returned it

Entries: `preregistration.json` `pools["3.0.1"]` (order, URL, SHA, licence, `.py` files).

The 34 rejects at filters 5–6 all fail the `.py` floor (from `yaojingang/yao-meta-skill` at 235 down
to `KhazP/vibe-coding-prompt-template` at 1). Entries 1–40 are burned: rounds 1–3 scanned them.

---

## 4. The annotation protocol — verbatim from EPIC.md Decisions #16

> Для докстрингов разных callable сначала отбрасывается самостоятельный справочный каркас: шаблонная
> summary-строка, записи `Args`/`Attributes`/`:param:`/returns/raises и callable-специфичные примеры.
> Находка считается **actionable только если** оставшееся пересечение утверждает одно и то же по
> существу — поведение, обоснование, оговорку или контракт реализации — **и** аннотатор может назвать
> конкретного канонического владельца или кросс-ссылку, которая убирает одну копию, не делая справку
> ни одного из callable неполной. Иначе — не находка. **«Эти слова похожи» основанием не является:
> разметка обязана назвать предлагаемое исправление.**

Operationally, as `corpus/annotations.md` §4.4 states it and `corpus/classification.py` enforces it:

1. discard `Args` / `Attributes` / `Returns` / `Raises` / `Yields` / `:param:` / `:rtype:` entries
   and callable-specific examples and doctests;
2. discard a summary line that is a **per-callable template**;
3. keep a summary line that is byte-identical across copies (the main reading; the strict reading
   discards it, and both are reported);
4. actionable only if what remains asserts the same thing in substance **and** a concrete canonical
   owner or cross-reference is nameable that removes one copy without leaving either callable's
   reference incomplete.

**Exactly two classes, TP and FP** (Decisions #17). A finding rejected while its prose stays is an
FP; it may carry `intentional` in `attributes` but never a third class, which would drop it from
the numerator and turn any red gate green by renaming. `classification.py` refuses any other class,
a TP without a fix and an FP without a shape.

**The known residual counts.** The templated-summary class (`annotations.md` §1.5) cannot be closed
by a threshold: a genuine finding scores the same 0.800. In the holdout it is an FP, and if it turns
the gate red, that is a red gate, not a reason to redefine the class.

---

## 5.0 Amendment 2 — ten fixed repositories

Written after pool entry 1 was scanned and before any finding was judged; only cluster counts were
visible. `Raven` emits 12 clusters (8 exact, 4 near), so the registered walk would have filled 40
from about four repositories. A consilium found two defects:

* **The nominal interval overstates precision.** Findings in one repository share a house style.
  At 10 findings per repository, `DEFF = 1 + 9ρ` leaves an effective n ≈ 21 at ρ = 0.10 and ≈ 14 at
  ρ = 0.20: ±0.21 to ±0.25, not ±0.15.
* **A count-dependent stop is not neutral.** Yield is detector output and a proxy for style, and it
  sets the exact/near mix, which measured 0.450 against 0.200 in calibration.

**The design.** Scan the fixed first ten entries of §3.0.1. Draw 30 exact and 10 near round-robin
across them, each repository's findings in `(path, line)` order (`sample_clusters.round_robin`; the
old prose said "appended", the code was right). No early stop, no refill past entry 10. A stratum the
ten cannot fill is reported on what exists, with `n`, and never padded from the other. Beside the
Wilson interval the design-effect interval at ρ = 0.10 and 0.20 is reported; it is disclosure, not a
second criterion. The threshold, the denominator and both annotation rules are untouched.

### 5.0.2 Amendment 3 — per-run pins instead of a blanket health rule

The blanket `complete: true, skipped: 0` could not hold: `06-claude-scientific-writer` ships one
unparseable file and `09-PraisonAI` five, and `crewAI-full` has always sat in the calibration
corpus at `complete: false`. Each run instead pins its observed `sha256`, `schema_version`,
`complete`, `skipped`, `excluded` and `files_walked`. The hash already fixes the run byte for byte;
the walk count makes a later shorter walk (a parent `.gitignore`, a truncated tree) fail loudly,
where the old "stated tolerance" was never stated.

Sanity bound: **a run with more than 1% of its files skipped is not a measurement.** Known cases:
`crewAI-full` 5/1269, `06` 1/184, `09` 5/4255.

### 5.0.3 Disclosed — the walker does not enter hidden directories

Shipped policy (`--help`: "hidden entries are skipped"), proved on a fixture, and the same for the
calibration corpus. `06-claude-scientific-writer` presents 184 of its 506 tracked `.py` files (322
under `.claude/skills/`); `10-skills` 330 of 335, `07-klavis` 633 of 636. Filter 6 counts hidden
files, so `06` clears it on 506; amendment 2 already removed the floor's load-bearing role, and
re-deriving a filter from yield would select on detector output. The gate is unbiased, because a user
sees the same walk; a recall claim would not be, and none is made.

### 5.0.1 The threshold stays 0.40, and is tighter than it looked

0.40 was set against 0.367 measured on a 20 exact / 10 near mix. The holdout mix is 30 / 10, which
gives `0.75 × 0.450 + 0.25 × 0.200 = 0.3875`. The bar is not moved: raising it in the direction
that information points is the move this file exists to prevent.

---

## 5. The measurement

### 5.1 The primary numeric denominator

> **`FP / TPX003 clusters emitted`**, over the pre-registered sample.

`TPX001` and `TPX002` findings are neither in the numerator nor annotated. A rate over an empty
denominator is `unavailable`, never `0.0`; a draw that selects nothing is a hard error (§7.1).

### 5.2 Superseded by §5.0

Proportional exact/near allocation from the first repository's counts, clamped to `[5, 35]`. On
`Raven` it gives 27 / 13 while `preregistration.json` pinned 30 / 10 before any run.

### 5.3 Superseded by §5.0

Walk the pool until the sample is full. Still in force: **every repository a round scans is burned**
and is never a fresh holdout again.

### 5.4 If the threshold is missed

The task reports a red gate to the owner, with the numbers; that is a complete outcome. Not
permitted in response:

* retuning a detector constant against the holdout — the 150 / 200 word limits,
  `SIMILARITY_THRESHOLD`, `SHINGLE_K`;
* re-annotating the sample under a rule invented after the result;
* re-picking the holdout, or walking further into the pool for a friendlier repository;
* suppressing findings by baseline or marker to reach `exit 0`.

---

## 6. Blindness — an attestation, and it is called that

Git proves when a file was committed, not that nobody ran the binary locally before; that residue is
an attestation. Removed by construction: the choice of repository (§2, §3: public metadata and a
string sort) and of findings (the draw reads only their own addresses). Not removed: the query's topic
(§3.0) and the honesty of the verdicts, which every TP's named fix makes re-checkable.
The dry runs of `annotations.md` §4 and §5 were not blind; they are calibration data.

---

## 7. Baseline ordering — a procedure, in this order, checked by artifacts

Decisions #17: the baseline is an output, not an input.

1. **Run and save** `tooprolix check --format json` with no baseline and no markers, from a checkout
   root that has no ancestor `.gitignore` (one makes the walker read about one file per repository
   while still printing `complete: true`). The walked `.py` count is pinned (§5.0.2).
2. **Hash** the JSON bytes into the artifact.
3. **Label** every drawn finding `TP` or `FP`, with a fix or a shape, before anything is suppressed.
4. **Only then** derive the baseline from the labels.
5. **Verify** with `corpus/classification.py`, which re-hashes the run, re-draws the sample and
   checks every record against the run's bytes, never against a field the artifact wrote about
   itself.

### 7.1 Amendment 1 — what is enforced rather than described

| was described | is enforced |
| --- | --- |
| the draw | `preregistration.json` owns `population`/`per_repo`/`limit`/`minimum`; the artifact may not carry `draws`; the caller of `verify` names the profile |
| a repository that emits nothing | a draw that selects zero findings is a hard error |
| the run measured the whole tree | `schema_version`, `complete`, `skipped`, `excluded` and the walked `.py` count, per run, before any finding is read |
| the detector it ran on | `detector_commit` must resolve here, `detector_dirty` must be stated, `binary_sha256` is checked when the binary is present |
| the baseline is an output | `baseline_from` derives it from the labels |
| the threshold comparison | `gate()` exits 1 when worse; a gate profile without a numeric threshold is refused |

`limit` and `minimum` are separate, so a shortfall is recorded by the registered rule rather than by
editing the artifact after the result. Nothing proves which binary produced a JSON except re-running
it; the binding rules out a missing commit, an unadmitted dirty tree and a mismatched binary. The
artifact format is fixed by `corpus/dry_run_classification.json`, parsed and checked by
`classification.py`, and guarded by `tests/unit/test_classification_artifact.py`.

---

## 8. Amendment 4 — round 2 and a pooled interval gate (2026-12-05)

Registered at `a93d79b` before any of entries 11–20 was cloned.

* **Why:** round 1's 11/40 = 0.275 has a 95% Wilson interval of 0.161 – 0.428 and cannot rule out a
  share above 0.40. The threshold stays.
* **Population:** entries 11–20 of §3.0.1 at their pinned SHAs.
* **Detector:** both rounds on `ece8549`, `cargo build --release --locked`, macOS arm64, binary
  sha256 `7fb3d70f4788f5641d846d95815a7659f308a3fdf02a2910b364e6942302a4ac`; round-1 clusters that
  enter the draw get fresh verdicts.
* **Draw, runs, annotation:** as amendments 2 and 3. Claude labels under §4, codex re-labels blind,
  the owner settles disagreements before counting, and both readings are recorded.
* **Gate:** PASS iff the 95% Wilson upper bound of the FP share over the 80 pooled records, main
  reading, is ≤ 0.40 (at most 23 FP). Red follows §5.4.
* **Committed:** results and verdicts (`annotations.md` §10); runs and artifacts stay in PR #93.

---

## 9. Amendment 5 — round 4 on a fresh pool (2026-12-06)

Written and pushed before any repository below was cloned. Visible then: the verdicts of rounds 1–3
and the detector changes they shaped.

### 9.1 Why

Rounds 1–3 (entries 1–40) are red, and #98, #99 and #100 changed `TPX003` using their false
positives, so those records are development data and only a fresh round can grade the detector
(§5.4). The threshold stays 0.40 and the rule stays §4; §9.5 fixes three readings before the data.

### 9.2 Population

The query of §3.0, re-run on 2026-12-06 with `pushed:>2026-09-07`; `total_count` 150, two pages of
100. Filters 1–6 apply, filter 5 counted from 2026-12-06, plus **filter 7: not one of §3.0.1 entries
1–40 and not owned by one of their owners.**

| stage | repositories |
| --- | --- |
| returned by the query | 150 |
| filter 1 | −3 |
| filter 7 | −38 |
| filters 2, 3, 5 | −0 |
| filter 4 | −26 |
| filter 6 | −49 |
| **qualified** | **34** |

Ordered ASCII ascending on the clone URL. **Round 4 is entries 1–20**, with no substitution; 21–34
are listed so no later round can re-pick them.

Entries: `preregistration.json` `pools["9.2"]` (order, URL, SHA, licence, `.py` files).

### 9.3 Detector

`main` at `354a7c9` (after #100), `cargo build --release --locked`, macOS arm64, binary sha256
`29e6f5b79f1cec182a7363a4aa4e1d0b531021408feea0be7a05a26947abfdc4`; `v0.6.0` ships this detector.
Each run is `tooprolix check NN-<repo> --format json` from the checkout root. The baseline of §9.7 is
`01f6b3f` (before #98), built the same way, sha256
`05e9627929e8feb2fb9db6c48829b1d3c1056126690d9a7dfd3460265534f104`.

### 9.4 Draw and runs

90 exact and 30 near, round-robin over the 20 repositories (`sample_clusters.round_robin`); a short
stratum is reported on what exists. Runs are pinned per run after the scan; more than 1% skipped is
not a measurement.

### 9.5 Annotation

§4 as written, with three readings for round 4 only:

1. **A file written to be read alone keeps its copy.** A member is set aside when it sits below an
   example or migration directory that `TPX003` names (`docs/rules-and-configuration.md`), or when
   the nearest `skills/<name>` or `plugins/<name>` above it holds no other member. The cluster is TP
   only if the remaining members satisfy §4. Precedent: E22, N5, N8 of round 2 (FP).
2. **Side-by-side public API keeps its reference.** Public callables offering one operation side by
   side (sync and async twins, one implementation per provider, adapter or backend of a shared
   interface) each carry their own reference: FP. A delegating or wrapping callable and a private
   helper are not covered; §4 applies. Precedent: E9, N2 (TP).
3. **A note that already cites its owner is deduplicated.** The same note at each site, naming or
   linking its canonical owner: FP. Precedent: E1 (FP).

Claude labels the 160 records of §9.4 and §9.7 in the shuffled order of §9.7; codex
(`gpt-6.2-astra`, medium) re-labels them blind. The owner settles disagreements before anything is
counted, and both readings are recorded. Neither annotator has seen detector output on these
repositories.

### 9.6 The gate

> Profile `holdout4`: **PASS iff the 95% Wilson upper bound of the FP share over the 120 records of
> round 4, main reading, is ≤ 0.40.**

Round 4 alone, not pooled: at most 37 FP (0.396; 38 gives 0.405). Reported beside it: exact and
near, strict, codex, and the design-effect interval at ρ = 0.10 and 0.20. PASS: the README reports
round 4. RED: §5.4 applies and the owner decides the status of `TPX003`. Committed: results and
verdicts in `annotations.md` §12; runs and artifacts stay in the PR.

### 9.7 Beside the gate: what #98–#100 removed

Not a criterion. A baseline cluster is **removed** when none of its members' `(path, line)` appears
in any cluster of the gated run. Draw 40 removed clusters round-robin over the repositories, each in
`(path, line)` order. Before labelling, the 120 of §9.4, sorted by `(population, repository, path,
line)`, and the 40 in draw order are shuffled together with `random.Random(20261206).shuffle`, so
neither annotator knows a record's set. Reported: the FP share of the 40 with its Wilson interval;
clusters removed and changed; and the baseline's estimated FP share
`(N_gated × FP_gate / 120 + N_removed × FP_removed / 40) / (N_gated + N_removed)`, a changed
cluster counting as gated.

## 10. Amendment 6 — the corpus grew to ten

`corpus.lock` now pins ten repositories. Filter 1 of §2 compares against §1, which names six; from
here on it also excludes `Significant-Gravitas/AutoGPT`, `run-llama/llama_index`, `django/django`,
`scikit-learn/scikit-learn` and every repository of their owners (`Significant-Gravitas`,
`run-llama`, `django`, `scikit-learn`). None appears in a pool drawn so far, so no earlier round
changes. They supplied 34 of the 60 comments that lowered the `TPX001` default, so they are calibration data.

## 11. Amendment 7 — round 5

Written and pushed before any repository below was cloned, with rounds 1–4 as development data. The
threshold stays 0.40 and the rule §4.

### 11.1 Population

Entries 1–14 are §9.2's 21–34, which no round has scanned. Six more come from §9.2's query re-run on
2026-12-10 with `stars:>1000 pushed:>2026-09-11` (236 returned), filters 1–7 with filter 7 covering
both pools, the first six in ASCII order. `TokenRhythm/opensquilla`, §3.0.1's entry 38 under a new
owner, is dropped. No substitution. Entries (order, clone URL, resolved SHA, licence, `.py` files):
`preregistration.json` `pools["11.1"]`.

### 11.2 Detector, draw and runs

`3db9200`, `cargo build --release --locked`, macOS arm64, binary sha256
`6304ee0c6820f51a94b7e738bd3e360da2c05f45b35632c0e944251683460713`. Each run is `tooprolix check
NN-<repo> --format json` from the checkout root. Draw and run health as §9.4: 90 exact and 30 near.

### 11.3 Annotation and the gate

§4 with the readings of §9.5. Claude labels, codex re-labels blind, and the owner settles
disagreements before anything is counted. Profile `holdout5`: **PASS iff the 95% Wilson upper bound
of the FP share over the 120 records of round 5, main reading, is ≤ 0.40**, at most 37 FP, reported
as §9.6. PASS: `TPX003` leaves preview. RED: §5.4 applies.

## 12. Amendment 8 — round 6

Written and pushed before any repository below was cloned, with rounds 1–5 as development data
(round 5 is RED, `annotations.md` §14.1). The threshold, the Wilson criterion over 120 records and §4
stay. Two things change before the data: the draw order (§12.2) and one reading (§12.3).

### 12.1 Population

§11.1's query re-run on 2026-12-12 with `stars:>1000 pushed:>2026-09-13`: 240 returned; filter 1
−4, filter 7 −83 (every repository §3.0.1, §9.2 and §11.1 list, compared by GitHub id so that a
transferred one is caught, and every repository of their owners), filter 4 −36, filters 2, 3 and 5
−0, filter 6 −63 before the twentieth. ASCII order on the clone URL, the first 20 that pass, no
substitution. Entries: `preregistration.json` `pools["12.1"]`.

### 12.2 Detector, draw and runs

As §11.2. Checkouts are blobless and sparse (`*.py`, `*.pyi`, `.gitattributes`, `.gitignore`,
`pyproject.toml`); a run that skips more than 1% of its files is reported and left out, with no
substitution. 90 exact and 30 near as §9.4, but **each repository's pool is shuffled first**:
`sample_clusters.round_robin(..., seed=20261212)` shuffles the `(path, line)`-ordered pool with
`random.Random(f"20261212/{repo}")`. In `(path, line)` order a large repository is represented by
the directory that sorts first: in round 5 all nine OpenContracts records came from `config/` and
all nine cognee records from `cognee-connectors/`, which an independent review found after the
result. The size stays 120: the owner declined a larger sample chosen after a red result. With
independent records the gate passes a true FP share of 0.30 with probability 0.62, 0.325 with 0.39
and 0.40 with 0.024.

### 12.3 Annotation

§4, the readings of §9.5 and a fourth, which the owner applied to R5-33, 44, 100, 102 and 114:

4. **A generated file is not where the fix goes.** A member in a file whose opening lines declare it
   generated (`generated`, `do not edit`) is set aside; the cluster is TP only if the remaining
   members satisfy §4.

Round 5 is not re-labelled (§5.4). The annotators get §4, §9.5 and this section verbatim and the
records, nothing else. Claude subagents label in shuffled order; codex (`gpt-6.3-astra`, high)
re-labels blind. A disagreement reaches the owner as the record with both readings, never with a
count, and `classification.py` counts only after the last one is settled.

### 12.4 The gate

Profile `holdout6`: **PASS iff the 95% Wilson upper bound of the FP share over the 120 records of
round 6, main reading, is ≤ 0.40**, at most 37 FP, reported as §9.6. PASS: `TPX003` leaves preview.
RED: §5.4 applies. As registered, round 6 was the last; §13 withdraws that. Committed: results in
`annotations.md`, run pins in the profile, the artifact in a commit the next one reverts.

## 13. Amendment 9 — later rounds stay open (2026-12-12)

Written after round 6's result (RED, `annotations.md` §14.2). The owner withdraws §12.4's "the last
round": rounds 1–6 are development data (§5.4), and a later round needs its own amendment, naming
its detector commit, a fresh pool and its gate, pushed before any of its repositories is cloned.
`TPX003` stays in preview until such a round passes.

## 14. Amendment 10 — round 7

Written and pushed before any repository below was cloned; rounds 1–6 are development data. **The
detector reports less on purpose**: copies that are all public docstrings over different code, files
whose header says generated, and one-line banners are out (`docs/rules-and-configuration.md`). On the
labelled clusters of rounds 4–6 `main` still emits, FP go from 108/319 to 54/244, TP from 211 to 190.

* **Pool:** §12.1's query on 2026-12-22, `stars:>500 pushed:>2026-09-23` (`>1000` leaves 13), 373
  returned; filters 1 −4, 7 −110, 2 −3, 4 −62, 3 and 5 −0; first 20 in ASCII order, `pools["14.1"]`.
* **Detector:** `7e5caa8`, built as §11.2, sha256 `798460c39a01b624b1886406e5ba957ca9047d9ac7436db3cf940b7df3313ab0`.
* **Draw, runs, annotation:** as §12.2 and §12.3, seed `20261222`; 90 exact and 30 near are minima too.
* **Gate, `holdout7`:** PASS iff both hold. (a) §12.4's bound, at most 37 FP of 120. (b) At least 0.80
  of `4c40514`'s TPs kept: 40 clusters it alone emits (§9.7's test) are drawn with the same seed and
  labelled among the 120; kept = `N·TP/120 / (N·TP/120 + M·TP_removed/40)`, `N` emitted, `M` removed.
* PASS: `TPX003` leaves preview. RED: §5.4 applies.
