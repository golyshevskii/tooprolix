# Use bash from PATH instead of /bin/sh — uniform behaviour on macOS/Linux/CI.
SHELL := /usr/bin/env bash
# -e fail on first error, -u error on unset vars, -o pipefail propagate pipe failures.
.SHELLFLAGS := -euo pipefail -c
# `make` with no target shows help, not the first recipe.
.DEFAULT_GOAL := help

UV ?= uv
# The toolchain is pinned in rust-toolchain.toml.
CARGO ?= cargo

# Paths the Python gates lint. Not the coverage denominator, which leaves out `tests/unit`
# (`[tool.coverage.run] source` in pyproject.toml).
LINT_PATHS ?= corpus scripts tests/unit
TY_PATHS ?= corpus scripts tests/unit

# Corpus measurement inputs.
LOCK ?= corpus/corpus.lock

# Coverage reports and the instrumented build, under the gitignored `target/`.
COV_DIR ?= target/coverage

# Fails if an instrumented binary left a `*.profraw` outside `target/` (deliberately not gitignored, so
# `git status` shows it). Wired into `rust.test`, `rust.cov` and `cov`; an instrumented build script
# writes next to Cargo.toml, and a stale one survives until `cargo clean --release -p tooprolix`.
# A postcondition: skipped when the preceding command fails.
CHECK_NO_PROFRAW = @found=$$(find . -name '*.profraw' -not -path './target/*' -not -path './.git/*'); \
	if [ -n "$$found" ]; then \
		echo "error: an instrumented binary wrote an LLVM profile into the working tree:" >&2; \
		printf '  %s\n' $$found >&2; \
		echo "       untracked, ungitignored, one \`git add .\` from being committed. Delete it," >&2; \
		echo "       then find what ran instrumented outside cargo-llvm-cov's target directory." >&2; \
		exit 1; \
	fi

.PHONY: help lint.fix lint.check type test corpus.verify corpus.measure \
	rust.fmt rust.fmt.check rust.lint rust.test rust.doc rust.build \
	rust.cov py.cov cov

help: ## Show this help
	@awk 'BEGIN {FS = ":.*##"; printf "Usage: make <target>\n\nTargets:\n"} \
	/^[a-zA-Z_.-]+:.*##/ {printf "\033[36m%-16s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

# `--only-group`, not `--group`: `--group` makes uv build the maturin project editable, which fails
# every Python gate.
lint.fix: ## Format and autofix the Python code with ruff (LINT_PATHS)
	@$(UV) run --only-group lint ruff format $(LINT_PATHS)
	@$(UV) run --only-group lint ruff check --fix $(LINT_PATHS)

lint.check: ## Check formatting and lint rules with ruff (LINT_PATHS) — CI mode
	@$(UV) run --only-group lint ruff format --check $(LINT_PATHS)
	@$(UV) run --only-group lint ruff check $(LINT_PATHS)

type: ## Check types with ty (TY_PATHS)
	@# Both groups: tests/unit imports pytest, which only the `test` group installs.
	@$(UV) run --only-group type --only-group test ty check $(TY_PATHS)

test: ## Run the Python tests (pytest, tests/unit)
	@$(UV) run --only-group test pytest

corpus.verify: ## Regenerate the corpus runs (CORPUS_ROOT) and verify the dry-run labels against them
	@./corpus/run_all.sh
	@$(UV) run --no-project python3 corpus/classification.py --profile dry_run

corpus.measure: ## Measure the pinned prose corpus and print the distributions
	@uv run python3 corpus/measure.py --lock $(LOCK)

# One CI job per Rust gate. `--locked` everywhere so no gate re-resolves the committed Cargo.lock.

rust.fmt: ## Format the Rust code with rustfmt
	@$(CARGO) fmt

rust.fmt.check: ## Check Rust formatting without writing (CI mode)
	@$(CARGO) fmt --check

rust.lint: ## Lint the Rust code with clippy, warnings are errors
	@$(CARGO) clippy --all-targets --locked -- -D warnings

