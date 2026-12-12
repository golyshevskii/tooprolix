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
| amendment 7 | round 5 on the rest of the pool (§11) | the commit that adds it |

Amendments 1–3 are in `refs/pull/30/head`, amendment 4 in `refs/pull/93/head`. This file was
condensed on 2026-12-06 without changing a rule; the full text before that is at `eb8651e`.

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

| order | clone URL | resolved SHA | licence | `.py` |
| --- | --- | --- | --- | --- |
| 1 | `https://github.com/EverMind-AI/Raven.git` | `16bdca7d1989e38b1b8bf18fa4e5586991e6817f` | Apache-2.0 | 855 |
| 2 | `https://github.com/GetStream/Vision-Agents.git` | `9f2eba647f40c5c3efe20943a2018d8b44bd0d6c` | Apache-2.0 | 537 |
| 3 | `https://github.com/Graphify-Labs/graphify.git` | `ecfcd160d56b420eb8241430fa7b5b1951c7829f` | Apache-2.0 | 274 |
| 4 | `https://github.com/HKUDS/DeepTutor.git` | `740ec413a0ce56145ef02d63e181715d207b8b11` | Apache-2.0 | 1027 |
| 5 | `https://github.com/HKUDS/nanobot.git` | `6a1a45d07a6de420ba87c419ae30fcb4af76d4d0` | MIT | 617 |
| 6 | `https://github.com/K-Dense-AI/claude-scientific-writer.git` | `43aaecd6a24bb949b5c5c5b7e7105963e1abd53e` | MIT | 506 |
| 7 | `https://github.com/Klavis-AI/klavis.git` | `45c9f7da83d1cf43f7429b96f9c8e8153542ea1e` | Apache-2.0 | 636 |
| 8 | `https://github.com/MemMachine/MemMachine.git` | `a681abf9623299bba8ad931e5d9af02fb6ef0997` | Apache-2.0 | 475 |
| 9 | `https://github.com/MervinPraison/PraisonAI.git` | `688d76a18f344e91077e8c94314fa44d699fe2ab` | MIT | 4270 |
| 10 | `https://github.com/NVIDIA/skills.git` | `17d96f116344cf662a658370a31582d3633d95c8` | Apache-2.0 | 335 |
| 11 | `https://github.com/NousResearch/hermes-agent.git` | `14abd64b00bbd5d0f2d6207d21ce50e2c36141c8` | MIT | 3658 |
| 12 | `https://github.com/Ontos-AI/knowhere.git` | `e0bbc899ab77168154d05184e4e835e2a6069393` | Apache-2.0 | 624 |
| 13 | `https://github.com/Project-N-E-K-O/N.E.K.O.git` | `e4501bdf6aa782b0b1fba737fd6ecb4df558e93b` | Apache-2.0 | 2543 |
| 14 | `https://github.com/SolaceLabs/solace-agent-mesh.git` | `00d3417e4a299cb40cc528bf4dc48fce833d4649` | Apache-2.0 | 974 |
| 15 | `https://github.com/ag-ui-protocol/ag-ui.git` | `bb1c2afddb4880309879b9564cfb3a635a5da4eb` | MIT | 441 |
| 16 | `https://github.com/agentscope-ai/ReMe.git` | `f3d32e203d846be1244cde3a12638b2aba74c5ac` | Apache-2.0 | 272 |
| 17 | `https://github.com/agentuniverse-ai/agentUniverse.git` | `254ecd280f54c2d2de654bbe5373e9f947d2dedf` | Apache-2.0 | 1758 |
| 18 | `https://github.com/agno-agi/agno.git` | `7c68873c1357321a5152397c8ab4fb8b3f587bba` | Apache-2.0 | 4295 |
| 19 | `https://github.com/airweave-ai/airweave.git` | `1ebe1af2dbfb90f3334410721e69997e4f02b320` | MIT | 1523 |
| 20 | `https://github.com/browser-use/browser-use.git` | `f0aa3a8bb03779c71a5aa262d389e3bfe6b77cdc` | MIT | 370 |
| 21 | `https://github.com/bytedance/deer-flow.git` | `150f7740c703292a154762f3a71aa9e18d17bda3` | MIT | 1078 |
| 22 | `https://github.com/datachain-ai/datachain.git` | `1955f8e5b31b3bd49ba57e454c96af3336ee6339` | Apache-2.0 | 438 |
| 23 | `https://github.com/e2b-dev/E2B.git` | `4a2571d321879b4d29b9d8a73bcea56935bd6cdb` | Apache-2.0 | 446 |
| 24 | `https://github.com/emcie-co/parlant.git` | `ea737442b8ae65854a842542e544fbe7e6144bad` | Apache-2.0 | 298 |
| 25 | `https://github.com/foryourhealth111-pixel/Vibe-Skills.git` | `f627ab556f8761c4d29874a896b0cfdb71278478` | Apache-2.0 | 676 |
| 26 | `https://github.com/google/adk-python.git` | `fa31b6ca9886eb48b9ac9c0dfe4f70c4443e1488` | Apache-2.0 | 1702 |
| 27 | `https://github.com/gptme/gptme.git` | `2b7d7720166873e223573af7e59ee5a6edc5b2f1` | MIT | 785 |
| 28 | `https://github.com/jeremylongshore/claude-code-plugins-plus-skills.git` | `b3855fa42128c0b2313374e5cf30d34144d202ca` | MIT | 947 |
| 29 | `https://github.com/julep-ai/julep.git` | `fc74d079a18c8124b2627ca4717f5a9c269267db` | Apache-2.0 | 478 |
| 30 | `https://github.com/letta-ai/letta.git` | `b76da9092518cbaa2d09042e52fdcbde69243e18` | Apache-2.0 | 878 |
| 31 | `https://github.com/mem0ai/mem0.git` | `74f6dc6f0d60906c4babf762fc8d14b7169c196c` | Apache-2.0 | 362 |
| 32 | `https://github.com/microsoft/agent-governance-toolkit.git` | `c38d90ae5ae11ad9635cee876763dcb49dd0f3e4` | MIT | 1879 |
| 33 | `https://github.com/microsoft/apm.git` | `634f7b603a8c827ab5c2a7c776ba2e470b1303eb` | MIT | 1596 |
| 34 | `https://github.com/mukul975/Anthropic-Cybersecurity-Skills.git` | `673da1f3b0b7be34ffc9624ef3858fe45f1c3bed` | Apache-2.0 | 1094 |
| 35 | `https://github.com/nesquena/hermes-webui.git` | `0a401597594575d5650a755d1228b7de5a87544e` | MIT | 1390 |
| 36 | `https://github.com/neuml/txtai.git` | `8362110c6428305c4b65a3283731a1239cfd1632` | Apache-2.0 | 378 |
| 37 | `https://github.com/omnigent-ai/omnigent.git` | `249f1eb6a8d2b96b44559b813a0c88e073beaced` | Apache-2.0 | 2115 |
| 38 | `https://github.com/opensquilla/opensquilla.git` | `f662be398b6b0b44034906070735cbba1651a2ba` | Apache-2.0 | 2275 |
| 39 | `https://github.com/potpie-ai/potpie.git` | `b5a677429481e0c93faa9841a9d9ce02ced95e35` | Apache-2.0 | 773 |
| 40 | `https://github.com/rohitg00/ai-engineering-from-scratch.git` | `7157ca74a135fad2165f680ec4b4e592f075ec21` | MIT | 604 |
| 41 | `https://github.com/sickn33/agentic-awesome-skills.git` | `ad3549b200584deb0c21eb7a05bc93d4fdc3714d` | MIT | 2120 |
| 42 | `https://github.com/strands-agents/harness-sdk.git` | `4433e9a394f2c4a0c51c6cacfec0f47bc978df94` | Apache-2.0 | 669 |
| 43 | `https://github.com/topoteretes/cognee.git` | `88aa09b4e3289e3dbf12c0c090080920816e2fb7` | Apache-2.0 | 1897 |
| 44 | `https://github.com/truera/trulens.git` | `10a071b9a03a6130784b861fe15aff0531cc87c9` | MIT | 504 |
| 45 | `https://github.com/zhayujie/CowAgent.git` | `9ef066c0029b2be4536ce09e39fa4a7e8d24a5ce` | MIT | 344 |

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

