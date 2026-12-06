# Pre-registration — the anti-false-positive gate

**Status: PRE-REGISTERED.** Both owner decisions of §0 are closed, and the commits carrying them
reached `origin` before `tooprolix check` was run against any candidate repository. AC2's proof is
that commit order on the remote, not a sentence in a report.

**Two amendments have been made since, both append-only, both dated, and both written while only
cluster *counts* were visible and no finding had been judged TP or FP:** Amendment 1 replaced a
hand-assembled candidate pool with a pinned query (§3), and **Amendment 2 replaced the sampling
design (§5.0)**. Superseded text is marked in place and kept. The threshold, the denominator, the
annotation rule and the two-class rule have never been amended.

**Amendment 4 (2026-12-05, §8)** adds a second round of ten repositories and compares the 95%
Wilson upper bound over both rounds pooled.

**Amendment 5 (2026-12-06, §9)** grades the detector after #98–#100 on 20 repositories of a fresh
pool, 120 records, with three annotation readings fixed before the data.

Task: `close-anti-fp-gate-with-public-reference`. Rule of record: EPIC.md Decisions #16 (what counts
as a finding) and #17 (what the gate measures).

---

## 0. Open decisions — this file is not pre-registered until these are closed

### 0.1 CLOSED — the threshold is 0.40, judged on the main reading

> **THRESHOLD = `0.40`**

**Decided by the owner, 2026-07-30, before the detector had seen the holdout.** The commit that
carries this number is on `origin` ahead of any clone or scan of a pool repository, and that order —
not this sentence — is the evidence.

The gate is **green** iff the primary rate of §5 is **≤ 0.40**, and **red** otherwise. One number,
one comparison, no second criterion.

**The primary rate is the FP share under the MAIN reading** — boundary clusters (a summary line that
is byte-identical rather than a per-callable template) count as findings when a canonical owner can
be named. The **strict** reading, which counts every such cluster as a false positive, is reported
beside it as a band and is **not** the number compared to the threshold. This matches how
`annotations.md` §1.4 and §1.5 already report, so the holdout figure is comparable with them.

**Why 0.40 and not a rounder, safer number.** The calibration dry run on the fixed detector measured
0.367 combined under the main reading. 0.40 sits just above it, so the outcome is not predetermined
in either direction: at n=40 the holdout's own interval is about ±0.15 and it can genuinely land on
either side. A threshold of 0.60 would have passed under both readings' point estimates, which is
not a gate; a threshold of 0.30 would have pre-registered a near-certain failure, which is not a
test. **A roughly even chance of red is the property being bought here, and it is deliberate.**

If it comes back red, §7's stopping rule applies without amendment: report the numbers and stop.
Publication waits for a task that closes the templated-summary class — which supplied 7 of the 12
false positives the dry run saw — and not for a revised threshold.

Everything the dry runs of `corpus/annotations.md` §4 and §5 measured is input to this choice and is stated
there with their intervals — including the fact that the exact half of the population had never been
measured before and came out, on the fixed detector, at 0.450 (0.258 – 0.658) under the stated reading and 0.750
(0.531 – 0.888) under the strict one.

### 0.2 CLOSED — the labelled set is the pre-registered sample of 40

**Decided by the owner, 2026-07-30.** AC5's "разметка **каждой** сырой находки" and ToDo 3's fixed
sample size of 40 could not both hold on a repository that emits hundreds of clusters. It is
resolved in favour of the sample: **the 40 drawn findings each carry exactly one class; the emitted
population is declared but not individually labelled.**

**Why this does not reopen the Decisions #17 loophole.** That loophole is a *selection* effect — a
baseline taken before annotation decides what gets annotated, so the findings themselves choose
whether they are counted. Here nothing about a finding influences whether it is drawn: the 40 are
selected by §5.2's rule, which is fixed in this file **before the run exists**, and which reads only
the findings' own addresses `(path, line)` and their near/exact half. An annotator who dislikes a
finding cannot keep it out of the sample, and one who likes it cannot pull it in.

**What the artifact must therefore carry**, and `corpus/classification.py` enforces the shape:

* the **full emitted population** — every run's SHA-256 and its `TPX003` cluster count, near and
  exact — so the denominator the sample estimates is on the record;
* the **draw declaration** (`population`, `per_repo`, `limit`), from which `verify()` re-derives
  exactly which 40 were drawn and fails if the artifact's rows are not that set;
* one class per drawn finding, `TP` or `FP`, and nothing in between.

The unlabelled remainder is therefore **visible and countable** rather than silently absent: a
reader can see that N clusters were emitted, 40 were labelled, and precisely which 40. Adding a
third class for the remainder remains **not** an option — Decisions #17 closed that by name.

---

## 1. The population, and why none of the corpus repositories can be in it

