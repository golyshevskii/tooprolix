# Rules, suppressions, and configuration

What each `TPX` code measures, how to silence one deliberately, and how to configure the whole
repository.

For output format, exit codes, and the JSON schema, see [cli-contract.md](cli-contract.md).

## The rules

| Code | Detects | Status |
| --- | --- | --- |
| `TPX001` | A comment run longer than its word limit | Released |
| `TPX002` | A docstring longer than its word limit | Released |
| `TPX003` | One explanation repeated across comments and docstrings, reported once with every place it appears | Released |

`tooprolix --rules` prints these same three columns; a test keeps this table identical to it. A
`Preview` rule runs by default but has not passed its held-out false-positive gate, so its findings
may change in a minor release. `TPX003` passed on twenty fresh repositories, 31 false positives in
120 sampled findings ([`corpus/annotations.md`](../corpus/annotations.md) §5).

### Volume boundaries

Volume is measured in **words** rather than lines or characters, and the limit is the last size still
allowed — a block of exactly the limit is silent, one word over is a finding. Physical wrapping does
not control `TPX001` / `TPX002` eligibility: the same normalised words have the same count and verdict
on one line or several, with only the reported line range changing.

Blank lines do not reset `TPX001` volume. Own-line comments separated by nothing that carries
content — one blank line or many, empty or carrying spaces, tabs or a form feed, and a lone `\`
line join with any of the three line endings (LF, CRLF or CR) — are one comment block and are
measured once, so the limit cannot be escaped by pressing Enter instead of shortening the prose or
writing `# !TPX001`. A line of code, a trailing comment (`x = 1  # why`), an excluded machine
directive (`# noqa`, `# type:`) or an opt-out marker between two groups still ends the block and
starts a new one.

A trailing comment (`x = 1  # why`) is its own one-line comment block: it never joins a run, and
`comment-max-volume = 0` reaches it like any other comment. Its opt-out marker goes on the line
directly above the comment's own line, which is inside the statement when that spans several. Another
tool's directive in that position — `# pragma`, `# fmt:`, `# ty:`, `# pyright:`, `# mypy:`, `# nosec`, `# ruff:`, `# isort:`, `# pylint:`, `# !TWK004` — is not prose and
is not measured. On its own line it stays in its comment block, so it cannot split the block and
hide its volume, but `TPX003` neither compares it nor counts it towards its two-line, eight-word
floor.

Normalisation replaces punctuation with spaces before counting. That includes punctuation inside
source references: `path/to/file.py:42` counts as five normalised words (`path`, `to`, `file`, `py`,
`42`). This is the existing calibrated word unit, not a path-, URL-, or module-specific tokenizer.
A docstring is counted as the string Python reads from it, so an escape such as `\n` is not a word.

### What `TPX003` compares: narrative prose, not the reference scaffolding

A block takes part in `TPX003` only if it spans at least **two physical lines and eight
normalised words**. One-line blocks such as `"""Initialize the class."""` dominate exact duplicate
pairs on the measured corpus (`corpus/REPORT.md`, *Minimum prose-block size*). The eight words must
also be left once the scaffolding below is discarded, so a parameter table cannot lift a bare
summary over the floor; an operator such as `>` is compared but is not a word, and a comment line
without a letter or digit, such as the `# -----` around a heading, is not a line. The floor applies to `TPX003` only; short blocks still reach `TPX001` /
`TPX002`.

A docstring left with a single line joins only an identical one. That line is the summary, a template
each callable fills in, so one changed word makes it another claim rather than a near copy.

A block that names another module of the run is not compared: it already points at the owner of what
it says. The name is a path ending in `.py` or a dotted module path of two parts or more
(`core/limits.py`, `pkg.core.limits.LIMIT`); a single word, a module outside the run, the block's
own module (also through its package) and a name inside a tool directive do not count.
In `cli/limits.py`, `limits.py` can refer to the file itself. Both `core/limits.py` and
`core.limits.DEFAULT` point elsewhere when `core/limits.py` is in the run.

A file that `.gitattributes` marks `linguist-generated` or `linguist-vendored`, as GitHub reads those
attributes, takes no part in `TPX003`: nobody can merge copies a generator writes. Its volume still
counts. Every `.gitattributes` from the file's directory up to the repository root applies, with
git's precedence: the deeper file wins, then the last line naming the attribute. `attr=false`,
`-attr` and `!attr` do not mark, nor does a line git refuses, such as one ending in `# comment`;
macros, a symlinked `.gitattributes`, `.git/info/attributes` and the global file are not read, and a
POSIX class such as `[[:lower:]]` matches nothing.

