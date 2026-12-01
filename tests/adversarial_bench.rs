//! The AC3 budget, `< 5 s / 100 000 lines`, on input that defeats the candidate index: headers
//! differing in one token put every pair in the candidate set. [`LINES_PER_FILE`] makes 2 000 files
//! exactly 100 000 lines.
//!
//! Medians on an Apple M1 Max, `rustc 1.97.0`, `7df7e4a`, default release profile (no LTO); not
//! re-measured under today's profile. Before/after is the `shingles` change in
//! `src/detect/duplicate.rs`.
//!
//! | files | lines | comparisons | budget | before | after | detect before | detect after |
//! |---|---|---|---|---|---|---|---|
//! | 500 | 25 000 | 124 750 | 1.250 s | 0.43–0.44 s | **0.20–0.22 s** | 0.38–0.39 s | 0.16–0.17 s |
//! | 1 000 | 50 000 | 499 500 | 2.500 s | 1.60–1.64 s | **0.70–0.73 s** | 1.53–1.57 s | 0.63–0.65 s |
//! | 2 000 | 100 000 | 1 999 000 | 5.000 s | **6.26–6.38 s** | **2.59–2.87 s** | 6.12–6.25 s | 2.46–2.71 s |
//!
//! Medians reproduce to about 6%. Break-even density:
//!
//! ```text
//! break-even lines/file = median_seconds / 5.0 * 100_000 / files
//! ```
//!
//! Real corpus files average 309 lines, far above it. Run the gate with:
//!
//! ```text
//! cargo test --locked --release --test adversarial_bench -- --ignored --nocapture
//! ```

use std::fmt::Write as _;
use std::fs;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tooprolix::detect::duplicate::duplicates;
use tooprolix::extract::{ProseBlock, extract};

/// Three sizes: one point cannot tell linear growth from quadratic.
const SIZES: [usize; 3] = [500, 1_000, 2_000];

/// Makes the largest case exactly the 100 000 lines the budget is stated over.
const LINES_PER_FILE: usize = 50;

const HEADER_LINES: usize = 7;

/// The published contract.
const BUDGET_SECONDS_PER_100K_LINES: f64 = 5.0;

const BUDGET_LINES: f64 = 100_000.0;

/// Timed runs after one warm-up; median of three as in `corpus/bench.py`, small enough to run by hand.
const RUNS: usize = 3;

/// Ties a timing to its input. Counts can hold while the header wording drifts; the fingerprint
/// cannot.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Manifest {
    files: usize,
    lines: usize,
    bytes: usize,
    /// FNV-1a 64 over every file's bytes, in ascending path order.
    fingerprint: u64,
}

impl Manifest {
    #[allow(
        clippy::cast_precision_loss,
        reason = "line counts here are ~10^5, exact in f64"
    )]
    fn budget(&self) -> Duration {
        Duration::from_secs_f64(BUDGET_SECONDS_PER_100K_LINES * self.lines as f64 / BUDGET_LINES)
    }
}

