# Pre-registration — the anti-false-positive gate of `TPX003`

**Status: pre-registered.** The rules of rounds 2 and 4–7 reached `origin` before any of their
repositories was cloned. Round 1's did too, except amendments 2 and 3, written after its first scans
and before any finding was judged. Round 3 had no amendment of its own. The commit order below is the
evidence, not this paragraph.

| | what it registered | commit |
|---|---|---|
| original | the filters, the annotation rule, the threshold 0.40 | `6242f30`, `b3d82a0` |
| amendment 1 | a pinned query instead of a hand-built pool; the procedure enforced by code | `6762f94` |
| amendment 2 | ten fixed repositories instead of a walk until the sample is full | `b7b3d29` |
| amendment 3 | pins per run instead of a blanket health rule | `297661f` |
| amendment 4 | round 2, judged on an interval | `a93d79b` |
| amendment 5 | round 4 on a fresh pool, three readings of the rule | `d3382cd` |
| amendment 6 | the four repositories added to `corpus.lock` excluded like the first six | `a7162bc` |
| amendment 7 | round 5 | `fb97005` |
| amendment 8 | round 6, pools drawn in seeded order, a fourth reading | `1d7856f` |
| amendment 9 | later rounds stay open | `dd632c3` |
| amendment 10 | round 7, with a floor on the findings kept | `c5bbddf` |

Amendments 1–3 are in `refs/pull/30/head`, 4 in `refs/pull/93/head`, 7–9 in `refs/pull/110/head`, 10 in
`refs/pull/125/head`. **This file was condensed on 2026-12-22 without changing a rule: it states what
round 7 was judged by, and the commits above hold each text as it was registered.** The text just
before is `b4d31f7` in `refs/pull/125/head`; the pool names of `preregistration.json` are its section
numbers. An older artifact or commit cites the sections of its own time: read it beside the file of
that commit.

The rule of record is EPIC.md Decisions #16 (what counts as a finding) and #17 (what the gate
measures), tracked outside this repository.

## 1. What is measured, and the threshold

> **THRESHOLD = `0.40`**, on `FP / TPX003 clusters emitted` over the pre-registered sample.

The owner set it on 2026-07-30, before the detector saw a held-out repository, and no result has moved
it. Since round 2 the 95% Wilson **upper bound** must be at most 0.40, not the share itself: at 120
records that is at most 37 FP. With independent records the gate passes a true share of 0.30 with
probability 0.62, 0.325 with 0.39 and 0.40 with 0.024.

The gate uses the **main** reading of §3. The **strict** reading is reported beside it and never
compared with the threshold. So are exact and near clusters apart, and the interval widened by
`DEFF = 1 + (m − 1)ρ` at ρ = 0.10 and 0.20 (`m` records per repository), because findings in one
repository share a house style. `TPX001` and `TPX002` findings are not counted. A rate over an empty
denominator is `unavailable`, never `0.0`.

## 2. Population

Public open-source Python agent and LLM-framework repositories, found by a query a stranger can
re-run; `topic:ai-agents` is its one discretionary choice:

```bash
gh api -X GET search/repositories \
  --raw-field 'q=language:python topic:ai-agents stars:>500 pushed:>2026-09-23' \
  --field sort=stars --field order=desc --field per_page=100 --paginate
```

That is round 7's. The star floor was 2000 for the pools of rounds 1–4 and 1000 for rounds 5 and 6. Filters,
none of which mentions prose or style:

| # | filter | fails closed on |
|---|---|---|
| 1 | not a `corpus.lock` repository, nor owned by one of their owners: those calibrated the thresholds | — |
| 2 | public, not a fork, not archived | a repository the API cannot describe |
| 3 | primary language Python | `null` |
| 4 | licence MIT, Apache-2.0 or BSD-3-Clause | `NOASSERTION`, `null` |
| 5 | pushed within 90 days of the resolution date | missing |
| 6 | at least 250 tracked `.py` files at the resolved SHA, a floor on the chance of enough clusters | a truncated tree |
| 7 | in no earlier pool, nor owned by an owner in one; compared by GitHub id, so a transferred repository is caught | — |