| order | clone URL | resolved SHA | licence | `.py` |
| --- | --- | --- | --- | --- |
| 1 | `https://github.com/Alpha-Dojo/DojoAgents.git` | `b6360ca510fbce05a5c5ff8ff668ce9c969b6dad` | Apache-2.0 | 693 |
| 2 | `https://github.com/ApodexAI/FrontierAgent.git` | `0991a7a9f8cb39ad43939aa6fa8a039226a04ef1` | Apache-2.0 | 573 |
| 3 | `https://github.com/HarnessRouter/harnessrouter.git` | `584e08290beec6ea3deee308607e362e85a9052f` | Apache-2.0 | 574 |
| 4 | `https://github.com/Human-Agent-Society/reef.git` | `cc8ba74be31b56f22319967ca99b0dd9cff248f7` | Apache-2.0 | 1441 |
| 5 | `https://github.com/LeoYeAI/agent-master-skills.git` | `16df02a4fd2916ebd862a1a151521245a2b64153` | MIT | 4447 |
| 6 | `https://github.com/Leonxlnx/earshot.git` | `7a7f7c5c70d4a763a1eca4b3666af7c77e313f97` | MIT | 254 |
| 7 | `https://github.com/OpenByteInc/QuantDinger.git` | `08da2f48bcc63e82d22f8a1c95fee007ef9318e4` | Apache-2.0 | 1753 |
| 8 | `https://github.com/Osmantic/ODS.git` | `cc2dd82f73eba9fbf29c0297e2b1f6f6f6280334` | Apache-2.0 | 1443 |
| 9 | `https://github.com/TencentCloud/Octop.git` | `1fad07515d1be6494ed4870f2bff39d9e7a47a16` | MIT | 1460 |
| 10 | `https://github.com/davila7/claude-code-templates.git` | `28ca40e4858b33fd711d7765e0ea174e3d1e6f7c` | MIT | 918 |
| 11 | `https://github.com/deepset-ai/haystack.git` | `9ed16e372d84b4f4238b438a81b8ccc36a1a8eea` | Apache-2.0 | 586 |
| 12 | `https://github.com/doobidoo/mcp-memory-service.git` | `98f52786ad0f679232346b6ebff05f8c02149c27` | Apache-2.0 | 1057 |
| 13 | `https://github.com/earthtojake/text-to-cad.git` | `93bdb1a43b705e9964408848d7f11b94f421b433` | MIT | 1312 |
| 14 | `https://github.com/future-agi/future-agi.git` | `8b5be542834dd1faec5310dd847d3ca548d53107` | Apache-2.0 | 6605 |
| 15 | `https://github.com/hummingbot/hummingbot.git` | `3351adad0a09f6a57a202219d3e52fe794672421` | Apache-2.0 | 1671 |
| 16 | `https://github.com/kirodotdev/KiroCrew.git` | `f0d6b60f21bab7f782c1668c70a940d7fb759f72` | Apache-2.0 | 15389 |
| 17 | `https://github.com/loopx-project/loopx.git` | `449634ba73b3f99cbc197667f7b1fe78d9dbe521` | Apache-2.0 | 4238 |
| 18 | `https://github.com/moorcheh-ai/memanto.git` | `83f80afe0a5748ab4fbf0b766d0e7777ca1b6cb4` | Apache-2.0 | 421 |
| 19 | `https://github.com/pipeshub-ai/pipeshub-ai.git` | `3d90f0522eff014b6c7f245974849f2eb87ab6af` | Apache-2.0 | 12161 |
| 20 | `https://github.com/reacher-z/Awesome-REA.git` | `361fac34d4b94d505939cf2dd9739b22304e00f2` | MIT | 319 |
| 21 | `https://github.com/rocketride-org/rocketride-server.git` | `69abf1c763072b85c147f6420224f5eaf9bc20ba` | MIT | 1915 |
| 22 | `https://github.com/scenario-labs/skills.git` | `90a863e445c8db41c580fd489842c4e905474efe` | MIT | 453 |
| 23 | `https://github.com/sickn33/agentic-awesome-skills.git` | `87b76a6084fa1f194041f2bf931451a248c8a662` | MIT | 2564 |
| 24 | `https://github.com/simular-ai/Agent-S.git` | `bb92b855e102dbe1bcaeee27400df5bf685b358d` | Apache-2.0 | 267 |
| 25 | `https://github.com/stickerdaniel/linkedin-mcp-server.git` | `db991498145c617ac23da8322ae31e7d1bb4fc1c` | Apache-2.0 | 390 |
| 26 | `https://github.com/topoteretes/cognee.git` | `351fc3274bd7697307e5caec3cd487fdcac62329` | Apache-2.0 | 3966 |
| 27 | `https://github.com/truera/trulens.git` | `89ae5cdfc5493d66c0aa34d08263f8a9d6615524` | MIT | 660 |
| 28 | `https://github.com/trustgraph-ai/trustgraph.git` | `7e876e145a8c08d7d63602f49e5e060c7c122975` | Apache-2.0 | 1208 |
| 29 | `https://github.com/uber/ADR.git` | `6b33dffecd719708c435f772c9e93f1210944e31` | Apache-2.0 | 449 |
| 30 | `https://github.com/unclecode/crawl4ai.git` | `4e4bab5d44a7557eb403f137ec589833368a3e38` | Apache-2.0 | 543 |
| 31 | `https://github.com/vstorm-co/full-stack-ai-agent-template.git` | `d8db8207a8dd1f7e4ff018948f1f252781865349` | MIT | 392 |
| 32 | `https://github.com/xerrors/Yuxi.git` | `eaee97be12026a6f59eb00b6792862b3bcc83b1f` | MIT | 872 |
| 33 | `https://github.com/yaojingang/yao-meta-skill.git` | `49ce5f23269a1ca14009cc1baac0b3cc6d5787ea` | MIT | 264 |
| 34 | `https://github.com/zhayujie/CowAgent.git` | `a83d4f7b690da26905a0a1f54ebc8bf6e51b3e52` | MIT | 1303 |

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

