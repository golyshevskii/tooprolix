//! Resolves the date `tooprolix --version` prints (`TOOPROLIX_COMMIT_DATE`). Its only source;
//! without it every artifact reports `unknown`.
//!
//! The date is the commit date, not the wall clock, so builds are reproducible. Sources in order:
//!
//! 1. `SOURCE_DATE_EPOCH`: the only option for a release build, made from an sdist with no `.git`.
//! 2. `git log -1 --format=%cs`, only when the repository is this package's own
//!    (see [`git_is_this_package`]).
//! 3. `unknown`: never the wall clock or another repository's date.
//!
//! Any `rerun-if-changed` replaces cargo's default of re-running on every package change, so each
//! watched input is load-bearing: `build.rs`, `HEAD`, the ref it names, and the env vars that change
//! the answer with no file to watch. Git paths are watched only when git is the source.

use std::process::Command;

fn main() -> Result<(), &'static str> {
    println!("cargo::rerun-if-changed=build.rs");
    for variable in ["SOURCE_DATE_EPOCH", "GIT_DIR", "GIT_WORK_TREE"] {
        println!("cargo::rerun-if-env-changed={variable}");
    }

    let date = match source_date_epoch()? {
        Some(epoch) => epoch,
        None if git_is_this_package() => {
            for path in git_inputs() {
                println!("cargo::rerun-if-changed={path}");
            }
            git(&["log", "-1", "--format=%cs"]).unwrap_or_else(|| "unknown".to_owned())
        }
        None => "unknown".to_owned(),
    };
    println!("cargo::rustc-env=TOOPROLIX_COMMIT_DATE={date}");
    Ok(())
}

/// Whether the repository git discovers is this package's own, rather than one enclosing it.
///
/// Git's discovery walks upward, so an unpacked sdist or vendored copy would borrow the host
/// repository's date. Paths are canonicalised because macOS `/tmp` is a symlink to `/private/tmp`.
/// Equality, not containment: a vendored tree is inside the host's work tree.
fn git_is_this_package() -> bool {
    let canonical = |path: &str| std::fs::canonicalize(path).ok();
    let Some(toplevel) = git(&["rev-parse", "--show-toplevel"]) else {
        return false;
    };
    let Ok(manifest) = std::env::var("CARGO_MANIFEST_DIR") else {
        return false;
    };
    match (canonical(&toplevel), canonical(&manifest)) {
        (Some(top), Some(here)) => top == here,
        // Unanswerable provenance means `unknown`, never "probably ours".
        _ => false,
    }
}

/// `SOURCE_DATE_EPOCH` as `YYYY-MM-DD` UTC, or `None` if it is unset; an invalid value fails the
/// build.
///
/// Hinnant's `civil_from_days` by hand: a build dependency like `chrono` costs every consumer.
fn source_date_epoch() -> Result<Option<String>, &'static str> {
    let value = match std::env::var("SOURCE_DATE_EPOCH") {
        Ok(value) => value,
        Err(std::env::VarError::NotPresent) => return Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => {
            return Err("invalid SOURCE_DATE_EPOCH: expected integer seconds");
        }
    };
    let seconds: i64 = value
        .trim()
        .parse()
        .map_err(|_| "invalid SOURCE_DATE_EPOCH: expected integer seconds")?;
    let days = seconds.div_euclid(86_400);

    // Shift the epoch to 0000-03-01 so that a leap day lands at the end of the 400-year era.
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;

    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);

    Ok(Some(format!("{year:04}-{month:02}-{day:02}")))
}

/// The files whose contents decide what `git log -1` answers, so cargo re-runs when they move.
///
/// `HEAD` covers switching branches; the ref it names covers committing, since an attached `HEAD`
/// does not change on commit. Paths come from `git rev-parse --git-path` because in a linked
/// worktree `HEAD` and refs live in different directories.
///
/// The ref path is emitted even when missing (a packed ref): cargo then reruns on every build,
/// which beats a stale `--version` and makes watching `packed-refs` unnecessary. With no git at all
/// nothing is watched, or a missing guessed path would rebuild the sdist forever.
fn git_inputs() -> Vec<String> {
    let Some(head) = git(&["rev-parse", "--git-path", "HEAD"]) else {
        return Vec::new();
    };

    let mut inputs = vec![head];
    // Empty on a detached HEAD — where the SHA is in `HEAD` itself, so there is no ref to watch.
    if let Some(reference) = git(&["symbolic-ref", "--quiet", "HEAD"])
        && let Some(path) = git(&["rev-parse", "--git-path", &reference])
    {
        inputs.push(path);
    }
    inputs
}

/// One git invocation, trimmed, or `None` when git is missing, fails, or answers nothing.
fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}
