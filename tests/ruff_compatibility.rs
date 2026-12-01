//! The opt-out marker must coexist with ruff, which shares its comment syntax.
//!
//! | grammar | ruff codes | survives `ruff check --fix` |
//! |---|---|---|
//! | `# !TPX002` | — | yes |
//! | `# noqa TPX002` | RUF100 | **no — the whole line is deleted** |
//! | `# noqa: TPX002` | RUF102 | **no — the whole line is deleted** |
//!
//! A grammar without the word `noqa` is invisible to ruff and flake8. ruff runs `--isolated` with an
//! explicit `--select`, so the result does not depend on this repository's configuration.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The unused imports on either side must still be caught whatever the marker line does.
fn fixture(marker: &str) -> String {
    format!(
        "import os\n\
         {marker}\n\
         import sys\n\
         # A comment run that earns its length and is what the marker is there for.\n"
    )
}

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn scratch(name: &str, source: &str) -> PathBuf {
    let directory = std::fs::canonicalize(std::env::temp_dir())
        .expect("the system temporary directory exists")
        .join(format!("tooprolix-ruff-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a scratch directory is creatable");
    let path = directory.join(name);
    std::fs::write(&path, source).expect("a scratch file is writable");
    path
}

/// The same ruff `make lint.check` uses.
fn ruff(arguments: &[&str], path: &Path) -> Output {
    Command::new("uv")
        .args(["run", "--only-group", "lint", "ruff", "check", "--isolated"])
        .args([
            "--select",
            "F401,RUF100,RUF102",
            "--output-format",
            "concise",
        ])
        .args(arguments)
        .arg(path)
        .current_dir(repository_root())
        .output()
        .expect("uv run ruff is available in this environment")
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("ruff writes UTF-8")
}

/// The rejected `# noqa` spelling is the control: "no RUF100" also passes on a ruff run that
/// reported nothing at all, so the same command must be seen firing RUF100 on it.
#[test]
fn the_marker_fires_no_ruff_rule_and_survives_ruff_check_fix() {
    let ours = scratch("marker_ours.py", &fixture("# !TPX002"));
    let rejected = scratch("marker_noqa.py", &fixture("# noqa TPX002"));

    let ours_report = stdout_of(&ruff(&[], &ours));
    let rejected_report = stdout_of(&ruff(&[], &rejected));

    assert!(
        ours_report.contains("marker_ours.py:1:8: F401")
            && ours_report.contains("marker_ours.py:3:8: F401"),
        "the marker silenced ruff on a neighbouring line: {ours_report}"
    );
    assert!(
        !ours_report.contains("RUF100") && !ours_report.contains("RUF102"),
        "the marker fired a ruff rule: {ours_report}"
    );
    assert_eq!(
        ours_report
            .lines()
            .filter(|line| line.contains(": F401"))
            .count(),
        2,
        "expected exactly the two unused imports: {ours_report}"
    );

    assert!(
        rejected_report.contains("RUF100"),
        "the rejected `# noqa` grammar stopped firing RUF100 — this test can no longer tell the \
         two apart: {rejected_report}"
    );

    // The fixer is what actually deletes a line.
    ruff(&["--fix"], &ours);
    ruff(&["--fix"], &rejected);

    let ours_after = std::fs::read_to_string(&ours).expect("the fixture survived");
    let rejected_after = std::fs::read_to_string(&rejected).expect("the fixture survived");
    assert!(
        ours_after.contains("# !TPX002"),
        "`ruff check --fix` deleted our own opt-out marker: {ours_after:?}"
    );
    assert!(
        !rejected_after.contains("# noqa TPX002"),
        "`ruff check --fix` no longer deletes the rejected grammar's marker line, so the reason \
         that grammar was rejected is no longer being measured: {rejected_after:?}"
    );
}