Written and pushed before any repository below was cloned. Visible then: the verdicts of rounds 1–4
and the detector changes they shaped, which make those records development data. The threshold stays
0.40 and the rule stays §4.

### 11.1 Population

Entries 1–14 are §9.2's 21–34 at their pinned SHAs, which no round has scanned. Six more come from
the query of §9.2 re-run on 2026-12-10 with `stars:>1000 pushed:>2026-09-11`: 236 repositories
returned, filters 1–7 applied with filter 7 covering both pools, the first six in ASCII order that
§9.2 does not list. `TokenRhythm/opensquilla` is §3.0.1's entry 38 under a new owner and is dropped.
No substitution.

| order | clone URL | resolved SHA | licence | `.py` |
| --- | --- | --- | --- | --- |
| 1 | `https://github.com/rocketride-org/rocketride-server.git` | `69abf1c763072b85c147f6420224f5eaf9bc20ba` | MIT | 1915 |
| 2 | `https://github.com/scenario-labs/skills.git` | `90a863e445c8db41c580fd489842c4e905474efe` | MIT | 453 |
| 3 | `https://github.com/sickn33/agentic-awesome-skills.git` | `87b76a6084fa1f194041f2bf931451a248c8a662` | MIT | 2564 |
| 4 | `https://github.com/simular-ai/Agent-S.git` | `bb92b855e102dbe1bcaeee27400df5bf685b358d` | Apache-2.0 | 267 |
| 5 | `https://github.com/stickerdaniel/linkedin-mcp-server.git` | `db991498145c617ac23da8322ae31e7d1bb4fc1c` | Apache-2.0 | 390 |
| 6 | `https://github.com/topoteretes/cognee.git` | `351fc3274bd7697307e5caec3cd487fdcac62329` | Apache-2.0 | 3966 |
| 7 | `https://github.com/truera/trulens.git` | `89ae5cdfc5493d66c0aa34d08263f8a9d6615524` | MIT | 660 |
| 8 | `https://github.com/trustgraph-ai/trustgraph.git` | `7e876e145a8c08d7d63602f49e5e060c7c122975` | Apache-2.0 | 1208 |
| 9 | `https://github.com/uber/ADR.git` | `6b33dffecd719708c435f772c9e93f1210944e31` | Apache-2.0 | 449 |
| 10 | `https://github.com/unclecode/crawl4ai.git` | `4e4bab5d44a7557eb403f137ec589833368a3e38` | Apache-2.0 | 543 |
| 11 | `https://github.com/vstorm-co/full-stack-ai-agent-template.git` | `d8db8207a8dd1f7e4ff018948f1f252781865349` | MIT | 392 |
| 12 | `https://github.com/xerrors/Yuxi.git` | `eaee97be12026a6f59eb00b6792862b3bcc83b1f` | MIT | 872 |
| 13 | `https://github.com/yaojingang/yao-meta-skill.git` | `49ce5f23269a1ca14009cc1baac0b3cc6d5787ea` | MIT | 264 |
| 14 | `https://github.com/zhayujie/CowAgent.git` | `a83d4f7b690da26905a0a1f54ebc8bf6e51b3e52` | MIT | 1303 |
| 15 | `https://github.com/Cygnux-Labs/Tracekit.git` | `6f735e7734f0ef10858f3c6b83bb6bfbdc4284d6` | MIT | 571 |
| 16 | `https://github.com/Jwuthri/Tracely-ai.git` | `8afc8e57ed3c5d2135d2e37a063d32d751d478a0` | MIT | 432 |
| 17 | `https://github.com/Mcp-Brasil/mcp-brasil.git` | `2efb258370b125bbf190884283ae10f209b9d335` | MIT | 842 |
| 18 | `https://github.com/NVIDIA-NeMo/Gym.git` | `db6930ec67e11b9464352d9fc4ba68137ee80e38` | Apache-2.0 | 5980 |
| 19 | `https://github.com/Nimbleway/webrouter.git` | `5a3d648a88b6ea707609e8b2b8cd6aeb29e0c3c6` | Apache-2.0 | 1172 |
| 20 | `https://github.com/Open-Source-Legal/OpenContracts.git` | `d4bf8eb555f27c34727f572223a611e9e3cbdc8d` | MIT | 1702 |