rust.test: ## Run the Rust tests (unit + doctests)
	@$(CARGO) test --locked
	$(CHECK_NO_PROFRAW)

# Rustdoc as a gate: `cargo doc` exits 0 on broken intra-doc links, `-D warnings` makes them fail.
# `--document-private-items` is needed to resolve links in private items' docs.
rust.doc: ## Build the rustdoc and fail on any warning (broken or private intra-doc links)
	@RUSTDOCFLAGS="-D warnings" $(CARGO) doc --locked --no-deps --document-private-items

# Linkage guard: proves the shipped binary needs no Python interpreter. It inspects the artifact
# (`otool -L` / `ldd`), not the build, since a libpython-linked build also exits 0. A declared but
# unused pyo3 links nothing and stays green; a used one fails. The binary path comes from cargo's JSON
# because the target dir can move; an empty listing or no executable is a failure, not a pass.
rust.build: ## Build the binary and prove it links no libpython (it must run without an interpreter)
	@json="$$($(CARGO) build --locked --message-format=json)"; \
	rc=$$?; \
	if [ $$rc -ne 0 ]; then exit $$rc; fi; \
	binary="$$(printf '%s\n' "$$json" | sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' | tail -1)"; \
	if [ -z "$$binary" ]; then \
		echo "error: cargo reported no executable; the linkage guard has nothing to inspect." >&2; \
		exit 1; \
	fi; \
	case "$$(uname -s)" in \
		Darwin) linked="$$(otool -L $$binary)" ;; \
		*)      linked="$$(ldd $$binary)" ;; \
	esac; \
	if [ -z "$$linked" ]; then \
		echo "error: could not read the dynamic dependencies of $$binary; the linkage guard did not run." >&2; \
		exit 1; \
	fi; \
	if printf '%s\n' "$$linked" | grep -i python; then \
		echo "error: $$binary links the Python library above; the wheel promises a self-contained binary." >&2; \
		echo "       A dependency that is merely declared is fine; one that is USED links it in." >&2; \
		exit 1; \
	fi; \
	printf '%s\n' "$$linked"; \
	echo "ok: $$binary links no libpython"

# -----------------------------------------------------------------------------------------------
# Coverage: two numbers, never one — the Rust crate and the Python tooling have unrelated
# denominators. No badge and no `--fail-under`. The value is `scripts/coverage_report.py` refusing a
# report that measured less than it claims (a shrinking denominator raises the number).
#
# Not covered, so the number is not "everything":
#   - `build.rs` is not instrumented by `cargo llvm-cov`.
#   - Stale objects in the target dir merge into the report by filename; `coverage_report.py` rejects
#     one under a function-less file, not under a function-bearing one. `cargo llvm-cov clean
#     --workspace` does not remove them.
#   - `#[ignore]`d tests (`volume_corpus.rs`, the timed half of `adversarial_bench.rs`) and doctests
#     (`--doctests` needs nightly) do not run here.
#   - Rust is line coverage (branches need nightly), not comparable to Python's.

rust.cov: ## Measure Rust line coverage and print it
	@mkdir -p $(COV_DIR)
	@$(CARGO) llvm-cov --locked --summary-only \
		--json --output-path $(COV_DIR)/llvm-cov.json
	@$(UV) run --no-project python3 scripts/coverage_report.py \
		--report $(COV_DIR)/llvm-cov.json --format llvm-cov
	$(CHECK_NO_PROFRAW)

py.cov: ## Measure Python coverage of corpus/ and scripts/ and print it
	@mkdir -p $(COV_DIR)
	@# Bare `--cov` reads `[tool.coverage.run]` in pyproject.toml, the one place the denominator lives.
	@$(UV) run --only-group test pytest --cov --cov-report=term \
		--cov-report=json:$(COV_DIR)/coverage.json
	@$(UV) run --no-project python3 scripts/coverage_report.py \
		--report $(COV_DIR)/coverage.json --format coverage.py

cov: rust.cov py.cov ## Measure coverage for both languages and print both numbers
	$(CHECK_NO_PROFRAW)