Neither does a file whose own header, the comments and module docstring before its first statement,
says a tool writes it: a line with `@generated`, one with `generated` and `do not edit` (or `don't
edit`, `do not modify`), or one opening with `Generated by` or `Generated from`, also as
`Auto-generated`, `Automatically generated` or `This file was generated`. In a docstring that
opening needs its capital.

A cluster is not reported when every member is the docstring of a public module, class or function.
`help()` shows each of them with its own object, so as a rule none can be deleted. An override that
repeats its base and a wrapper that repeats what it calls could be, and are missed too. Two classes
or functions over the same code, at least two statements of it, are one copied whole, and the
cluster is reported; the code of a module is not compared, so a module copied under another name is
missed. One member of any other kind, and the cluster is reported with all of them: a comment, a
name opening with `_` (the method `__init__` included, a package's `__init__.py` not), anything
inside a private class or a function, a `test_` function or module, a `Test` class. A module's name
says nothing about the names in it: `load` in `_cache.py` is public.

A copied file is one copy to merge, not one explanation per block: a cluster is not reported when its
members sit in files of one name, one member in each, every two of which share at least 70% of the
smaller file's distinct lines, as the run read them.

Inside a git repository, `TPX003` also leaves alone the copies a self-contained tree keeps on
purpose, read from the file's path below the repository root:

- a file below a `migrations` or `alembic` directory takes no part, and its volume still counts: a
  migration is a frozen snapshot;
- so does a file below an example directory, which is written to be read alone. The names, in any
  case: `examples`, `example`, `samples`, `sample`, `cookbook`, `cookbooks`, `demo`, `demos`,
  `tutorial`, `tutorials`, `notebooks`, `recipes`, `quickstart`, `quickstarts`;
- a cluster whose every member sits in a `skills/<name>` or `plugins/<name>` bundle, in at least two
  bundles, is not reported: each bundle ships alone. The outermost such directory names the bundle,
  so copies inside one bundle are still reported.

A cluster with a member outside the bundles is reported whole. Outside a repository nothing is a
tree. `skip-self-contained-trees = false` compares and reports all of these, copied files included.

`TPX003` does not compare the whole block. It compares the **narrative** — the block with its
API-reference scaffolding discarded first — because a finding says *"this explanation is written
twice, delete or merge one copy"*, and for a parameter table that advice cannot be taken. `help(post)`
and `help(put)` each need their own table, so merging them can only make the reference worse.

Measured on a hand-annotated sample (`corpus/annotations.md` §1.2–1.3): the templated
`requests.post`/`put`/`patch` docstrings, which repeat byte for byte apart from the HTTP verb, score
**0.898**, while a cluster annotated as a genuine finding goes down to **0.750**. The two classes
overlap, so no similarity threshold separates them — which is why the rule compares less rather than
demanding more.

Discarded, and nothing else is:

| Style | What is discarded |
| --- | --- |
| Google | a line that is exactly `Args:`, `Attributes:`, `Keyword Args:`, `Raises:`, `Returns:` or `Yields:`, plus the blank and deeper-indented lines under it |
| Sphinx / reST | a line opening `:param …:`, `:arg …:`, `:type …:`, `:return:`, `:returns:`, `:rtype:`, `:raise…:`, `:key…:`, `:var…:`, `:ivar …:`, `:cvar …:`, `:except…:` or `:yield…:` (also `:parameter …:` and `:argument …:`), plus its deeper-indented continuation lines. The closing colon must be followed by whitespace or the end of the line, and the six names that take no argument (`:return:`, `:returns:`, `:rtype:`, `:vartype:`, `:yield:`, `:yields:`) must stand alone — `` :return:`x` `` is a role and `:return policy:` is an unlisted field, and both stay narrative |
| NumPy | `Parameters`, `Returns`, `Raises`, `Yields`, `Attributes` or `Keyword Arguments` **underlined by a row of dashes exactly as long as the name** at the same indentation, plus its body up to the next underlined header or a line indented less than the name. A mismatched underline is a malformed docstring, not a section, and the whole thing stays narrative |
| Examples | a fenced ` ``` ` block through its closing fence, and a `>>>` doctest run together with the `>>>`/`...` lines that continue it. A prompt must be followed by whitespace or end the line — `>>>text` is what `doctest` itself refuses to parse, so it stays narrative. The example's **output** is narrative and is kept |

Everything else stays narrative, on purpose and in this direction on purpose:

- a section header outside those lists — `Example:`, `Note:`, `Notes:`, `See Also` — is prose about
  the callable, and so is its body;
- an *inline* reST role such as ``:class:`Response` `` opening a line is a cross-reference inside a
  sentence, not a field entry;
- a `Returns` line with no dashes under it is an English word, not a NumPy section;
- an unterminated fence is not a fence;
- a comment run is narrative in full — the grammar reads a line's trimmed text, and `# Args:` is not
  `Args:` — with two exceptions that are not compared at all, though volume still counts them:
  - a module header: a comment that ends before the module's first statement after its docstring
    (licence, authorship, a rationale placed there);
  - commented-out code: a run that, without its `#` markers and shared indentation, parses as Python
    with `=` or a bracket outside comments and strings. A list of bare names parses too, so it stays
    narrative.

Apart from those two exceptions, every one of those is a case the parser does **not** recognise, and
each one keeps more text in the comparison. That bias is deliberate: an unrecognised construct can
only preserve a finding, never invent one, whereas the opposite bias would delete findings through a
parser bug silently.

A block whose narrative is shorter than **eight words** — a docstring that is nothing but a parameter
table, or one left with a bare `Send.` — takes no part in `TPX003` at all: once the table is
discarded there is not enough explanation left to have been said twice. Such a block still counts in
full towards `TPX001` and `TPX002`, which measure volume rather than repetition.

**What this floor does not do.** Two unrelated callables, not both public, whose narratives are the *same* templated
summary of eight words or more are still reported as one finding. That is the templated-summary
class described in `corpus/annotations.md` §1.5, and §1.5 records the measurement showing it cannot
be separated by raising the similarity threshold either — a genuine finding sits at the same score.
Closing it needs a rule about templated summary lines, which is a judgement rather than a grammar.

## Suppressions

Silence deliberate repetition, or a long block that earns its length, without disabling the rule for
the whole file. The marker goes on the physical line **directly above the block** — one rule for
comments and docstrings alike:

```python
# !TPX003
# The retry contract is restated here on purpose, so this module can be read on
# its own without opening the client it talks to.


def settle(batch):
    # !TPX002
    """Fold a batch into the ledger.

    The long explanation of why settlement waits for the nightly cut-off lives
    here rather than in the wiki, because it is the reason this function exists
    and it is the first thing anyone changing it needs to know.
    """
    return batch
```

For a docstring that means *inside* the body, between `def`/`class` and the literal — **not** above
the `def` line, unless the docstring is on that line too: `def f(): "…"`.

A marker silences the whole block it heads, and a comment block extends across blank lines, so a
marker above a short comment also covers the comment groups below it that are separated from it by
nothing that carries content.

### Marker grammar

```python
# !TPX002                          one rule
# !TPX001,TPX002                   several, comma-separated
# !TPX*                            every rule on this block
# !TPX002 the table below is the contract   anything after the codes is your reason
```

The space after `#` is required: `#!TPX002` is not a marker. That is deliberate — without the rule, a
shebang like `#!/usr/bin/env python` sitting above a module docstring would parse as a marker with an
unrecognised code.

Codes are separated by a comma without a space, and the reason by a space without a colon. In
`# !TPX001, TPX003` and `# !TPX001, TPX003: why` the second code is already part of the reason and
silences nothing; above a block where a typo in a code would warn, this warns too. The working form is
`# !TPX001,TPX003 why`.

`TPX*` is a **literal token, not a glob**. `TPX0*`, `TP*` and any other starred form are simply
unrecognised codes: they warn and suppress nothing.

Codes are upper-case. A typo in the code is loud where it matters: above a block that is over its word
limit, or large enough for `TPX003`, `TPX02`, `TPX999` and `tpx002` each produce a warning naming the
file and line. A comment directly above a block that looks like it was meant to be
a marker but is not one also warns, so a forgotten `!` does not fail silently.

## Repository configuration

Turn a rule off repository-wide, or move a limit, in `pyproject.toml`. The nearest one with a
`[tool.tooprolix]` table, at or above each selected path, is resolved before any source is read:

```toml
[tool.tooprolix]
ignore = ["TPX003"]
exclude = ["tests/fixtures", "vendor", "*_pb2.py"]
comment-max-volume = 100
docstring-max-volume = 200
duplicate-min-similarity = 0.75
skip-self-contained-trees = false

[tool.tooprolix.per-file-comment-max-volume]
"src/strict/" = 0
"legacy/**" = 300

[tool.tooprolix.per-file-docstring-max-volume]
"tests/**" = 0
```

A limit of `0` bans that kind of prose: every comment or docstring is a finding, reported as
`comments are not allowed here` or `docstrings are not allowed here`. The `per-file-*-max-volume`
tables set a limit for the files a glob matches, lower or higher than the global one. Their globs
read exactly like `exclude` entries (see the path shapes below), and a directory glob covers
everything under it. When several globs match one file, the **smallest** limit applies, so table
order never decides and a broader glob cannot lift a ban. An opt-out marker silences a banned block
like any other finding.

`skip-self-contained-trees` defaults to `true`; `false` makes `TPX003` treat migrations, examples,
bundles and copied files like any other code (see *What `TPX003` compares*).

`duplicate-min-similarity` is the Jaccard score at or above which `TPX003` joins two blocks:
default `0.75`, from `0.5` to `1.0`; `weakest.similarity` in the JSON output shows where each
cluster sits. Precision, the dry run and the holdout rounds alike, was measured only at `0.75`.
`1.0` keeps only blocks with identical three-word shingle sets: exact copies, plus the rare text that
only repeats or reorders the same phrases. Between 0.6 and 0.9 each 0.05 step removes 112 to 267 of
the ten repositories' near clusters, with no knee (`corpus/REPORT.md` §2).

The docstring default was chosen by the price of false positives. The comment default fell from
150 to 100 after a blind review of 60 comments of 101–150 words drawn evenly across the ten: two
judges disagreed on 25, the owner settled them, and 38 were worth shortening. Ceiling, findings on a hand-audited repository:

| `docstring-max-volume` | `TPX002` | `comment-max-volume` | `TPX001` |
|---|---|---|---|
| 150 | 15 | **100** | **6** |
| **200** | **8** | 150 | 2 |
| 250 | 3 | 200 | 1 |
| 300 | 2 | 250 | 1 |

Floor, findings per corpus repository at the defaults, over every block of at least one word:

| repository | docstring blocks | `TPX002` | comment blocks | `TPX001` |
|---|---|---|---|---|
| `openai-agents-python` | 3969 | 14 | 5193 | 3 |
| `crewAI` | 9114 | 21 | 2236 | 0 |
| `langgraph` | 3175 | 74 | 5529 | 6 |
| `OpenHands` | 7203 | 12 | 10871 | 15 |
| `pydantic` | 1473 | 46 | 3669 | 10 |
| `requests` | 311 | 3 | 512 | 4 |
| `AutoGPT` | 31005 | 284 | 31784 | 165 |
| `llama_index` | 11526 | 88 | 12331 | 16 |
| `django` | 9100 | 16 | 17903 | 28 |
| `scikit-learn` | 5834 | 678 | 18383 | 297 |

Comments get a lower limit because the population is shorter: the 99th percentile is 75 words for
comments and 260 for docstrings across the ten, and comments are shorter in every one of them.

A rule listed in `ignore` **cannot** be switched back on by a marker — configuration wins over an
in-file annotation, so disabling a rule centrally really disables it.

`exclude` is a measurement boundary, not a filter on findings: excluded paths are never opened, they
appear in the JSON document's `excluded` list, and the text output stays silent about them. A path
named on the command line is checked even when an entry matches it. Excluding
every measurable file is legal and reported on stderr.

At **most one configuration source** is used per run: every selected path must resolve to the same
one. The search skips a `pyproject.toml` without a `[tool.tooprolix]` table and goes on upwards, past a
repository root too, so a workspace package is checked with the root table. A file on the way that
cannot be read or parsed is an exit-2 error. An empty table gives a package the defaults, and is still
a source of its own. Paths for which no table is found share the defaults. A configured and an
unconfigured path, or paths configured by different files, are refused with exit 2 rather than making
argument order choose limits or exclusions. Each file is read once per invocation.
Configuration is not hierarchical: a `pyproject.toml` that sits *below a selected directory* is never read, and its `exclude` does not
apply to a run started above it.

### `exclude` path shapes

Every glob resolves against the configuration file's own directory, not against the working
directory — so one rule means the same thing run from the project root and run from a package
inside it.

The shape of the entry decides the depth:

| entry | what it selects |
|---|---|
| `vendor` | every `vendor` at any depth |
| `vendor/` | only the `vendor` **directory** beside this file |
| `./vendor` | only the `vendor` beside this file, file or directory |
| `/vendor` | **refused**, exit 2 — write `./vendor` |

Measured against ruff 0.16.0 on a tree holding `vendor/a.py` and `sub/vendor/b.py`: the first three
rows match it exactly. The fourth is a deliberate divergence, and the reason is that ruff has no one
behaviour to copy — a leading `/` means opposite things there depending on the shape that follows
it. Measured on that same tree: `exclude = ["/vendor"]` excludes **nothing**, while
`exclude = ["/*.py"]` and `exclude = ["/**/*.py"]` exclude **everything**. Picking either reading
would silently disagree with ruff for the other, so the whole class is refused instead.

The refusal quotes the entry back as written, minus the leading slash, so `/vendor/` is told to
write `./vendor/` — keeping the trailing slash, which is a narrower rule than `./vendor`. No
any-depth alternative is suggested: a glob containing a `/` is matched as one complete path relative
to the configuration file, so `vendor/generated` selects only the root one and never matches at any
depth.