### 11.2 Detector, draw and runs

`3db9200`, `cargo build --release --locked`, macOS arm64, binary sha256
`6304ee0c6820f51a94b7e738bd3e360da2c05f45b35632c0e944251683460713`. Each run is `tooprolix check
NN-<repo> --format json` from the checkout root. Draw and run health as §9.4: 90 exact and 30 near.

### 11.3 Annotation

§4 with the three readings of §9.5. Claude labels, codex re-labels blind, the owner settles
disagreements before anything is counted, and both readings are recorded.

### 11.4 The gate

> Profile `holdout5`: **PASS iff the 95% Wilson upper bound of the FP share over the 120 records of
> round 5, main reading, is ≤ 0.40.**

At most 37 FP. Reported beside it as §9.6. PASS: `TPX003` leaves preview. RED: §5.4 applies and the
rule stays in preview. Committed: results and verdicts in `annotations.md`; runs and artifacts stay
in the PR.

## 12. Amendment 8 — round 6, the last

Written and pushed before any repository below was cloned. Visible then: the verdicts of rounds 1–5
(round 5 is RED, `annotations.md` §14) and the detector changes they shaped. The threshold stays 0.40,
the criterion the Wilson upper bound over 120 records, and the rule §4. Two things change, both
before the data: the order in which each repository's findings are drawn (§12.2), and a reading the
owner applied while settling round 5 is written down (§12.3).