All pages are collected, the pool is ordered ASCII ascending on the clone URL and the first that pass
are taken, without substitution. Each SHA is resolved by exact match on `refs/heads/<default_branch>`.
Order, URL, SHA, licence and `.py` count of every entry are in `preregistration.json`, `pools`. **Every
repository a round scans is burned** and is never a fresh holdout again.

## 3. The annotation rule

From EPIC.md Decisions #16, verbatim:

> Для докстрингов разных callable сначала отбрасывается самостоятельный справочный каркас: шаблонная
> summary-строка, записи `Args`/`Attributes`/`:param:`/returns/raises и callable-специфичные примеры.
> Находка считается **actionable только если** оставшееся пересечение утверждает одно и то же по
> существу — поведение, обоснование, оговорку или контракт реализации — **и** аннотатор может назвать
> конкретного канонического владельца или кросс-ссылку, которая убирает одну копию, не делая справку
> ни одного из callable неполной. Иначе — не находка. **«Эти слова похожи» основанием не является:
> разметка обязана назвать предлагаемое исправление.**

Operationally:

1. discard `Args` / `Attributes` / `Returns` / `Raises` / `Yields` / `:param:` / `:rtype:` entries and
   callable-specific examples and doctests;
2. discard a summary line that is a **per-callable template**: the copies differ exactly in the token
   that names their own callable, verb or version;
3. **main reading:** keep a summary line that is byte-identical across copies; **strict reading:**
   discard every summary line;
4. the finding is actionable only if what remains asserts the same thing in substance **and** a
   concrete canonical owner or cross-reference is nameable that removes one copy without leaving either
   callable's reference incomplete.

There are exactly two classes, TP and FP. A finding rejected while its prose stays is an FP, never a
third class, which could turn any red gate green by renaming. `classification.py` refuses another
class, a TP without a fix and an FP without a shape.

Four readings, the first three fixed before round 4 and the last before round 6:

1. **A file written to be read alone keeps its copy.** A member is set aside when it sits below an
   example or migration directory that `TPX003` names (`docs/rules-and-configuration.md`), or when the
   nearest `skills/<name>` or `plugins/<name>` above it holds no other member. The cluster is TP only if
   the remaining members satisfy the rule.
2. **Side-by-side public API keeps its reference.** Public callables offering one operation side by side
   (sync and async twins, one implementation per provider, adapter or backend of a shared interface)
   each carry their own: FP. A delegating or wrapping callable and a private helper are not covered.
3. **A note that already cites its owner is deduplicated.** The same note at each site, naming or
   linking its canonical owner: FP.
4. **A generated file is not where the fix goes.** A member in a file whose opening lines declare it
   generated is set aside, as in reading 1.

The annotators get this section verbatim and the records in shuffled order, nothing else. Claude labels,
codex re-labels blind, and neither sees the other's labels. A disagreement reaches the owner as the
record with both readings, never with a count, and counting starts after the last one is settled.

## 4. Procedure

1. **Check out** each repository at its SHA, blobless and sparse: `*.py`, `*.pyi`, `.gitattributes`,
   `.gitignore`, `pyproject.toml` (since round 6).
2. **Run and save** `tooprolix check NN-<repo> --format json`, with no baseline and no markers, from a
   checkout root that has no ancestor `.gitignore` (one makes the walk read about one file per
   repository while still printing `complete: true`). A run that skips more than 1% of its files is not
   a measurement: it is reported and left out.
3. **Pin** each run: SHA-256, schema version, completeness, skipped, excluded and walked files.
4. **Draw** by `sample_clusters.round_robin`: 90 exact and 30 near clusters, round-robin over the
   repositories. Each repository's pool is first shuffled with `random.Random(f"{seed}/{repo}")`; in
   path order a large repository was represented by its first directory (since round 6).
