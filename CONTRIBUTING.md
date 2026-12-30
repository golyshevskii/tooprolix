# Contributing to tooprolix

## Issues

Report a bug or suggest an improvement in [Issues](https://github.com/golyshevskii/tooprolix/issues). People and AI
agents follow the same rules, in [the template](.github/ISSUE_TEMPLATE/report.md).

## Pull request titles and release versions

Every ordinary pull request title must follow
[Conventional Commits](https://www.conventionalcommits.org/):

```text
<type>(<optional scope>)!: <imperative summary>
```

The `!` is optional and marks a breaking change. Allowed types are `feat`, `fix`, `perf`,
`refactor`, `test`, `docs`, `chore`, `ci` and `build`.

release-plz derives the next version from the commits that land on `main`. The merge policy:

- ordinary contributor PRs are **squash-merged**, so the validated PR title is the landed commit;
- `release-plz-*` Release PRs use a **merge commit**, preserving the exact reviewed release commit;
- rebase merge is disabled.

GitHub cannot select a merge method by PR kind, so the maintainer applies the Release PR exception.

The version effect is release-plz's native Cargo SemVer behaviour, measured with release-plz
0.5.1:

| landed commit | while the crate is `0.x` | after `1.0.0` |
|---|---|---|
| `fix:` and other non-breaking types | patch | patch |
| `feat:` | patch | minor |
| `feat!:` / `fix!:` / `BREAKING CHANGE:` | minor | major |
| any type with an API break that `cargo-semver-checks` finds | minor | major |

`cargo-semver-checks` finds a removed public function but not a changed return type, so mark every
breaking change with `!`.

There is no automatic major release before `1.0.0`; choosing `1.0.0` is a deliberate API-stability
decision. Do not enable `features_always_increment_minor`: release-plz documents that it violates
Cargo SemVer for `0.x`. `v0.3.4` should have been `v0.4.0`; it is knowingly left as released.

## Never edit versions or the changelog by hand

release-plz writes `[package] version` in `Cargo.toml` and `CHANGELOG.md`. `pyproject.toml` has no
version field: `dynamic = ["version"]` takes it from `Cargo.toml`, so there is one number to bump.

Merging the Release PR creates the tag and the GitHub release. The two registries differ:

- **crates.io is off** — `[workspace] publish = false` in `release-plz.toml` keeps release-plz to
  version, changelog, tag and GitHub release, and `release-plz.yml` withholds
  `CARGO_REGISTRY_TOKEN` as a backstop;
- **PyPI is tag-only** — `build-artifacts.yml` records the exact artifact manifest, then its `pypi`
  environment uses Trusted Publishing after approval. No API token is stored.

## Release day

Environment approval is the boundary between verification and upload. Set the tag first:

```bash
TAG=vX.Y.Z   # the tag being released
VERSION="${TAG#v}"
```

1. Wait for `CI` and `Build artifacts` through `PyPI release manifest` to finish for the tag push.
   Download both runs' raw job payloads, then run:

   ```bash
   python scripts/check_tag_jobs.py --tag-sha "$(git rev-parse "$TAG^{commit}")" \
     --tag-name "$TAG" ci.json artifacts.json
   ```

2. Review `release-manifest-<run-id>` against the tag target/tree SHA, run ID, exact five filenames,
   sizes and SHA-256 hashes. `PyPI release manifest` is the last required preapproval job;
   `Publish to PyPI` is intentionally absent from that list because it is waiting for this approval.
3. Approve the `pypi` environment only after steps 1–2 pass.
4. Refresh the artifact run's raw jobs payload and require the same unique publish job to have
   concluded `success`:

   ```bash
   gh api repos/golyshevskii/tooprolix/actions/runs/<artifact-run>/jobs \
     --paginate > artifacts-after.json
   python scripts/check_tag_jobs.py --postupload \
     --tag-sha "$(git rev-parse "$TAG^{commit}")" --tag-name "$TAG" \
     ci.json artifacts-after.json
   ```

5. Freshly download all five files for this release from PyPI into an otherwise empty `pypi-files/`
   directory, then compare the exact names, sizes and SHA-256 hashes with the approved manifest:

   ```bash
   python scripts/check_release_manifest.py --version "$VERSION" \
     release-manifest.txt pypi-files
   ```

## Run the gates before you push

CI runs all eight of these on every pull request:

```bash
make lint.check       # ruff format --check + ruff check   -> CI job "ci-python"
make type             # ty                                 -> CI job "ci-python"
make test             # pytest, tests/unit/                -> CI job "ci-python"
make rust.fmt.check   # cargo fmt --check                  -> CI job "ci-rust"
make rust.lint        # cargo clippy -D warnings           -> CI job "ci-rust"
make rust.build       # cargo build                        -> CI job "ci-rust"
make rust.test        # cargo test                         -> CI job "ci-rust"
make rust.doc         # cargo doc, warnings are errors      -> CI job "cargo-doc"
```

`make rust.doc` sets `RUSTDOCFLAGS="-D warnings"`: plain `cargo doc` exits 0 on a broken intra-doc
link.

Branch protection requires exactly `ci-required` and `release-contract`, with the branch up to
date. `ci-required` runs with `if: always()` and fails unless `ci-python`, `ci-rust` and `cargo-doc`
all succeed. The `coverage` job is advisory: it protects the measuring instrument, not the shipped
artifact. `release-contract` validates the PR title from the base branch's workflow and never runs
PR code. CI also runs after a merge on `main`, so the landed commit is graded too.

`make rust.fmt` and `make lint.fix` are the fixing counterparts. `make help` lists everything.

## Toolchains

- Rust is pinned in `rust-toolchain.toml` (with `clippy`, `rustfmt` and `llvm-tools`); the reason
  is in its comment. Do not run the gates on `stable`.
- Python comes from `uv`, with two floors:
  - the **distribution** runs on **≥ 3.11** (`requires-python`): the wheel carries a native
    executable and no Python, and `build-artifacts.yml` smokes every artifact on 3.11;
  - **development** needs **≥ 3.12**: `corpus/measure.py` refuses older interpreters
    (`MIN_INTERPRETER`, PEP 701 f-string tokens), so `make test` fails on 3.11. CI runs 3.14.

  ruff's `target-version` and ty's `python-version` are inferred from `requires-python` (3.11),
  because `build-artifacts.yml` runs `scripts/*.py` under 3.11.

  Use `uv run python3`, never a bare `python3`.

## Building and smoking the distribution

The wheel carries the compiled executable (`[tool.maturin] bindings = "bin"`), so
`import tooprolix` raises `ModuleNotFoundError` by design.

```bash
make rust.build       # cargo build, then otool/ldd that binary -> CI job "ci-rust"
uvx maturin==1.14.1 build --release --locked --out dist   # a wheel for this machine
# The date is REQUIRED: it is the oracle the check compares against. Use `unknown` for an sdist
# built with no SOURCE_DATE_EPOCH.
scripts/install-smoke.sh dist/tooprolix-*.whl "$(git log -1 --format=%cs)"
# MIT OR Apache-2.0 metadata, the licence texts, docs/ in an sdist, and README.md as the description.
# CI rewrites README.md with scripts/transform_readme.py before it builds; this check cannot tell.
uv run --no-project python scripts/check_artifact.py dist/tooprolix-*.whl README.md
```

`make rust.build` inspects the binary cargo just linked on this machine, not the release artifacts.
`scripts/install-smoke.sh` installs an artifact into a throwaway project and checks the command,
its exact version and date, the missing module, and exit 1 / 0 on a file with and without a
finding. `build-artifacts.yml` runs it on every artifact it builds.

## Coverage

Coverage is measured and printed, not published: there is no badge and no committed artifact.

```bash
make rust.cov         # cargo llvm-cov -> prints "rust coverage: NN.N%"
make py.cov           # pytest --cov   -> prints "python coverage: NN.N%"
make cov              # both                                        -> CI job "coverage"
```

Both write their machine-readable report to `target/coverage/` and nothing else. `make rust.cov`
needs the subcommand, which is not pinned for you (`llvm-tools` is):

```bash
cargo install cargo-llvm-cov --locked
```

`scripts/coverage_report.py` grades the report against the source tree and refuses a run that
measured less than it claims (branch coverage off, a source file missing from the report), because
a percentage is trivially raised by measuring less. If it fires, fix the denominator; do not
silence it. Do not add a `--fail-under` threshold either.

What the numbers do **not** include:

- `build.rs` — a build script is never instrumented;
- Rust branches — the Rust number is **line** coverage, the Python one includes branches, so they
  are never added together;
- doctests — `cargo llvm-cov --doctests` needs nightly;
- the product in the Python number — it measures `corpus/` and `scripts/` only
  (`[tool.coverage.run] source`), never `tests/`.

## Snapshot tests

`src/snapshots/*.snap` are [insta](https://insta.rs) snapshots. CI runs the Rust tests with
`INSTA_UPDATE=no`, so a new or changed snapshot is a hard failure there. Locally, a changed snapshot
leaves a `.snap.new` beside it; accept it only after reading it:

```bash
cargo insta review     # interactive diff, `a` accepts
```

`cargo-insta` is a local tool (`cargo install cargo-insta --locked`, version matched to `insta` in
`Cargo.lock`). Without it, read the `.snap.new` and rename it by hand. **Never accept a
snapshot you have not read.** Snapshots are taken against fixtures under `tests/fixtures/` only.

## Dependency pins

The five `ruff_*` crates in `Cargo.toml` are pinned with `=` to one exact version. They are ruff's
internal `0.0.x` crates with no semver guarantee, so a patch bump may break the build. Bump them
deliberately, in their own commit, with the tests as the evidence.