### 12.1 Population

The query of §11.1 re-run on 2026-12-12 with `stars:>1000 pushed:>2026-09-13`: 240 returned. Filters
1–6 apply, filter 5 counted from 2026-12-12. Filter 7 excludes every repository §3.0.1, §9.2 and
§11.1 list, compared by GitHub repository id so that a transferred one is caught, and every
repository of their owners. Ordered ASCII ascending on the clone URL; filter 6 is checked in that
order, and the first 20 that pass are round 6. No substitution.

| stage | repositories |
| --- | --- |
| returned by the query | 240 |
| filter 1 | −4 |
| filter 7 | −83 |
| filter 4 | −36 |
| filters 2, 3, 5 | −0 |
| filter 6, before the twentieth | −63 |
| **round 6** | **20** |

| order | clone URL | resolved SHA | licence | `.py` |
| --- | --- | --- | --- | --- |
| 1 | `https://github.com/OpenAdaptAI/OpenAdapt.git` | `dcea11fcc55826d11fdd183fd431385553578983` | MIT | 4005 |
| 2 | `https://github.com/PrismorSec/prismor.git` | `445b0703c59d75e575d0efa5c2db527f481da379` | Apache-2.0 | 800 |
| 3 | `https://github.com/TIGER-AI-Lab/WebsiteBench.git` | `073bdea2de81b0e74a4314ba615f840a16931cc9` | Apache-2.0 | 2147 |
| 4 | `https://github.com/XiaoLuoLYG/GOD.git` | `f7eea84fb3a5393fe60c031a652409fdbc28fac8` | Apache-2.0 | 3012 |
| 5 | `https://github.com/agentlas-ai/Agentlas-OS.git` | `53129ba36b6d5900c9459bec61d3909a70750e84` | Apache-2.0 | 715 |
| 6 | `https://github.com/agents-universe/agents-universe.git` | `0d7370e487f324113baf9c8d49628ebfc01488dc` | Apache-2.0 | 494 |
| 7 | `https://github.com/apecloud/ApeRAG.git` | `8668010b5227d1bdccc63e3709a53afda19f9227` | Apache-2.0 | 350 |
| 8 | `https://github.com/awslabs/cli-agent-orchestrator.git` | `6673446e63625386fd551c8dd0843e9b4f995525` | Apache-2.0 | 1545 |
| 9 | `https://github.com/blogminhquy/javis-os.git` | `838ea70c983f2f94307168ab07bb11d76cb4e122` | MIT | 2120 |
| 10 | `https://github.com/cognizant-ai-lab/neuro-san-studio.git` | `7ee7924fd9b73311e8523bd29885300e388929af` | Apache-2.0 | 500 |
| 11 | `https://github.com/cuga-project/cuga-agent.git` | `1d8a947281bffed446b96fee0492b1f6121063ff` | Apache-2.0 | 1233 |
| 12 | `https://github.com/dagoSte/squadra.git` | `ed4ab8acb7a2b2814a3bf3f28b882cfdb8a61266` | MIT | 383 |
| 13 | `https://github.com/dimensionalOS/dimos.git` | `389692364c52763e9bb360c2bc22d5f5d66bf50c` | Apache-2.0 | 2201 |
| 14 | `https://github.com/droidrun/mobilerun.git` | `5b93756c2e3cfa8ddb70d7f424094d4b85826321` | MIT | 427 |
| 15 | `https://github.com/fancyboi999/ai-engineering-from-scratch-zh.git` | `b7f2110bc56b6439e4612dc2189521408c0a0a1e` | MIT | 2137 |
| 16 | `https://github.com/fetchai/innovation-lab-examples.git` | `ebc730e42e56afd553abd0c67d6ce5a932cb1908` | MIT | 594 |
| 17 | `https://github.com/ffroliva/gflow-cli.git` | `956097e4bacdd943416d9d411b844eabf8d1fc2b` | MIT | 1365 |
| 18 | `https://github.com/hardness1020/learn-agent-architecture.git` | `0bdbc6e2a24d35dd5aaaefa10ef2c5868c90d7dd` | MIT | 327 |
| 19 | `https://github.com/img2threejs/img2threejs.git` | `fe2b55080d5413cfd7adfa46168e8afca69e493a` | Apache-2.0 | 372 |
| 20 | `https://github.com/mims-harvard/ToolUniverse.git` | `2eb7385fa5242c789f5f3600f2a0866b64225cf8` | Apache-2.0 | 6226 |