5. **Label** every drawn finding before anything is suppressed.
6. **Verify** with `corpus/classification.py`. It re-hashes the runs, draws the sample again from
   `preregistration.json`, checks every record against the run's bytes, and exits 1 when the FP share
   misses the threshold. An artifact cannot declare its own draw, threshold or pins. Round 7's second
   criterion is not in the script: it is computed from the removed clusters.
7. **Commit** results and run pins. The artifact sits in a commit of the pull request that a later one
   reverts; the runs stay out of the repository (round 2 put its runs in the pull request too).

Limits. Git proves the order of commits, not that nobody ran the binary locally before; that part is an
attestation. The walk skips hidden directories, as it does for users, and nothing is claimed about
recall. The draw gives repositories equal turns, so the share describes this sample, not every cluster
emitted.

## 5. A missed threshold

A red gate goes to the owner with its numbers; that is a complete outcome. Not permitted in response:

* retuning a detector constant against the holdout: the word limits, `SIMILARITY_THRESHOLD`,
  `SHINGLE_K`;
* re-annotating the sample under a rule invented after the result;
* re-picking the holdout, or walking further into the pool for a friendlier repository;
* suppressing findings by baseline or marker to reach `exit 0`.

A round that shaped a detector change is development data from then on. A changed detector needs a new
amendment, naming its commit, a fresh pool and its gate, pushed before any of its repositories is
cloned.

## 6. Rounds 1–6

Rounds 1–3 took entries 1–10, 11–20 and 21–40 of the first pool (`pools["3.0.1"]`), round 4 entries 1–20
of a pool drawn on 2026-12-06 (`"9.2"`), round 5 the 14 left there and six new ones (`"11.1"`), and
round 6 twenty more (`"12.1"`). Rounds 1–3 drew 40 clusters per ten repositories, rounds 4–6 drew 90
exact and 30 near. Round 1 was judged on the share, round 2 on the interval over both rounds' 80
records, rounds 4–6 each on its own interval. Round 1 passed; rounds 2, 4, 5 and 6 are red, and round 3,
which checked #95 without a registration, would be. The numbers are in `annotations.md` §4. All six are
development data. Amendment 8 had called round 6 the last; the owner withdrew that in amendment 9, after
its result.

## 7. Round 7 (amendment 10)

Written and pushed before any repository below was cloned. **The detector reports less on purpose**:
copies that are all public docstrings over different code, files whose header says generated, and
one-line banners are out (`docs/rules-and-configuration.md`). On the labelled clusters of rounds 4–6
that `main` still emits, FP go from 108/319 to 54/244 and TP from 211 to 190.

* **Pool:** the query of §2 on 2026-12-22 (`stars:>1000` leaves 13), 373 returned; filter 1 −4,
  7 −110, 2 −3, 4 −62, 3 and 5 −0; the first 20 that also pass filter 6, `pools["14.1"]`.
* **Detector:** `7e5caa8`, `cargo build --release --locked`, macOS arm64, binary sha256
  `798460c39a01b624b1886406e5ba957ca9047d9ac7436db3cf940b7df3313ab0`.
* **Draw:** §4 with seed `20261222`; 90 exact and 30 near are minima too.
* **Annotation:** §3 with all four readings; codex is `gpt-6.3-astra`, high.
* **Gate, `holdout7`:** PASS iff both hold.
  (a) The 95% Wilson upper bound of the FP share over the 120 records, main reading, is ≤ 0.40.
  (b) At least 0.80 of the TPs of `main` (`4c40514`) are kept. A cluster of `main` is removed when none
  of its members' `(path, line)` appears in any cluster of the graded run; 40 removed clusters are drawn
  with the same seed and labelled among the 120, unmarked. Kept =
  `N·TP/120 / (N·TP/120 + M·TP_removed/40)`, with `N` clusters emitted and `M` removed.
* PASS: `TPX003` leaves preview. RED: §5 applies.

The result is in `annotations.md` §5.