/// FNV-1a 64: a change detector, not a security primitive, so no dependency.
fn fingerprint(bytes: &[u8], seed: u64) -> u64 {
    let mut hash = seed;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// A shared header differing only in its last word, then code with no prose: one block per file.
///
/// 80 words, 78 shingles; two headers score `77 / 79 = 0.974684`: above the threshold but not 1.0,
/// so the exact-group shortcut is bypassed and every pair is really scored.
fn adversarial_source(index: usize) -> String {
    let mut source = String::with_capacity(LINES_PER_FILE * 80);
    source.push_str(
        "# Retry budget rationale, shared verbatim across every service in this tree.\n\
         # The upstream gateway throttles us per minute, so a fourth attempt is refused\n\
         # anyway and only makes the outage longer for every caller queued behind this\n\
         # one. Raising the cap here without also raising the quota on their side would\n\
         # move the failure exactly one layer down, where it is harder to see and much\n\
         # harder to attribute back to the decision that caused it.\n",
    );
    write!(source, "# Reviewed by team {index}\n\n").expect("writing into a String cannot fail");
    let code_lines = LINES_PER_FILE - HEADER_LINES - 1;
    for step in 0..code_lines / 2 {
        write!(
            source,
            "def step_{step}(value: int) -> int:\n    return value + {step}\n"
        )
        .expect("writing into a String cannot fail");
    }
    source
}

/// What [`generate`] would produce, without the filesystem, so the always-run test can afford to
/// pin the timed trees.
fn manifest_of(files: usize, source_of: fn(usize) -> String) -> Manifest {
    let mut manifest = Manifest {
        files,
        lines: 0,
        bytes: 0,
        fingerprint: 0xcbf2_9ce4_8422_2325,
    };
    for index in 0..files {
        let source = source_of(index);
        manifest.lines += source.lines().count();
        manifest.bytes += source.len();
        manifest.fingerprint = fingerprint(source.as_bytes(), manifest.fingerprint);
    }
    manifest
}

fn generate(directory: &Path, files: usize, source_of: fn(usize) -> String) -> Manifest {
    fs::create_dir_all(directory).expect("the scratch tree is creatable");
    let mut manifest = Manifest {
        files,
        lines: 0,
        bytes: 0,
        fingerprint: 0xcbf2_9ce4_8422_2325,
    };
    // Zero-padded names keep write order equal to `read_blocks`' sorted order.
    for index in 0..files {
        let source = source_of(index);
        manifest.lines += source.lines().count();
        manifest.bytes += source.len();
        manifest.fingerprint = fingerprint(source.as_bytes(), manifest.fingerprint);
        fs::write(directory.join(format!("mod_{index:06}.py")), &source)
            .expect("a scratch file is writable");
    }
    manifest
}

/// The contract is strict, so exactly on budget is a miss. A function so the boundary is testable.
fn over_budget(total: Duration, budget: Duration) -> bool {
    total >= budget
}

/// Canonicalised against macOS's `/var` symlink; outside the repository so no `.gitignore` hides it
/// from a hand-run of the binary.
fn scratch(name: &str) -> PathBuf {
    let root = fs::canonicalize(std::env::temp_dir())
        .expect("the system temporary directory exists")
        .join(format!(
            "tooprolix-adversarial-{name}-{}",
            std::process::id()
        ));
    let _ = fs::remove_dir_all(&root);
    root
}

/// Not the CLI walk: its gitignore traversal is linear and irrelevant to a quadratic question.
fn read_blocks(directory: &Path) -> Vec<ProseBlock> {
    let mut paths: Vec<PathBuf> = fs::read_dir(directory)
        .expect("the generated tree is readable")
        .map(|entry| {
            entry
                .expect("a generated directory entry is readable")
                .path()
        })
        .filter(|path| path.extension().is_some_and(|extension| extension == "py"))
        .collect();
    paths.sort();
    let mut blocks = Vec::new();
    for path in &paths {
        let source = fs::read_to_string(path).expect("a generated file is readable");
        blocks.extend(extract(path, &source).expect("the generated source is valid Python"));
    }
    blocks
}

fn all_pairs(n: usize) -> usize {
    n * (n - 1) / 2
}

/// The premise of the timing: the index removes no pair here. Red after a candidate-generation
/// change means a recall decision, which belongs to the user. Guards only the "fewer pairs"
/// direction; `bench_smoke_comparisons_grow_no_faster_than_the_corpus` guards the other.
#[test]
fn the_generated_headers_are_adversarial_by_construction() {
    const FILES: usize = 64;
    const FINGERPRINT: u64 = 0xdd84_bb40_1446_e11b;
    let directory = scratch("shape");
    let manifest = generate(&directory, FILES, adversarial_source);

    let blocks = read_blocks(&directory);
    let report = duplicates(&blocks);

    assert_eq!(manifest.files, FILES);
    assert_eq!(
        manifest.lines,
        FILES * LINES_PER_FILE,
        "the generator must emit exactly {LINES_PER_FILE} lines per file — the budget is stated \
         per 100 000 LINES, and a drift here silently rescales it"
    );
    assert_eq!(
        blocks.len(),
        FILES,
        "one prose block per file, or `comparisons` stops being a statement about the input"
    );
    assert_eq!(
        manifest.fingerprint, FINGERPRINT,
        "the generated input changed; re-measure the table in this file's module documentation \
         before re-pinning this constant, because those timings describe the OLD tree"
    );
    assert!(manifest.bytes > 0, "an empty tree measures nothing");

    assert_eq!(
        report.comparisons,
        all_pairs(FILES),
        "the shared header must put every block in every bucket, so the candidate set is the \
         complete pair set; anything less means this fixture no longer measures the case the \
         budget exists to defend"
    );

    assert_eq!(
        report.clusters.len(),
        1,
        "one header copied {FILES} times is ONE finding, not C(n, 2) of them"
    );
    assert_eq!(report.clusters[0].members.len(), FILES);

    fs::remove_dir_all(&directory).expect("the scratch tree is removable");
}

/// Keeps the module table attached to the trees it timed; the ignored benchmark only prints.
#[test]
fn the_timed_trees_are_the_ones_the_recorded_numbers_were_measured_on() {
    // (files, lines, bytes, fingerprint)
    let pinned: [(usize, usize, usize, u64); 3] = [
        (500, 25_000, 793_890, 0x3b0e_8cb7_3922_afcf),
        (1_000, 50_000, 1_587_890, 0x81df_c75f_559d_d74b),
        (2_000, 100_000, 3_176_890, 0x02cd_5bba_8850_271f),
    ];
    for (files, lines, bytes, expected) in pinned {
        let manifest = manifest_of(files, adversarial_source);
        assert_eq!(
            (manifest.files, manifest.lines, manifest.bytes),
            (files, lines, bytes),
            "the {files}-file tree changed shape"
        );
        assert_eq!(
            manifest.fingerprint, expected,
            "the {files}-file tree changed content; the timings recorded in this file's module \
             documentation describe the OLD tree and must be re-measured before re-pinning"
        );
    }
}

#[test]
fn a_run_exactly_on_the_budget_has_not_met_it() {
    let budget = Duration::from_secs(5);
    assert!(
        !over_budget(Duration::from_millis(4_999), budget),
        "under budget is not over budget"
    );
    assert!(
        over_budget(budget, budget),
        "the contract is strictly < 5 s, so exactly 5 s is a miss"
    );
    assert!(over_budget(Duration::from_millis(5_001), budget));
}

/// Prints the module table. A debug build measures the profile, not the algorithm.
#[test]
#[ignore = "wall-clock instrument: needs --release and writes 2000 files"]
fn adversarial_headers_stay_within_the_line_rate_budget() {
    println!(
        "{:>6} {:>8} {:>7} {:>11} {:>8} {:>9} {:>9} {:>9} {:>9} {:>9} {:>9} {:>12}",
        "files",
        "lines",
        "blocks",
        "comparisons",
        "clusters",
        "budget",
        "median",
        "min",
        "max",
        "extract",
        "detect",
        "ns/pair",
    );
    let mut failures: Vec<String> = Vec::new();

    for files in SIZES {
        let directory = scratch(&format!("bench-{files}"));
        let manifest = generate(&directory, files, adversarial_source);
        assert_eq!(
            manifest,
            manifest_of(files, adversarial_source),
            "what reached the disk differs from what `manifest_of` pins in the always-run test"
        );

        // Discarded warm-up fills the page cache.
        let mut passes: Vec<Pass> = Vec::with_capacity(RUNS);
        measure(&directory);
        for _ in 0..RUNS {
            passes.push(measure(&directory));
        }
        passes.sort_unstable_by_key(|pass| pass.total());
        let middle = passes[RUNS / 2];

        let budget = manifest.budget();
        println!(
            "{files:>6} {:>8} {:>7} {:>11} {:>8} {:>8.3}s {:>8.3}s {:>8.3}s {:>8.3}s {:>8.3}s {:>8.3}s {:>12}  fp={:016x}",
            manifest.lines,
            middle.blocks,
            middle.comparisons,
            middle.clusters,
            budget.as_secs_f64(),
            middle.total().as_secs_f64(),
            passes[0].total().as_secs_f64(),
            passes[RUNS - 1].total().as_secs_f64(),
            middle.extracting.as_secs_f64(),
            middle.detecting.as_secs_f64(),
            middle.detecting.as_nanos() / middle.comparisons as u128,
            manifest.fingerprint,
        );

        // Collected, so one size over budget still reports the shape of the curve.
        if over_budget(middle.total(), budget) {
            failures.push(format!(
                "{files} files / {} lines took {:.3}s against a {:.3}s budget",
                manifest.lines,
                middle.total().as_secs_f64(),
                budget.as_secs_f64()
            ));
        }
        // A non-adversarial run would pass the budget and prove nothing.
        assert_eq!(
            middle.comparisons,
            all_pairs(files),
            "the fixture stopped being adversarial at {files} files"
        );
        assert_eq!(
            middle.clusters, 1,
            "one shared header is one finding, at every size"
        );
        fs::remove_dir_all(&directory).expect("the scratch tree is removable");
    }

    assert!(
        failures.is_empty(),
        "the {BUDGET_SECONDS_PER_100K_LINES} s / {BUDGET_LINES:.0} line budget was exceeded:\n  {}",
        failures.join("\n  ")
    );
}

/// Halves timed apart: extraction grows with lines, detection with blocks squared.
#[derive(Debug, Clone, Copy)]
struct Pass {
    blocks: usize,
    comparisons: usize,
    clusters: usize,
    /// Read + parse + extract.
    extracting: Duration,
    /// Candidate generation + scoring + clustering.
    detecting: Duration,
}

impl Pass {
    fn total(self) -> Duration {
        self.extracting + self.detecting
    }
}

/// `black_box` on both ends keeps the optimiser from hoisting the work.
fn measure(directory: &Path) -> Pass {
    let extract_started = Instant::now();
    let blocks = read_blocks(black_box(directory));
    let extracting = extract_started.elapsed();

    let detect_started = Instant::now();
    let report = duplicates(black_box(&blocks));
    let detecting = detect_started.elapsed();

    let pass = Pass {
        blocks: blocks.len(),
        comparisons: report.comparisons,
        clusters: report.clusters.len(),
        extracting,
        detecting,
    };
    black_box(&report);
    pass
}