### 12.2 Detector, draw and runs

Detector, build and runs as §11.2: `3db9200`, binary sha256
`6304ee0c6820f51a94b7e738bd3e360da2c05f45b35632c0e944251683460713`. Checkouts are blobless and
sparse: `*.py`, `*.pyi`, `.gitattributes`, `.gitignore` and `pyproject.toml`, all the detector reads.
A run that skips more than 1% of its files is not a measurement: it is reported and left out of the
draw, with no substitution.

90 exact and 30 near, round-robin over the repositories as §9.4, except that **each repository's
pool is shuffled before the round-robin**: `sample_clusters.round_robin(..., seed=20261212)` takes
the pool in `(path, line)` order and shuffles it with `random.Random(f"20261212/{repo}")`.

In `(path, line)` order a large repository is represented by the directory that sorts first. In
round 5 all nine OpenContracts records came from `config/` (32 of its 140 clusters) and all nine
cognee records from `cognee-connectors/` (14 of 595). An independent review found this after round
5's result; which way the shuffle moves a fresh round is not known. The size stays 120: the owner
declined a larger sample chosen after a red result. Assuming independent records, this gate passes a
detector whose true FP share is 0.30 with probability 0.62, 0.325 with 0.39, and 0.40 with 0.024.

### 12.3 Annotation

