//! The volume detector measured against the pinned corpus checkouts through the shipped
//! `extract()` + `volume()` path; it prints the `TPX002` / `TPX001` columns of the floor table in
//! `docs/rules-and-configuration.md`.
//!
//! The corpus test is `#[ignore]`d because CI has no `corpus/checkouts/`. Run it with:
//!
//! ```text
//! PYO3_PYTHON="$(uv python find)" cargo test --locked --test volume_corpus -- --ignored --nocapture
//! ```
//!
//! The walk differs from `corpus/measure.py`, which also drops virtualenvs, build trees, vendored
//! code, migrations, stubs and generated files (`corpus/REPORT.md`, "Exclusions"). They agree on
//! five of six checkouts; on `OpenHands` this walk sees 915 files against 774 and one more `TPX002`.

use std::fs;
use std::path::{Path, PathBuf};

use tooprolix::detect::duplicate::{SIMILARITY_THRESHOLD, duplicates};
use tooprolix::detect::volume::{Limits, volume};
use tooprolix::extract::{ProseKind, extract, is_python_source};

/// The checkouts `corpus/corpus.lock` pins. A set, not a count, so a missing clone is named.
const PINNED_CHECKOUTS: [&str; 10] = [
    "AutoGPT",
    "OpenHands",
    "crewAI",
    "django",
    "langgraph",
    "llama_index",
    "openai-agents-python",
    "pydantic",
    "requests",
    "scikit-learn",
];

/// Files the parser rejects at the pinned SHAs: `crewAI` ships five Jinja templates named `.py`,
/// `django` one deliberate syntax error. A re-pin may move it; re-record it from what the corpus
/// test prints.
const EXPECTED_UNPARSEABLE: usize = 6;

/// Every Python file under `root`, skipping symlinks so a linked tree is not counted twice.
///
/// # Errors
///
/// Any [`fs::read_dir`] failure: an unreadable checkout must not read as "zero findings".
fn python_files(root: &Path, found: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        if path.is_symlink() {
            continue;
        }
        if path.is_dir() {
            python_files(&path, found)?;
        } else if is_python_source(&path) {
            found.push(path);
        }
    }
    Ok(())
}

struct Scan {
    /// `TPX002` findings.
    docstrings: usize,
    /// `TPX001` findings.
    comments: usize,
    /// `TPX003` clusters.
    duplicates: usize,
    comparisons: usize,
    files: usize,
    /// Parse failures only; a read failure panics in [`scan`], since it means a broken environment.
    unparseable: usize,
}

/// # Panics
///
/// If the checkout cannot be walked or one of its files cannot be read.
fn scan(repo: &Path, limits: Limits) -> Scan {
    let mut files = Vec::new();
    python_files(repo, &mut files)
        .unwrap_or_else(|error| panic!("{} could not be walked: {error}", repo.display()));
    files.sort();

    let mut scan = Scan {
        docstrings: 0,
        comments: 0,
        duplicates: 0,
        comparisons: 0,
        files: files.len(),
        unparseable: 0,
    };
    let mut prose = Vec::new();
    for file in &files {
        let source = fs::read_to_string(file)
            .unwrap_or_else(|error| panic!("{} could not be read: {error}", file.display()));
        let Ok(blocks) = extract(file, &source) else {
            scan.unparseable += 1;
            continue;
        };
        for overrun in volume(&blocks, limits).overruns {
            match overrun.block.kind {
                ProseKind::Docstring => scan.docstrings += 1,
                ProseKind::Comment => scan.comments += 1,
            }
        }
        prose.extend(blocks);
    }
    let duplicate_report = duplicates(&prose, SIMILARITY_THRESHOLD);
    scan.duplicates = duplicate_report.clusters.len();
    scan.comparisons = duplicate_report.comparisons;
    scan
}

fn checkouts() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/checkouts");
    assert!(
        root.is_dir(),
        "{} does not exist; run `make corpus.measure` to materialise the pinned checkouts",
        root.display()
    );
    root
}

/// Not corpus-backed, so it runs in CI. [`extract`] matches the extension case-insensitively, so a
/// walker comparing `== "py"` would silently skip `LOUD.PY`.
#[test]
fn the_walk_accepts_the_same_files_extract_does() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("walk_case");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("pkg")).expect("the temp tree is writable");
    for name in ["pkg/quiet.py", "pkg/LOUD.PY", "pkg/notes.txt"] {
        fs::write(root.join(name), "x = 1\n").expect("the fixture file is writable");
    }

    let mut found = Vec::new();
    python_files(&root, &mut found).expect("the temp tree is readable");
    found.sort();

    assert_eq!(
        found,
        vec![root.join("pkg/LOUD.PY"), root.join("pkg/quiet.py")],
        "the walk must accept every path extract() accepts, and only those"
    );
    for file in &found {
        extract(file, "x = 1\n").expect("a file the walk accepted must be one extract() reads");
    }
}

/// A floor, not per-repository counts (those would redden on every re-pin): limits that fire
/// nowhere fail. The printed `TPX002` / `TPX001` figures are the floor table in
/// `docs/rules-and-configuration.md`.
///
/// A weak assertion over an unknown input is empty, so the input is pinned: [`PINNED_CHECKOUTS`],
/// propagated walk errors, and [`EXPECTED_UNPARSEABLE`].
#[test]
#[ignore = "needs corpus/checkouts on disk"]
fn volume_finds_something_on_the_corpus() {
    let mut repos: Vec<PathBuf> = fs::read_dir(checkouts())
        .expect("the checkouts directory was just asserted to exist")
        .map(|entry| {
            entry
                .expect("a checkouts directory entry is readable")
                .path()
        })
        .filter(|path| path.is_dir())
        .collect();
    repos.sort();
    let names: Vec<String> = repos
        .iter()
        .map(|repo| {
            repo.file_name()
                .expect("a directory entry has a name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(
        names, PINNED_CHECKOUTS,
        "the corpus on disk is not the corpus corpus.lock pins; run `make corpus.measure`"
    );

    let mut firing = 0;
    let (mut total_docstrings, mut total_comments, mut total_unparseable) = (0, 0, 0);
    println!(
        "{:<28} {:>6} {:>8} {:>8} {:>8} {:>12} {:>12}",
        "repo", "files", "TPX002", "TPX001", "TPX003", "comparisons", "unparseable"
    );
    for (repo, name) in repos.iter().zip(&names) {
        let found = scan(repo, Limits::default());
        println!(
            "{name:<28} {:>6} {:>8} {:>8} {:>8} {:>12} {:>12}",
            found.files,
            found.docstrings,
            found.comments,
            found.duplicates,
            found.comparisons,
            found.unparseable
        );
        assert!(
            found.files > 0,
            "{name} yielded no Python files at all — that is a clone that did not materialise, \
             not a measurement"
        );
        total_docstrings += found.docstrings;
        total_comments += found.comments;
        total_unparseable += found.unparseable;
        if found.docstrings + found.comments > 0 {
            firing += 1;
        }
    }

    assert_eq!(
        total_unparseable, EXPECTED_UNPARSEABLE,
        "the number of files the parser rejects moved; re-record it rather than discarding it"
    );
    assert!(
        firing >= 4,
        "the default limits fire on only {firing} of {} checkouts — a rule that finds nothing is a \
         failed choice, not a safe one",
        repos.len()
    );
    assert!(
        total_docstrings > 0 && total_comments > 0,
        "one of the two codes never fires"
    );
}
