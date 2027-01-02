# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.9.0](https://github.com/golyshevskii/tooprolix/compare/v0.8.3...v0.9.0) - 2027-01-02

### Fixed

- *(cli)* warn about a code after a comma and a space in a marker ([#150](https://github.com/golyshevskii/tooprolix/pull/150))
- *(config)* [**breaking**] look above a pyproject.toml without the tooprolix table ([#148](https://github.com/golyshevskii/tooprolix/pull/148))

## [0.8.3](https://github.com/golyshevskii/tooprolix/compare/v0.8.2...v0.8.3) - 2027-01-01

### Fixed

- *(walk)* stop the .gitignore search at the repository root ([#145](https://github.com/golyshevskii/tooprolix/pull/145))
- *(walk)* report a symlinked directory that was not read ([#144](https://github.com/golyshevskii/tooprolix/pull/144))
- *(walk)* respect .git/info/exclude in a linked worktree ([#143](https://github.com/golyshevskii/tooprolix/pull/143))
- *(extract)* treat a trailing tooweak marker as a tool directive ([#137](https://github.com/golyshevskii/tooprolix/pull/137))

### Other

- *(issues)* add a template with rules for people and AI agents ([#139](https://github.com/golyshevskii/tooprolix/pull/139))

## [0.8.2](https://github.com/golyshevskii/tooprolix/compare/v0.8.1...v0.8.2) - 2026-12-27

### Other

- limit own comments to 50 words and docstrings to 150 ([#135](https://github.com/golyshevskii/tooprolix/pull/135))
- update release-plz to 0.5.1 ([#134](https://github.com/golyshevskii/tooprolix/pull/134))

## [0.8.1](https://github.com/golyshevskii/tooprolix/compare/v0.8.0...v0.8.1) - 2026-12-23

### Fixed

- count a docstring by its value, keep prose that resembles a directive and name a mistyped path ([#131](https://github.com/golyshevskii/tooprolix/pull/131))

### Other

- mark the package as beta ([#133](https://github.com/golyshevskii/tooprolix/pull/133))
- publish a Linux ARM64 wheel ([#130](https://github.com/golyshevskii/tooprolix/pull/130))

## [0.8.0](https://github.com/golyshevskii/tooprolix/compare/v0.7.3...v0.8.0) - 2026-12-22

### Added

- *(duplicate)* [**breaking**] release TPX003 after a green holdout round 7 ([#125](https://github.com/golyshevskii/tooprolix/pull/125))

### Fixed

- *(volume)* count only a docstring's words and let a zero limit ban wordless prose ([#128](https://github.com/golyshevskii/tooprolix/pull/128))
- survive very deep expressions and thousands of copied files ([#127](https://github.com/golyshevskii/tooprolix/pull/127))

### Other

- match the documentation and the release checks to what ships ([#129](https://github.com/golyshevskii/tooprolix/pull/129))

## [0.7.3](https://github.com/golyshevskii/tooprolix/compare/v0.7.2...v0.7.3) - 2026-12-19

### Fixed

- *(cli)* report distinct skipped symlinks and honor leading hashes in per-file globs ([#122](https://github.com/golyshevskii/tooprolix/pull/122))
- *(extract)* grow the stack for deeply nested Python in library calls ([#121](https://github.com/golyshevskii/tooprolix/pull/121))

### Other

- license under MIT OR Apache-2.0 ([#124](https://github.com/golyshevskii/tooprolix/pull/124))

## [0.7.2](https://github.com/golyshevskii/tooprolix/compare/v0.7.1...v0.7.2) - 2026-12-16

### Fixed

- *(citations)* distinguish qualified references to same-named modules ([#120](https://github.com/golyshevskii/tooprolix/pull/120))
- *(extract)* keep prose outside valid Python header positions ([#119](https://github.com/golyshevskii/tooprolix/pull/119))
- *(cli)* honor explicit symlinks and preserve reports on stderr failure ([#118](https://github.com/golyshevskii/tooprolix/pull/118))

### Other

- *(readme)* shrink the TPX logo gif ([#116](https://github.com/golyshevskii/tooprolix/pull/116))
- *(readme)* replace the logo with the TPX wordmark ([#114](https://github.com/golyshevskii/tooprolix/pull/114))

## [0.7.1](https://github.com/golyshevskii/tooprolix/compare/v0.7.0...v0.7.1) - 2026-12-12

### Added

- *(duplicate)* compare explanations, not summaries, copied files, citations or tool directives, in TPX003 ([#111](https://github.com/golyshevskii/tooprolix/pull/111))

### Other

- refuse to compile with panic = "abort" and drop the panic example ([#113](https://github.com/golyshevskii/tooprolix/pull/113))

## [0.7.0](https://github.com/golyshevskii/tooprolix/compare/v0.6.1...v0.7.0) - 2026-12-09

### Added

- *(duplicate)* [**breaking**] make the TPX003 similarity threshold configurable ([#109](https://github.com/golyshevskii/tooprolix/pull/109))
- *(volume)* [**breaking**] lower the default comment limit to 100 words ([#108](https://github.com/golyshevskii/tooprolix/pull/108))

### Other

- *(corpus)* extend the golden set to ten and pin runs by hash ([#107](https://github.com/golyshevskii/tooprolix/pull/107))
- *(duplicate)* compare shingle ranks, not word triples, in TPX003 ([#105](https://github.com/golyshevskii/tooprolix/pull/105))

## [0.6.1](https://github.com/golyshevskii/tooprolix/compare/v0.6.0...v0.6.1) - 2026-12-06

### Other

- *(cli)* parse files on every core and stop per-file rework ([#102](https://github.com/golyshevskii/tooprolix/pull/102))
- *(corpus)* regenerate runs and re-pin dry-run evidence to v0.6.0 ([#103](https://github.com/golyshevskii/tooprolix/pull/103))

## [0.6.0](https://github.com/golyshevskii/tooprolix/compare/v0.5.11...v0.6.0) - 2026-12-06

### Added

- *(duplicate)* [**breaking**] move TPX003 to preview after a red holdout round 4 ([#101](https://github.com/golyshevskii/tooprolix/pull/101))
- *(duplicate)* skip migrations and self-contained example and bundle copies in TPX003 ([#100](https://github.com/golyshevskii/tooprolix/pull/100))
- *(duplicate)* skip linguist-generated and vendored files in TPX003 ([#99](https://github.com/golyshevskii/tooprolix/pull/99))

### Fixed

- *(duplicate)* skip post-docstring headers and commented-out code in TPX003 ([#98](https://github.com/golyshevskii/tooprolix/pull/98))

### Other

- *(duplicate)* skip pairs already in one TPX003 cluster ([#96](https://github.com/golyshevskii/tooprolix/pull/96))

## [0.5.11](https://github.com/golyshevskii/tooprolix/compare/v0.5.10...v0.5.11) - 2026-12-05

### Fixed

- *(duplicate)* do not compare module headers in TPX003 ([#95](https://github.com/golyshevskii/tooprolix/pull/95))
- *(rules)* require a word boundary before a code named in a comment ([#92](https://github.com/golyshevskii/tooprolix/pull/92))

### Other

- hold own comments to the TPX001 limit and fold holdout round 2 in ([#94](https://github.com/golyshevskii/tooprolix/pull/94))
- *(duplicate)* index only the rarest shingles of each block ([#90](https://github.com/golyshevskii/tooprolix/pull/90))

## [0.5.10](https://github.com/golyshevskii/tooprolix/compare/v0.5.9...v0.5.10) - 2026-12-02

### Other

- *(deps)* bump ruff crates to 0.0.23 ([#88](https://github.com/golyshevskii/tooprolix/pull/88))

## [0.5.9](https://github.com/golyshevskii/tooprolix/compare/v0.5.8...v0.5.9) - 2026-12-01

### Other

- refresh stale documentation and cut duplication ([#87](https://github.com/golyshevskii/tooprolix/pull/87))
- *(docs)* trim redundant comments and docstrings ([#85](https://github.com/golyshevskii/tooprolix/pull/85))

## [0.5.8](https://github.com/golyshevskii/tooprolix/compare/v0.5.7...v0.5.8) - 2026-11-30

### Added

- *(config)* add per-file volume limits ([#83](https://github.com/golyshevskii/tooprolix/pull/83))

### Fixed

- *(extract)* measure trailing comments ([#81](https://github.com/golyshevskii/tooprolix/pull/81))

## [0.5.7](https://github.com/golyshevskii/tooprolix/compare/v0.5.6...v0.5.7) - 2026-11-07

### Fixed

- *(corpus)* validate run structure before health checks ([#79](https://github.com/golyshevskii/tooprolix/pull/79))
- *(extract)* honor python physical line endings ([#77](https://github.com/golyshevskii/tooprolix/pull/77))

### Other

- *(cli)* reuse configuration preparation across explicit paths ([#80](https://github.com/golyshevskii/tooprolix/pull/80))

## [0.5.6](https://github.com/golyshevskii/tooprolix/compare/v0.5.5...v0.5.6) - 2026-11-04

### Fixed

- *(corpus)* validate clusters before selecting populations ([#76](https://github.com/golyshevskii/tooprolix/pull/76))
- *(cli)* share volume eligibility and correct contract docs ([#75](https://github.com/golyshevskii/tooprolix/pull/75))
- *(cli)* deduplicate marker diagnostics ([#73](https://github.com/golyshevskii/tooprolix/pull/73))

## [0.5.5](https://github.com/golyshevskii/tooprolix/compare/v0.5.4...v0.5.5) - 2026-08-19

### Fixed

- prevent blank lines from bypassing comment volume limits ([#72](https://github.com/golyshevskii/tooprolix/pull/72))

### Other

- remove the public TPX004 reservation ([#70](https://github.com/golyshevskii/tooprolix/pull/70))

## [0.5.4](https://github.com/golyshevskii/tooprolix/compare/v0.5.3...v0.5.4) - 2026-08-04

### Fixed

- fail loudly on invalid build provenance ([#69](https://github.com/golyshevskii/tooprolix/pull/69))
- apply volume limits to one-line prose ([#67](https://github.com/golyshevskii/tooprolix/pull/67))

## [0.5.3](https://github.com/golyshevskii/tooprolix/compare/v0.5.2...v0.5.3) - 2026-08-03

### Added

- accept multiple explicit check paths ([#66](https://github.com/golyshevskii/tooprolix/pull/66))

### Other

- clarify project metadata ([#64](https://github.com/golyshevskii/tooprolix/pull/64))

## [0.5.2](https://github.com/golyshevskii/tooprolix/compare/v0.5.1...v0.5.2) - 2026-08-02

### Added

- summarize non-clean text output ([#61](https://github.com/golyshevskii/tooprolix/pull/61))

### Other

- make Quick start executable ([#63](https://github.com/golyshevskii/tooprolix/pull/63))
- Update Python required version badge

## [0.5.1](https://github.com/golyshevskii/tooprolix/compare/v0.5.0...v0.5.1) - 2026-08-02

### Other

- prepare trusted PyPI publishing ([#59](https://github.com/golyshevskii/tooprolix/pull/59))
- bundle third-party license texts ([#58](https://github.com/golyshevskii/tooprolix/pull/58))
- *(ci)* align protection contract with current checks ([#57](https://github.com/golyshevskii/tooprolix/pull/57))
- Create FUNDING.yml

## [0.5.0](https://github.com/golyshevskii/tooprolix/compare/v0.4.8...v0.5.0) - 2026-08-02

### Added

- *(config)* [**breaking**] give each exclude spelling the depth it names, and refuse a leading / ([#54](https://github.com/golyshevskii/tooprolix/pull/54))

## [0.4.8](https://github.com/golyshevskii/tooprolix/compare/v0.4.7...v0.4.8) - 2026-08-01

### Other

- run ordinary CI on the exact tag, refuse a stale release tree, and stop rebuilding what is already built ([#52](https://github.com/golyshevskii/tooprolix/pull/52))

## [0.4.7](https://github.com/golyshevskii/tooprolix/compare/v0.4.6...v0.4.7) - 2026-08-01

### Other

- audit the Python surface and close three guards that could not fail ([#50](https://github.com/golyshevskii/tooprolix/pull/50))

## [0.4.6](https://github.com/golyshevskii/tooprolix/compare/v0.4.5...v0.4.6) - 2026-08-01

### Other

- delete an unreachable branch, a misplaced doc and a duplicated fold ([#48](https://github.com/golyshevskii/tooprolix/pull/48))
- added tooprolix assets & updated README.md badges and description ([#46](https://github.com/golyshevskii/tooprolix/pull/46))

## [0.4.5](https://github.com/golyshevskii/tooprolix/compare/v0.4.4...v0.4.5) - 2026-08-01

### Other

- audit coverage against release risks and fix a 20-point measurement error ([#44](https://github.com/golyshevskii/tooprolix/pull/44))
- trim docs and contributing prose to claims that are pinned or dated ([#42](https://github.com/golyshevskii/tooprolix/pull/42))

## [0.4.4](https://github.com/golyshevskii/tooprolix/compare/v0.4.3...v0.4.4) - 2026-07-31

### Other

- trim comment and docstring prose, and pin or date every factual claim ([#40](https://github.com/golyshevskii/tooprolix/pull/40))

## [0.4.3](https://github.com/golyshevskii/tooprolix/compare/v0.4.2...v0.4.3) - 2026-07-31

### Added

- install and run on Python 3.11+, keeping the corpus tooling on 3.12+ ([#36](https://github.com/golyshevskii/tooprolix/pull/36))

### Fixed

- key the artifact build's concurrency on the commit, not the branch ([#38](https://github.com/golyshevskii/tooprolix/pull/38))

## [0.4.2](https://github.com/golyshevskii/tooprolix/compare/v0.4.1...v0.4.2) - 2026-07-31

### Other

- Merge pull request #34 from golyshevskii/feat/binary-wheel-and-packaging-matrix

## [0.4.1](https://github.com/golyshevskii/tooprolix/compare/v0.4.0...v0.4.1) - 2026-07-31

### Fixed

- anchor detector provenance to a commit a squash merge cannot delete ([#32](https://github.com/golyshevskii/tooprolix/pull/32))
- close the anti-false-positive gate on a held-out reference, and repair the operator rule it exposed ([#30](https://github.com/golyshevskii/tooprolix/pull/30))

## [0.4.0](https://github.com/golyshevskii/tooprolix/compare/v0.3.8...v0.4.0) - 2026-07-30

### Added

- [**breaking**] compare only narrative prose in TPX003, excluding API-reference scaffolding ([#28](https://github.com/golyshevskii/tooprolix/pull/28))

## [0.3.8](https://github.com/golyshevskii/tooprolix/compare/v0.3.7...v0.3.8) - 2026-07-30

### Other

- close the AC3 line-rate budget on the adversarial near-duplicate case ([#26](https://github.com/golyshevskii/tooprolix/pull/26))

## [0.3.7](https://github.com/golyshevskii/tooprolix/compare/v0.3.6...v0.3.7) - 2026-07-29

### Other

- simplify and harden the release contract ([#24](https://github.com/golyshevskii/tooprolix/pull/24))

## [0.3.6](https://github.com/golyshevskii/tooprolix/compare/v0.3.5...v0.3.6) - 2026-07-29

### Fixed

- audit the Python tests with /pytest-testing, and close what could not fail ([#21](https://github.com/golyshevskii/tooprolix/pull/21))

## [0.3.5](https://github.com/golyshevskii/tooprolix/compare/v0.3.4...v0.3.5) - 2026-07-29

### Fixed

- take the branch evidence from the API, not from the squash body
- grade the subject that lands, not only the title before the merge

### Other

- cut the release-contract gate to the part config cannot replace
- gate the PR title and document what decides the version

## [0.3.4](https://github.com/golyshevskii/tooprolix/compare/v0.3.3...v0.3.4) - 2026-07-29

### Other

- Audit the Rust code with /rust-skills, and close what it found ([#17](https://github.com/golyshevskii/tooprolix/pull/17))

## [0.3.3](https://github.com/golyshevskii/tooprolix/compare/v0.3.2...v0.3.3) - 2026-07-29

### Other

- measure coverage in both languages, and make the numbers trustworthy ([#15](https://github.com/golyshevskii/tooprolix/pull/15))

## [0.3.2](https://github.com/golyshevskii/tooprolix/compare/v0.3.1...v0.3.2) - 2026-07-29

### Added

- add `--version` and `--rules` to the discovery surface ([#13](https://github.com/golyshevskii/tooprolix/pull/13))

## [0.3.1](https://github.com/golyshevskii/tooprolix/compare/v0.3.0...v0.3.1) - 2026-07-28

### Added

- address findings by line range and announce a clean run ([#11](https://github.com/golyshevskii/tooprolix/pull/11))

## [0.3.0](https://github.com/golyshevskii/tooprolix/compare/v0.2.1...v0.3.0) - 2026-07-28

### Added

- [**breaking**] report findings from a tree that was not read whole ([#9](https://github.com/golyshevskii/tooprolix/pull/9))

## [0.2.1](https://github.com/golyshevskii/tooprolix/compare/v0.2.0...v0.2.1) - 2026-07-28

### Added

- add the `exclude` key to [tool.tooprolix] ([#7](https://github.com/golyshevskii/tooprolix/pull/7))

## [0.2.0](https://github.com/golyshevskii/tooprolix/compare/v0.1.0...v0.2.0) - 2026-07-27

### Added

- [**breaking**] replace the opt-out marker with `# !TPX00N` ([#5](https://github.com/golyshevskii/tooprolix/pull/5))

## [0.1.0](https://github.com/golyshevskii/tooprolix/releases/tag/v0.1.0) - 2026-07-27

### Added

- gate pyo3 behind a feature and ship the tooprolix command

### Fixed

- read the binary cargo reports, not a hardcoded target path
- make the AC1 and install-smoke guards grade the artifact

### Other

- settle the volume unit on words
- tooprolix 0.1.0: a prose-volume and duplicate-prose linter for Python