§4 with the three readings of §9.5 and a fourth, which the owner applied to R5-33, R5-44, R5-100,
R5-102 and R5-114 while settling round 5:

4. **A generated file is not where the fix goes.** A member in a file whose opening lines declare it
   generated (`generated`, `do not edit`) is set aside; the cluster is TP only if the remaining
   members satisfy §4.

R5-1 and R5-3, in the same files, were labelled TP before this reading was written; round 5 is not
re-labelled (§5.4).

The annotators get §4, §9.5 and this section verbatim and the records, nothing else: no threshold,
no count, no earlier verdict. Claude subagents label in shuffled order; codex (`gpt-6.3-astra`,
high) re-labels blind. A disagreement reaches the owner as the record with both readings and their
reasons, never with a count or a total, and `classification.py` counts only after the last one is
settled. Both readings are recorded.

### 12.4 The gate

> Profile `holdout6`: **PASS iff the 95% Wilson upper bound of the FP share over the 120 records of
> round 6, main reading, is ≤ 0.40.**

At most 37 FP. Reported beside it as §9.6. Round 6 is the last round of this gate. PASS: `TPX003`
leaves preview in the release that ships `3db9200`. RED: §5.4 applies, `TPX003` stays in preview,
and no round 7 is run. Committed: results and verdicts in `annotations.md`; the runs' pins in the
profile, the artifact in a commit the next one reverts.

## 13. Amendment 9 — later rounds stay open (2026-12-12)

Written after round 6's result. The owner withdraws §12.4's "Round 6 is the last round of this gate"
and "no round 7 is run". Round 6's verdict stands, RED (`annotations.md` §15), and so does §5.4:
rounds 1–6 are development data. A later round needs its own amendment, naming its detector commit,
a fresh pool and its gate, pushed before any of its repositories is cloned. `TPX003` stays in
preview until such a round passes.