**Target population:** public open-source Python agent / LLM-framework repositories — the same
population `corpus/corpus.lock` describes as what the tool is aimed at ("OSS agent frameworks — the
population the tool is aimed at: prose largely written and rewritten by coding agents").

**AC7 — the six pinned corpus repositories are excluded, by name, because they calibrated the
detector.** The 150 / 200 word limits and the 0.75 Jaccard threshold were measured on these and only
these (`corpus/REPORT.md`), so a false-positive share taken on any of them describes the tuning set:

| excluded | reason |
|---|---|
| `openai/openai-agents-python` | in `corpus.lock`; calibrated the thresholds |
| `crewAIInc/crewAI` | in `corpus.lock`; calibrated the thresholds |
| `langchain-ai/langgraph` | in `corpus.lock`; calibrated the thresholds |
| `All-Hands-AI/OpenHands` | in `corpus.lock`; calibrated the thresholds |
| `pydantic/pydantic` | in `corpus.lock`; calibrated the thresholds |
| `psf/requests` | in `corpus.lock`; calibrated the thresholds |

**Their owners are excluded too**, and mechanically: any repository whose GitHub owner is one of
`openai`, `crewAIInc`, `langchain-ai`, `All-Hands-AI`, `pydantic`, `psf`. Documentation style is an
organisational habit — `langchain-ai/langchain` shares conventions, tooling and often authors with
`langgraph` — so a same-owner repository is not held out in the sense that matters.

The holdout has never been run through `tooprolix`, has never influenced a constant, and appears in
no measurement in `corpus/REPORT.md` or `corpus/annotations.md`.

---

## 2. Inclusion filters — objective, and applied mechanically

Applied in this order to the enumerated pool of §3. Each is a property of the repository that a
stranger can re-check without judgement; none of them mentions prose, style or "signs of a
hand-cleaned repository", because those are exactly the subjective criteria a person who already
knows where `TPX003` is weak would apply.

| # | filter | how it is checked | fails closed |
|---|---|---|---|
| 1 | not one of the six `corpus.lock` repositories, and not owned by one of their owners | string comparison against §1 | — |
| 2 | public, not a fork, not archived | `gh api repos/<owner>/<name>` → `.fork == false`, `.archived == false` | a repository the API cannot describe is excluded |
| 3 | primary language Python | `.language == "Python"` | `null` excludes |
| 4 | permissive OSI licence: SPDX id in `{MIT, Apache-2.0, BSD-3-Clause}` | `.license.spdx_id` | `NOASSERTION` / `null` excludes — an unidentified licence is not a permissive one |
| 5 | actively maintained: `pushed_at` within 90 days of 2026-07-30 | `.pushed_at` | missing excludes |
| 6 | at least **250** tracked `.py` files at the resolved SHA | `gh api repos/<o>/<n>/git/trees/<sha>?recursive=1`, counting blobs ending `.py`; `truncated == true` aborts | a tree that cannot be counted excludes |

**Arithmetic corrected 2026-07-30 (consilium, CONFIRMED): `72 / 840` is 0.086, not 0.076.** The
figure was misstated when this section was written. It does not move the 250 floor materially — at
0.086 a repository needs ≈ 465 `.py` files, which the floor never claimed to guarantee — and it does
not touch the conclusion that `EverMind-AI/Raven` at 0.014 is roughly five times quieter than the
quietest calibration repository. Recorded rather than silently patched.

**Where 250 comes from — measured, not chosen.** Over the six corpus repositories the density of
`TPX003` clusters per tracked `.py` file ranges from 0.076 (`openai-agents-python`: 72 / 840) to
0.582 (`langgraph`: 260 / 447), with `requests` at 0.162 (6 / 37). At that middle density a
repository needs ≈ 247 `.py` files to emit the 40 clusters this measurement samples. 250 is that
number rounded, and it is a floor on the *chance* of filling the sample from one repository, not a
guarantee — §5's walk covers the shortfall.

**Resolution of a SHA is exact-match, and this is a real trap.** `git ls-remote <url>
refs/heads/<branch>` matches on a suffix: for `letta-ai/letta` it returns **two** lines,
`refs/heads/main` and `refs/original/refs/heads/main`. The rule is: take the line whose ref is
**exactly** `refs/heads/<default_branch>`; zero or more than one exact match aborts the resolution
rather than picking one.

---

## 3. The candidate pool — enumerated, resolved, and frozen

Resolved 2026-07-30 with `gh api` and `git ls-remote`. **No repository below has been cloned and
none has been run through `tooprolix`.** Changing any line of this table after this file is pushed
invalidates the measurement.

### 3.0 AMENDED 2026-07-30 (review round 1, finding B6) — §3.1/§3.2 below are SUPERSEDED

**This file was already pushed when this amendment was written, and the amendment is append-only on
purpose.** AC2's proof is the ordering of commits on `origin`, so nothing above is rewritten and the
superseded tables stay visible. It is legitimate to change the pool at all only because **no
candidate repository has been cloned, fetched or scanned** — the moment one is, the pool is frozen
for good.

**What was wrong.** §3.1 was a table I assembled by hand from twelve repositories I thought of, and
§3.2 disclosed that as residual discretion. Disclosure is not removal: the ordering rule
auto-selects entry 1, so whoever chooses the membership chooses the holdout. The table below is
replaced by a **query**, so a stranger reproduces the pool instead of trusting the list.

**The pinned query**, run against the GitHub REST search API on **2026-07-30**:

```bash
gh api -X GET search/repositories \
  --raw-field 'q=language:python topic:ai-agents stars:>2000 pushed:>2026-05-01' \
  --field sort=stars --field order=desc --field per_page=100
```

`topic:ai-agents` is the one discretionary choice left, it is disclosed here, and it was taken
because it returns the population `corpus/corpus.lock` names — `crewAI`, `langgraph`, `agno`, `mem0`,
`browser-use` all come back under it. `topic:llm` was rejected as measured: it returns 269
repositories including inference engines and tutorial collections. **`sort` cannot influence
membership here**: `total_count` is **92** against `per_page=100`, so every match is returned and
the ordering of the response is discarded.

The mechanical filters of §2 are then applied to whatever the query returns, and the pool is ordered
by **ASCII ascending on the clone URL** exactly as before.

| stage | repositories |
|---|---|
| returned by the query | 92 |
| after filters 1–4 (owner, fork/archived, language, licence) | 79 |
| after filters 5–6 (ref resolves to exactly one, ≥ 250 `.py`) | **45** |

**⇒ The holdout is entry 1, `EverMind-AI/Raven` at `16bdca7d1989e38b1b8bf18fa4e5586991e6817f`**
(Apache-2.0, 855 `.py`). **It is not `agno-agi/agno`**, which the superseded hand-built table
selected; `agno` is now entry 18. That change is the honest outcome of removing the discretion and
it is taken as it fell.

**Named honestly: the query admits repositories that are not agent *frameworks*** — skills
collections and tutorial repositories reach the `.py` floor (`agentic-awesome-skills`,
`Anthropic-Cybersecurity-Skills`, `ai-engineering-from-scratch`). A seventh filter was measured as a
candidate fix — *declares an installable package at the repository root* — and **rejected on the
measurement**: it drops 13 of the 45, and among them are genuine frameworks `agno` (4295 `.py`),
`PraisonAI`, `airweave` and `E2B`, because it selects on **monorepo layout rather than on kind**.
It also changes nothing that matters: `EverMind-AI/Raven` is entry 1 under both filter sets. A filter
that excludes real members of the population and moves no outcome is not worth its discretion.

### 3.0.1 The pool, as the query returned it

| order | clone URL | resolved SHA | licence | `.py` |
|---|---|---|---|---|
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

**Rejected at filters 5–6: 34 repositories**, every one on the `.py` floor (the largest near miss is
`yaojingang/yao-meta-skill` at 235, the smallest `KhazP/vibe-coding-prompt-template` at 1). No
repository was rejected for an unresolvable ref. The four rejects of the superseded §3.2 are kept
below as the historical record.

---

### 3.1 SUPERSEDED — the hand-assembled pool

Ordered by **ASCII ascending on the clone URL string**, which is a pure function of the names and
carries no information about the detector. Stars, size and recency are deliberately *not* the key:
they move, and a person who knows the pool can guess where they land.

| order | clone URL | resolved SHA | licence | `.py` |
|---|---|---|---|---|
| 1 | `https://github.com/agno-agi/agno.git` | `7c68873c1357321a5152397c8ab4fb8b3f587bba` | Apache-2.0 | 4295 |
| 2 | `https://github.com/browser-use/browser-use.git` | `f0aa3a8bb03779c71a5aa262d389e3bfe6b77cdc` | MIT | 370 |
| 3 | `https://github.com/camel-ai/camel.git` | `ec48f997f3c2a700ae5a4cf0280792838fea81f8` | Apache-2.0 | 1140 |
| 4 | `https://github.com/deepset-ai/haystack.git` | `88e8b8ae857765606560745d950b6569f04c01e8` | Apache-2.0 | 529 |
| 5 | `https://github.com/letta-ai/letta.git` | `b76da9092518cbaa2d09042e52fdcbde69243e18` | Apache-2.0 | 878 |
| 6 | `https://github.com/mem0ai/mem0.git` | `74f6dc6f0d60906c4babf762fc8d14b7169c196c` | Apache-2.0 | 362 |
| 7 | `https://github.com/run-llama/llama_index.git` | `c864fcfa2c1d1f987ccdbcdab7b18e395c01ba86` | MIT | 3837 |
| 8 | `https://github.com/stanfordnlp/dspy.git` | `0312f0da6005ed5b30853d79c5c2bc91ea765a84` | MIT | 261 |

**⇒ The holdout is entry 1, `agno-agi/agno` at `7c68873c1357321a5152397c8ab4fb8b3f587bba`.** Entries
2 – 8 are walked in order only if the sample cannot be filled (§5).

### 3.2 SUPERSEDED — rejects of the hand-assembled pool

| candidate | filter | value |
|---|---|---|
| `Aider-AI/aider` | 6, `.py` floor | 147 `.py` (SHA `5dc9490bb35f9729ef2c95d00a19ccd30c26339c`, Apache-2.0) |
| `huggingface/smolagents` | 6, `.py` floor | 75 `.py` (SHA `e3a5b8994b301983b91c0325546e9dc82eab8cf0`, Apache-2.0) |
| `BerriAI/litellm` | 4, licence | `spdx_id` = `NOASSERTION` |
| `microsoft/autogen` | 4, licence | `spdx_id` = `CC-BY-4.0` — not a permissive software licence |

**The discretion that remains, named.** The order and the filters remove all discretion about
*which* member of the pool becomes the holdout. They do not remove the choice of pool *membership*,
which was made by the annotator from knowledge of the ecosystem. That is why the whole pool is
enumerated here — including the four rejects and the numbers that rejected them — rather than
summarised as "criteria".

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

**Exactly two classes, TP and FP** (Decisions #17). A finding that is rejected while its prose stays
in place is an **FP**. It may carry `intentional` in `attributes`; it may not become a third class,
because a third class removes it from the numerator and turns any failed gate into a pass by
renaming. `corpus/classification.py` refuses any other value in the `classification` field, refuses a
TP that names no fix, and refuses an FP that names no shape.

**The known residual is counted in the numerator, not excused.** The templated-summary class
(`corpus/annotations.md` §1.5) is not closable by any threshold — a genuine finding sits at exactly
0.800 with it, measured — and it appeared five times in twenty exact clusters in the dry run. It will
appear in the holdout. It is an FP there, and if it fails the gate that is a red gate and a report,
not a reason to redefine the class.

---

## 5.0 AMENDMENT 2 — the sampling design, replaced 2026-07-30 before any labelling

**This section supersedes §5.2 and §5.3 below, which are kept visible and marked.** It was written
after pool entry 1 was scanned and **before a single finding was judged TP or FP.** What was visible
when it was written: cluster *counts* only. What was not: any verdict, and therefore any FP rate.

**Why amend at all.** Entry 1 (`EverMind-AI/Raven`, 855 tracked `.py`) emits **12** `TPX003`
clusters — 8 exact, 4 near — against a sample of 40 whose near half alone registers a minimum of 5.
The registered walk would have filled 40 from roughly four repositories. An independent consilium
(codex, gpt-5.6-sol) established two things that the original design did not account for:

* **The nominal interval overstates precision.** Findings inside one repository are correlated by
  house documentation style. With 40 findings over ~4 repositories the mean cluster size is 10, so
  `DEFF = 1 + (10 − 1)ρ` gives an effective `n ≈ 21` at ρ = 0.10 and `n ≈ 14` at ρ = 0.20. The
  advertised ±0.15 is really **±0.21 to ±0.25**.
* **A count-dependent stopping rule is not neutral even though it never sees a verdict.** Yield is
  detector output and a proxy for house style, and style may correlate with FP propensity. Counts
  also decide the exact/near composition, and the two strata measured very differently in
  calibration (0.450 against 0.200), so the composition alone carries information about the expected
  combined rate.

**The replacement design.**

* **Scan the fixed first 10 entries** of the §3.0.1 ordered pool. Ten, decided in advance, not "as
  many as it takes". `Raven` is entry 1 and cannot be dropped.
* **Draw 30 exact and 10 near, round-robin across all ten repositories**, each repository's own
  findings in `(path, line)` order. Round-robin is what `sample_clusters.round_robin` already does;
  §5.3's prose said repositories were appended one after another, and **the code was right and the
  prose was wrong** — that divergence is corrected here rather than papered over.
* **No early stopping and no refill beyond entry 10.** The number of repositories is fixed before the
  data, so nothing about the yield can change how much is collected.
* If the ten together cannot supply a stratum, report that stratum on the clusters that exist with
  `n` stated beside it, and never pad it from the other stratum. §5.3's rule for an exhausted pool
  stands unchanged.

**Reported beside the gate: a design-effect sensitivity.** The Wilson interval is still reported, and
next to it the clustered interval at ρ = 0.10 and ρ = 0.20 so the correlation is visible instead of
assumed away. **The gate comparison itself is unchanged: the combined main-reading rate against
0.40.** The sensitivity is disclosure, not a second criterion.

**What this amendment deliberately does NOT do.** It does not touch the threshold, the
denominator, the annotation rule, or the two-class rule. It changes only *how many repositories are
scanned and how the 40 are spread across them* — the axis on which no verdict has been observed.

### 5.0.2 AMENDMENT 3 — the run health check, corrected 2026-07-30 before any labelling

**This corrects a requirement the supervisor wrote into `preregistration.json` hours earlier, and
it was wrong when written.** `run_requirements` demanded `complete: true` and `skipped: 0` from every
one of the ten fixed repositories. Two of them cannot satisfy it:

| repo | skipped | why |
|---|---|---|
| `06-claude-scientific-writer` | 1 | `zotero_docx_preserver.py` — `f-string: single '}' is not allowed` |
| `09-PraisonAI` | 5 | four test modules with `Expected ',', found name`, one with an unclosed string |

Every one is genuinely unparseable Python that the repository ships. `complete` is `false`
*because* `skipped > 0`, so this is one condition wearing two names.

**The requirement contradicted this repository's own accepted precedent.** `crewAI-full` has been in
the calibration corpus all along at `complete: false` with 5 unparseable files, named and accepted —
never treated as a broken run. Requiring `skipped: 0` of the holdout would have failed the gate for a
reason with nothing whatever to do with false positives.

**Replaced by per-run pins, which is what the calibration corpus already does.** The blanket
requirement is dropped and each of the ten runs pins its **observed** `sha256`, `schema_version`,
`complete`, `skipped`, `excluded` and `files_walked`. This adds no freedom — the content hash already
fixes the run byte for byte — and it does the two jobs the requirement was reaching for:

* §7 step 1 promised the walk would land "within a **stated tolerance**" of §3.0.1's file count and
  **no tolerance was ever stated**, so nothing compared them and a 63% shortfall would have passed
  unnoticed. An exact pin needs no tolerance.
* A *later* re-run that measures less — the parent-`.gitignore` trap, a truncated tree — still fails
  loudly, on the count as well as the hash.

**The sanity check applied before accepting a nonzero `skipped`**, recorded so the acceptance is not
merely "the number that happened": a run in which more than one file in a hundred fails to parse is
not a measurement. All three known cases sit far inside that: `crewAI-full` 5/1269 = 0.0039,
`06` 1/184 = 0.0054, `09` 5/4255 = 0.0012.

### 5.0.3 Disclosed, not amended — the walker does not enter hidden directories

Proved on a constructed fixture rather than inferred: three byte-identical prose blocks, two in
visible directories and one under `.claude/skills/`, produce a finding naming **two** locations. The
CLI documents it (`--help`: "hidden entries are skipped"), so this is shipped policy, not a defect,
and it applied identically to the six calibration repositories.

It matters here because it decides what "the emitted population" means:

| repo | tracked `.py` | under a hidden directory | seen by the detector |
|---|---|---|---|
| `06-claude-scientific-writer` | 506 | **322** (`.claude/skills/`) | **184 — 36%** |
| `10-skills` | 335 | 5 (`.github/`) | 330 |
| `07-klavis` | 636 | 3 (`.fast-agent/`) | 633 |

**Consequence for §2 filter 6, stated so it is not rediscovered as a surprise:** the 250-`.py` floor
was counted from the GitHub tree API, which counts hidden directories. `06` clears the floor on 506
while presenting 184 files. The floor is a *chance-of-yield* heuristic and Amendment 2 already
removed its load-bearing role by fixing the repository count instead of the finding count, so it is
disclosed rather than re-derived — re-deriving a filter from observed yield would be selecting on
detector output.

**This does not bias the gate.** The measured quantity is `FP / TPX003 clusters emitted`, and a user
running `tooprolix` on these repositories sees exactly the same walk. It would matter to a *recall*
claim, and this gate makes none — which is itself the limitation §8 records.

### 5.0.1 The threshold stays 0.40, and here is the correction that makes it tighter

**Disclosed 2026-07-30, owner's decision to leave the number alone.** The 0.40 was chosen against the
calibration figure **0.367**, which was measured on a **20 exact / 10 near** mix. The operative
holdout mix is **30 / 10**, and applying that mix to the calibration strata gives
`0.75 × 0.450 + 0.25 × 0.200 = ` **0.3875** — materially closer to the bar than the number the bar
was set against.

The bar is **not** moved. Raising it now, in the direction that information just pointed, is exactly
the move this whole file exists to prevent, and it would be indistinguishable from bar-moving no
matter how well argued. The gate is simply tighter than it looked when it was set, and that is
recorded here so nobody rediscovers it as a surprise after the result.

---

## 5. The measurement — one denominator, one sample, one stopping rule

### 5.1 The primary numeric denominator

> **`FP / TPX003 clusters emitted`**, evaluated over the pre-registered sample of §5.2.

Not "and/or `FP / blocks`". Not the volume rules — `TPX001` and `TPX002` findings are not in the
numerator or the denominator, and are not annotated.

**If a repository emits zero `TPX003` clusters:** it contributes zero to both numerator and
denominator, the fact is recorded in the artifact with its run hash, and the walk continues to the
next repository in the §3.1 order. A repository that emits nothing can neither pass nor fail the
gate — a rate over an empty denominator is reported as `unavailable`, never as `0.0`.
`corpus/classification.py` returns `None` rather than `0.0` for exactly this reason.

### 5.2 SUPERSEDED by §5.0 — proportional allocation from the first repository

**Kept visible, no longer operative.** Applied to `Raven`'s own E=8 / N=4 this formula yields
**27 exact / 13 near**, while `preregistration.json` — the operative half, and what `verify()`
reads — pins 30 / 10. The JSON was written before any repository ran and so could not have applied
the formula; the contradiction is real and §5.0 resolves it by fixing 30 / 10 across ten
repositories. The text below is the superseded rule.

Let `E` and `N` be the exact (`weakest.similarity == 1.0`) and near (`< 1.0`) cluster counts of the
first repository's run, `T = E + N`.

* `n_exact = int(40 * E / T + 0.5)`, clamped into `[5, 35]`; `n_near = 40 - n_exact`.
  Explicit `+ 0.5` rather than `round()`, whose banker's rounding would make the allocation depend on
  parity.
* Draw the **first `n_exact` exact clusters** and the **first `n_near` near clusters**, each ordered
  by the finding's own reported address `(path, line)`, by `corpus/sample_clusters.py`
  `--population exact|near --limit <n>`.

Proportional rather than equal allocation is what makes the **combined** number a plain `FP / 40`
with an ordinary Wilson interval instead of a weighted estimate; the two halves are still reported
separately, as AC8 requires. The clamp guarantees neither half is empty when the population has
enough of it.

**Reported: three numbers, each with a 95% Wilson score interval** — exact, near, combined. The
**combined point estimate is the gate**; the intervals are reported for honesty and are *not* a
second criterion.

### 5.3 SUPERSEDED by §5.0 — the walk-until-full stopping rule

**Kept visible, no longer operative.** Two defects, both found before any labelling: its walk
**appends** repositories one after another while the code **interleaves** them round-robin, and a
count-dependent stop makes how much is collected a function of detector output. §5.0 replaces it
with a fixed ten repositories. The paragraph on an exhausted pool below still stands.

* **More than 40 available in the first repository** — the truncation above *is* the rule: the first
  `n_exact` and first `n_near` by `(path, line)`. Nothing is chosen.
* **Fewer than 40** — walk to entry 2 of §3.1, then 3, and so on, filling **only the half that is
  short**, keeping each repository's own `(path, line)` order and appending repositories in the §3.1
  order. Stop at the first repository that completes the sample.
* **The whole pool exhausted with a half still short** — report that half's rate on the clusters that
  exist, state `n` explicitly next to it, and never pad it from the other half. If the combined `n`
  is below 40 the gate is still evaluated, with `n` named in the result.

**Every repository the walk touches is burned.** Once `tooprolix check` has run against entry 2,
entry 2 is no longer held out and may not be re-used as a fresh holdout later.

### 5.4 If the threshold is missed

**The task reports a red gate to the owner, with the numbers.** That is a valid, complete outcome of
this task.

Explicitly **not** permitted as a response to a red gate:

* retuning any detector constant — the 150 / 200 word limits, `SIMILARITY_THRESHOLD`, `SHINGLE_K`.
  The holdout exists to test the constants; tuning them against it is the over-fitting this
  measurement was designed to prevent, and it is in the task's Out of scope;
* re-annotating the sample under a rule invented after seeing the result;
* re-picking the holdout, or walking further into the pool to find a friendlier repository;
* suppressing findings into a baseline or with markers to reach `exit 0`. `exit 0` reached by
  suppression closes no AC.

---

## 6. Blindness — an attestation, and it is called that

**Git proves when a file was committed; it cannot prove that nobody ran the binary locally.** The
ordering of commits on `origin` is evidence that this file existed before the holdout run was
committed. It is not evidence that the holdout was never run before this file was written. That
residue is an attestation by the person who ran the measurement, and it is recorded as an attestation
rather than presented as a proof.

What is actually removed by construction, and what is not:

* **removed:** the choice of *which* repository is measured — §2 and §3.1 make it a function of
  public metadata and a string sort;
* **removed:** the choice of *which* findings are annotated — §5.2 makes it a function of the
  findings' own addresses;
* **not removed:** the choice of pool membership (§3.2 discloses it in full), and the honesty of the
  verdicts. The named proposed fix in every TP is what makes a verdict re-checkable by a reader, and
  `corpus/classification.py` refuses a TP without one.

The dry runs of `corpus/annotations.md` §4 and §5 were **not** blind and say so; they are calibration data and
no part of the gate.

---

## 7. Baseline ordering — a procedure, in this order, checked by artifacts

Decisions #17: *the baseline is an output, not an input.* A baseline taken before annotation is a
filter that decides what gets annotated.

1. **Run and save.** `tooprolix check --format json` over the pinned checkout, with **no baseline and
   no suppression markers of any kind**. The checkout root must be **outside**
   `/Users/vgolyshevskii/dwh` — a parent `.gitignore` makes the walker read roughly one file per
   repository while still printing `complete: true`. The walked `.py` count is recorded next to the
   run and must be within a stated tolerance of the `.py` count of §3.1.
2. **Hash.** SHA-256 of the saved JSON's bytes, recorded in the classification artifact. This is what
   ties every later claim to a specific set of findings.
3. **Label.** Every finding in the pre-registered sample gets exactly one class, `TP` or `FP`, with
   a named fix or a named shape, into the artifact — *before* anything is suppressed.
4. **Only then, the baseline**, derived from the labelled artifact.
5. **Verify.** `corpus/classification.py` re-reads the run, re-hashes it, re-draws the sample and
   checks every record's similarity, half and member list against the run's own bytes. Nothing it
   checks is read back out of a field the artifact wrote about itself. It is the `--verify`
   *analogue* AC5 permits; `tooprolix` has no `--verify` flag and no baseline feature, and adding one
   would be a linter feature rather than a measurement.

### 7.1 AMENDED 2026-07-30 (review round 1) — what is now enforced rather than described

Five of the seven steps above used to be prose that nothing checked. `corpus/preregistration.json`
is the machine-readable half of this document, and `corpus/classification.py` reads it:

| was described | is now enforced |
|---|---|
| the draw that selects the sample | `preregistration.json` owns `population`/`per_repo`/`limit`/`minimum`; the artifact may not carry `draws` at all, and the profile is named by the **caller** of `verify` |
| "a repo that emits nothing contributes nothing" | a draw that selects zero findings is a **hard error**, never `unavailable` |
| the run measured the whole tree | `schema_version`, `complete`, `skipped`, `excluded` **and the walked `.py` count** are pinned per run and checked before a finding is read |
| the detector it was taken on | `detector_commit` must resolve to a commit in this repository, `detector_dirty` must be stated, and `binary_sha256` is checked whenever the binary is present |
| "baseline is an output, not an input" | the baseline is **derived by code from the labels** (`baseline_from`), so it cannot exist before them |
| the threshold comparison | `gate()` compares the measured share against the pre-registered number and **exits 1** when it is worse; a gate profile with a non-numeric threshold is **refused**, so the holdout cannot run until the owner sets one |

**`limit` and `minimum` are two numbers now, and that closes a loophole.** They used to be the
same value, so a half asking for 5 against a pool yielding 3 failed, and the only way out was
editing the artifact's `limit` afterwards — which made the sample size a post-run self-report. Both
come from this file, so a shortfall is recorded by the pre-registered rule rather than by the person
who saw the result.

**What the provenance binding still cannot do, stated rather than overclaimed.** Nothing here
proves which binary produced a given JSON; only re-running it does. What it rules out is a commit
that does not exist, a dirty tree that does not admit it, and a binary on disk that is not the one
named. The residue is an attestation, and §6 already calls it that.

The artifact format is frozen by the dry run: `corpus/dry_run_classification.json` is a filled
example of it, `corpus/classification.py` is its parser and checker, and
`tests/unit/test_classification_artifact.py` is its guard, mutation-proved in both directions
(`corpus/annotations.md` §4.9).

---

## 8. AMENDMENT 4 — round 2 and a pooled interval gate (2026-12-05)

The registered text is `a93d79b` in `refs/pull/93/head`, pushed before any of pool entries 11–20 was
cloned. Its rules, in short:

* **Why:** round 1's 11/40 = 0.275 has a 95% Wilson interval of 0.161 – 0.428, so it cannot rule out a
  share above 0.40. The threshold stays 0.40.
* **Population:** entries 11–20 of §3.0.1 at their pinned SHAs; no new query or filter.
* **Detector:** both rounds on `ece8549`, `cargo build --release --locked`, macOS arm64, binary sha256
  `7fb3d70f4788f5641d846d95815a7659f308a3fdf02a2910b364e6942302a4ac`. Round 1 is re-run on it; clusters
  that enter the draw get fresh verdicts under §4.
* **Draw, runs, annotation:** as Amendments 2 and 3 (30 exact + 10 near, round-robin; a run with more
  than 1% of files skipped is not a measurement). Claude labels under §4, codex re-labels blind,
  the owner settles disagreements before counting, and both readings are recorded.
* **Gate:** PASS iff the 95% Wilson upper bound of the FP share over the 80 pooled records, main
  reading, is ≤ 0.40 (at most 23 FP). A red result follows §5.4 without amendment.
* **Committed:** results and verdicts only (`annotations.md` §10); the runs and artifacts stay in PR #93.

---

## 9. AMENDMENT 5 — round 4 on a fresh pool (2026-12-06)

Written and pushed to `origin` before any repository below was cloned, fetched or scanned. Visible
when it was written: the verdicts of rounds 1–3 and the detector changes they shaped.

### 9.1 Why

Rounds 1–3 (pool entries 1–40) are red, and #98, #99 and #100 changed `TPX003` using their false
positives. Those 240 records are now development data, so under §5.4 only a fresh round can grade
the detector. The threshold stays 0.40 and the annotation rule stays §4; §9.5 fixes three readings
before any data. §9.7 measures, beside the gate, what the three changes removed.

### 9.2 Population

The pinned query of §3.0, re-run on 2026-12-06:

```bash
gh api -X GET search/repositories \
  --raw-field 'q=language:python topic:ai-agents stars:>2000 pushed:>2026-09-07' \
  --field sort=stars --field order=desc --field per_page=100 --field page=1   # and page=2
```

`total_count` is 150, so two pages return every match. Filters 1–6 of §2 apply unchanged, filter 5
counted from 2026-12-06, plus filter 7: **not one of §3.0.1 entries 1–40, and not owned by one of
their owners.** Their false positives shaped #98–#100, and §1 argues that style is shared per owner.
Entries 41–45 are not burned and pass the filters again with fresh SHAs.

| stage | repositories |
|---|---|
| returned by the query | 150 |
| filter 1 (corpus repository or its owner) | −3 |
| filter 7 | −38 |
| filters 2, 3, 5 | −0 |
| filter 4 (licence) | −26 |
| filter 6 (fewer than 250 `.py`) | −49 |
| **qualified** | **34** |

Ordered ASCII ascending on the clone URL. **Round 4 is entries 1–20**, all of them, no substitution.
Entries 21–34 are listed so that a later round cannot re-pick them, and are not scanned now.

| order | clone URL | resolved SHA | licence | `.py` |
|---|---|---|---|---|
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

`main` at `354a7c9` (after #100), built with `cargo build --release --locked` on macOS arm64, binary
sha256 `29e6f5b79f1cec182a7363a4aa4e1d0b531021408feea0be7a05a26947abfdc4`. The change that reports
this round touches no `src/`, so `v0.5.12` ships this detector. Each run is `tooprolix check
NN-<repo> --format json` from the checkout root, as `corpus/run_all.sh` runs it.

The baseline of §9.7 is `main` at `01f6b3f` (before #98), built the same way, binary sha256
`05e9627929e8feb2fb9db6c48829b1d3c1056126690d9a7dfd3460265534f104`.

### 9.4 Draw and runs

* Draw: 90 exact and 30 near, round-robin over the 20 repositories, each repository's findings in
  `(path, line)` order (`sample_clusters.round_robin`). A short stratum is reported on what exists,
  never padded from the other (Amendment 2).
* Runs: pinned per run after the scan (Amendment 3). A run with more than 1% of its files skipped is
  not a measurement.

### 9.5 Annotation

§4 as written, with three readings fixed now. They apply to round 4 only; the verdicts of rounds 1–3
stand as recorded.

1. **A file written to be read alone keeps its copy.** A member is set aside when it sits below an
   example directory or a migration directory that `TPX003` names
   (`docs/rules-and-configuration.md`), or when the nearest `skills/<name>` or `plugins/<name>`
   directory above it holds no other member. The cluster is TP only if the remaining members satisfy
   §4 among themselves. Precedent: E22, N5, N8 of round 2 (owner: FP).
2. **Side-by-side public API keeps its reference.** Public callables that offer one operation side by
   side (sync and async twins, one implementation per provider, adapter or backend of a shared
   interface) each carry their own reference: FP. A callable that delegates to or wraps another, and
   a private helper, are not covered; §4 applies. Precedent: E9, N2 (owner: TP).
3. **A note that already cites its owner is deduplicated.** The same note at each site, naming or
   linking its canonical owner: FP. Precedent: E1 (owner: FP).

Claude labels the 160 records of §9.4 and §9.7 first, in the shuffled order of §9.7; codex
(`gpt-6.2-astra`, medium effort) re-labels them blind under the same text. The owner settles
disagreements before anything is counted, and both readings are recorded. Blindness is the
attestation of §6: neither annotator has seen detector output on these repositories.

### 9.6 The gate

> Profile `holdout4`: **PASS iff the 95% Wilson upper bound of the FP share over the 120 records of
> round 4, main reading, is ≤ 0.40.**

Round 4 alone, not pooled with rounds 1–3. At n = 120 that is at most 37 FP (upper bound 0.396; 38
gives 0.405). Reported beside it and not compared: exact and near, the strict reading, codex's
reading, and the design-effect interval at ρ = 0.10 and 0.20.

PASS: the README's Validation section reports round 4. RED: §5.4 applies without amendment, and the
owner decides the status of `TPX003`.

Committed at merge: results and verdicts in `annotations.md` §12. Runs and artifacts stay in the PR.

### 9.7 Beside the gate: what #98–#100 removed

Not a criterion. It answers whether the three changes removed false positives or findings.

* The baseline of §9.3 runs on the same 20 checkouts. A baseline cluster is **removed** when none of
  its members' `(path, line)` appears in any cluster of the gated run.
* Draw: 40 removed clusters, round-robin over the repositories, each repository's removed clusters
  in `(path, line)` order, exact and near together.
* Before labelling, the 120 of §9.4 sorted by `(population, repository, path, line)` and then the
  40 in draw order are shuffled together with Python's `random.Random(20261206).shuffle`, so neither
  annotator knows which set a record comes from.
* Reported: the FP share of the 40 with its Wilson interval; the number of baseline clusters
  removed and changed; and the baseline's FP share estimated as
  `(N_gated × FP_gate / 120 + N_removed × FP_removed / 40) / (N_gated + N_removed)`, which counts a
  changed cluster in the gated population.
