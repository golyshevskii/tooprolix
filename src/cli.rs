//! `tooprolix check <path>...`: the walks, the exit contract, and the two output formats.
//!
//! # The exit contract
//!
//! | state | code |
//! |---|---|
//! | read whole, no findings | 0 |
//! | read whole, findings | 1 |
//! | part of the tree unread, with or without findings | **1** |
//! | could not start: bad path, broken configuration | 2 |
//!
//! A partial run never returns 0. An unparsable file is a `skipped` entry (exit 1, not 2).
//! Completeness lives in [`crate::finding::Report::complete`]; `exclude` ([`crate::config`]) does
//! not clear it. Full contract: `docs/cli-contract.md`.
//!
//! # The walk
//!
//! `.gitignore` is respected without git, and inside a repository only up to its root. Symlinks are
//! not followed, hidden entries are skipped (the only defence against linting a virtualenv). A path
//! named directly is always checked; a non-Python one is an error. Output paths are as typed. A
//! single-file run finds `TPX003` only inside that file ([`help`]).

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::io::{ErrorKind, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

use ignore::{DirEntry, WalkBuilder, overrides::Override};
use ruff_source_file::UniversalNewlines;
use thiserror::Error as ThisError;

use crate::attributes::Attributes;
use crate::citations::Modules;
use crate::config::{self, Config};
use crate::copies::Copies;
use crate::detect::duplicate::duplicates;
use crate::detect::volume::{Limits, volume};
use crate::extract::{self, ProseBlock, is_python_source};
use crate::finding::{Finding, Report, Skipped};
use crate::rules::{self, Rule, Suppression, parse_marker};
use crate::trees::{Place, Places};

/// The `--help` text, and the only place the command grammar is written down.
///
/// A function, not a `const`, because its Rules block is rendered from [`rules::CATALOGUE`], the
/// same array `--rules` prints.
#[must_use]
pub fn help() -> String {
    let mut text = String::from(HELP_BEFORE_RULES);
    for line in rules_listing().lines() {
        text.push_str("  ");
        text.push_str(line);
        text.push('\n');
    }
    text.push_str(HELP_AFTER_RULES);
    text
}

/// The rule catalogue as `tooprolix --rules` writes it; [`help`] embeds the same lines indented.
fn rules_listing() -> String {
    use std::fmt::Write as _;

    rules::CATALOGUE
        .iter()
        .fold(String::new(), |mut text, rule| {
            writeln!(
                text,
                "{:<8}{:<13}{}",
                rule.code, rule.status, rule.description
            )
            .expect("writing into a String cannot fail");
            text
        })
}

/// `tooprolix <semver> (<date>)`: the version from `Cargo.toml`, the commit date from `build.rs`.
fn version_line() -> String {
    format!(
        "tooprolix {} ({})",
        env!("CARGO_PKG_VERSION"),
        env!("TOOPROLIX_COMMIT_DATE")
    )
}

const HELP_BEFORE_RULES: &str = "\
tooprolix — a prose budget linter for Python.

Usage:
  tooprolix check <path>... [--format text|json]
  tooprolix --help
  tooprolix --version
  tooprolix --rules

Arguments:
  <path>... One or more Python files, directories, or `.`. Directories are walked;
            `.gitignore`, `.ignore` and git's own excludes are respected, symlinks are
            not followed, and hidden entries are skipped.
            They form one combined report and one TPX003 input set.
            There is no `--` end-of-options marker: a path whose name
            begins with `-` is read as an option, so write it as `./-name.py`.

Options:
  --format  `text` (default) writes one line per finding and a final summary to stdout.
            `json` writes a versioned document: {\"schema_version\", \"complete\",
            \"skipped\", \"excluded\", \"findings\"}, including on a clean run. All
            five are always present. Giving it twice is an error, not last-wins.
  --help    Show this text.
  --version Print `tooprolix <version> (<commit date>)`. The date is the date of
            the commit the binary was built from, not the date it was built, so
            two builds of one commit answer identically. A tree with no git
            history OF ITS OWN says `unknown` rather than guessing — a copy
            unpacked inside some other repository borrows no date from it.
            `SOURCE_DATE_EPOCH`, set at build time, wins over git.
  --rules   Print the rule table below and nothing else, for a script. Like
            `--version`, it takes no other argument.

Rules:
";

const HELP_AFTER_RULES: &str = "
  The limits are `comment-max-volume` and `docstring-max-volume`, both in words.
  Volume is measured in WORDS, after normalisation — not lines and not characters.
  The limit is the last size still allowed: a block of exactly the limit is silent.
  Wrapping the same prose does not change TPX001/TPX002 eligibility or its word count.
  Blank lines do not reset TPX001 either: own-line comments separated by nothing that
  carries content — whitespace, or a lone `\\` line join with any line ending — are ONE
  comment block. Code, a trailing comment, an excluded machine directive or an opt-out
  marker between them starts a new one. A trailing comment (`x = 1  # why`) is its own
  one-line block.
  Punctuation splits normalised words, including inside `path/to/file.py:42` references.
  TPX003 alone requires at least two physical lines AND eight normalised words,
  the words also once `Args:`-style reference sections are left out.

Opt out of one block, with the marker on the physical line DIRECTLY ABOVE it —
one rule for comments and docstrings alike:

  # !TPX001
  # A comment run that earns its length.

  def settle(batch):
      # !TPX002
      \"\"\"A docstring that earns its length.\"\"\"

  # !TPX001,TPX003 several codes, then the reason
  # !TPX*          every rule on this block, and `TPX*` is a literal, not a glob

  A marker silences the whole block it heads, and a comment block extends across
  blank lines, so a marker above a short comment also covers the comment groups
  below it separated from it by nothing that carries content.

  For a docstring that means inside the body, between `def`/`class` and the
  literal — NOT above the `def` line, unless the docstring is on that line too.
  The space after `#` is required, so a shebang is never a marker, and what follows
  the `!` must START with one of OUR codes: `# !HTTP2 is mandatory` is an ordinary
  comment and silences nothing. A code that is not recognised silences nothing and
  says so, and so does a `# !TPX…` that is not one of them.

Opt out of a rule for the whole project, in pyproject.toml:

  [tool.tooprolix]
  ignore = [\"TPX003\"]
  exclude = [\"tests/fixtures\", \"vendor\"]
  comment-max-volume = 100
  docstring-max-volume = 200
  duplicate-min-similarity = 0.75
  skip-self-contained-trees = false

  [tool.tooprolix.per-file-comment-max-volume]
  \"src/strict/\" = 0

  `per-file-comment-max-volume` and `per-file-docstring-max-volume` set the limit
  for the files a glob matches; globs read like `exclude` below. When globs
  overlap, the smallest limit wins. A limit of 0 bans that kind of prose.

  `duplicate-min-similarity` is the Jaccard score, 0.5 to 1.0, at or above which
  TPX003 joins two blocks; `similarity` in each finding shows where it sits. Precision
  was measured only at the default 0.75; 1.0 keeps only identical three-word shingle
  sets: exact copies, plus text that only repeats or reorders the same phrases.

  Inside a git repository TPX003 skips files below `migrations`, `alembic` or an
  example directory, and clusters held only by two or more `skills/<name>` or
  `plugins/<name>` bundles; anywhere, it skips clusters held only by copies of one
  file. `skip-self-contained-trees = false` compares them too.

  The nearest pyproject.toml with a [tool.tooprolix] table at or above each selected
  path is found, and every path must resolve to the same configuration source. No such
  file means the shared default context. At MOST one source is used for the combined
  run, never a second one further down, so configuration is not hierarchical. A rule
  listed in `ignore` cannot be switched back on by a marker.

  `exclude` takes .gitignore-syntax globs, resolved relative to the directory of
  the pyproject.toml they are written in — so one rule means the same thing from
  the project root and from a package inside it. `vendor` matches at any depth;
  `vendor/` and `./vendor` match only the one beside that file; a leading `/` is
  refused, because ruff's reading of it flips with the shape — `/vendor` excludes
  nothing there, `/*.py` excludes everything. Matches are never read, so they
  are neither checked nor able to fail the run; this is how a repository that
  legitimately contains invalid Python (a parser corpus, a fixture tree) can be
  checked at all. It ADDS to .gitignore rather than replacing it, and a path named
  directly on the command line is still checked.

Checking a single file:
  TPX003 compares only the blocks it is handed, so `tooprolix check one_file.py`
  only finds duplicates inside that file, never across the repository.
  Exit 0 on one file is not a verdict on the tree around it.

Exit codes:
  0   the tree was read whole and there are no findings
  1   findings were reported, OR part of the tree could not be read, or both
  2   the run could not start (bad path, broken configuration), or the output could
      not be written; a closed pipe is not a failure and exits 0

  A file that cannot be read no longer fails the run: it is named on stderr with
  the reason, the rest of the tree is still checked, and the exit code is 1 even
  when nothing was found — a tree that was not read whole never exits 0. The
  final line then says `check incomplete`, and `--format json` carries `complete`
  and `skipped`.
";

/// The outcomes of a run.
///
/// [`Incomplete`](Self::Incomplete) and [`Failure`](Self::Failure) both report 1. Only `Success`
/// reports 0 and it is unreachable from a partial run, so that guarantee lives in one `match` arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExitStatus {
    /// The tree was read whole and there is nothing to report.
    Success,
    /// The tree was read whole and there are findings.
    Failure,
    /// Part of the tree could not be read — whether or not anything was found in the rest.
    Incomplete,
    /// The run could not start.
    Error,
}

impl ExitStatus {
    // No `_` arm, so a new variant is a compile error here. `Incomplete => 1` is the line that
    // keeps a partial run from exiting 0.
    pub(crate) const fn code(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::Failure | Self::Incomplete => 1,
            Self::Error => 2,
        }
    }
}

impl From<ExitStatus> for ExitCode {
    fn from(status: ExitStatus) -> Self {
        Self::from(status.code())
    }
}

/// How findings are written to stdout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Format {
    /// One line per finding.
    #[default]
    Text,
    /// One versioned JSON document.
    Json,
}

#[derive(Debug, Clone, PartialEq)]
enum Invocation {
    Check {
        /// Exactly as they were typed.
        paths: Vec<PathBuf>,
        format: Format,
    },
    Help,
    Version,
    Rules,
}

/// Everything that stops a run.
///
/// No variant for an unparsable file: that is a [`crate::finding::Skipped`] report, not an error.
/// [`Output`](Error::Output) is the one variant that is not a failure to start; `status` turns a
/// closed pipe into a silent exit 0.
#[derive(Debug, ThisError)]
#[non_exhaustive]
pub enum Error {
    /// The command line could not be understood.
    #[error("{0}\n\nRun `tooprolix --help` for the full grammar.")]
    Usage(String),

    /// The configuration file exists and is wrong.
    #[error(transparent)]
    Config(#[from] config::Error),

    /// The path to check does not exist.
    #[error("{}: no such file or directory", .0.display())]
    Missing(PathBuf),

    /// A file was named directly and is not a Python source.
    #[error("{}: not a Python source file", .0.display())]
    NotPython(PathBuf),

    /// Explicit targets resolved to different configuration contexts.
    #[error(
        "check paths {} ({first_source}) and {} ({second_source}) resolve to different \
         configuration sources; select paths under one pyproject.toml or run separate checks",
        first_path.display(),
        second_path.display()
    )]
    ConflictingConfigurations {
        /// The first target, which establishes the run's configuration context.
        first_path: PathBuf,
        /// Its configuration source, or the default-context label.
        first_source: String,
        /// The target whose context conflicts.
        second_path: PathBuf,
        /// Its configuration source, or the default-context label.
        second_source: String,
    },

    /// The directory walk itself failed.
    #[error("could not walk {}: {message}", path.display())]
    #[non_exhaustive]
    Walk {
        /// The root of the walk.
        path: PathBuf,
        /// What the walker complained about.
        message: String,
    },

    /// The findings were computed and could not be written to stdout.
    ///
    /// Keeps the [`std::io::Error`] so `status` can tell a closed pipe from a full disk.
    #[error("could not write to stdout: {0}")]
    Output(#[source] std::io::Error),
}

/// One block, plus whatever the marker above it silences.
///
/// Suppression is applied before clustering, or a marker in one file would change the weakest edge
/// reported for another. Not `#[non_exhaustive]`: callers build it to call [`findings`].
#[derive(Debug, Clone)]
pub struct Source {
    /// The block itself.
    pub block: ProseBlock,
    /// What the marker on the line above it silences, if there was one.
    pub suppressed: Suppression,
    /// The word limits for this block's file: [`Config::limits_for`] of its path.
    pub limits: Limits,
}

/// Runs the command line and returns the process exit code.
///
/// `arguments` excludes the program name: `["check", "."]`. Findings go to stdout and diagnostics
/// to stderr. [`execute`] is the same run with the outcome returned as a value.
#[must_use]
pub fn run<I: IntoIterator<Item = OsString>>(arguments: I) -> ExitCode {
    status(arguments).into()
}

// A failed diagnostic must not discard the stdout report or change the exit status.
macro_rules! diagnostic {
    ($($arg:tt)*) => {
        let _ = writeln!(std::io::stderr().lock(), $($arg)*);
    };
}

/// [`run`] with the answer still an [`ExitStatus`], reporting failures to stderr when available.
pub(crate) fn status<I: IntoIterator<Item = OsString>>(arguments: I) -> ExitStatus {
    execute(arguments).unwrap_or_else(|error| {
        // A closed pipe (`| head`) is the reader's choice: exit 0 as ruff does, not the Rust
        // default 101. Every other write failure must stay exit 2, so never widen this test.
        if reader_stopped_reading(&error) {
            return ExitStatus::Success;
        }
        diagnostic!("error: {error}");
        ExitStatus::Error
    })
}

/// Whether `error` is a consumer that closed the pipe, rather than a failure worth reporting.
///
/// Pure so the narrowness can be tested: a real `ENOSPC` on stdout is not reproducible in tests.
fn reader_stopped_reading(error: &Error) -> bool {
    matches!(error, Error::Output(source) if source.kind() == std::io::ErrorKind::BrokenPipe)
}

/// Writes to stdout, turning any write failure into [`Error::Output`].
///
/// Every byte on stdout goes through here. The closure lets the findings loop share one buffer and
/// stop at the first failed write.
///
/// It writes to a duplicate of fd 1 instead of [`std::io::stdout`], which silently returns
/// `Ok(())` on `EBADF` (an fd opened read-only, a directory, or closed), so the run would exit in
/// silence. The dup uses safe code only and dropping it never closes fd 1. The explicit flush is
/// needed because [`std::io::BufWriter`] drops errors on `Drop`. Non-Unix keeps the old behaviour.
fn emit(write: impl FnOnce(&mut dyn Write) -> std::io::Result<()>) -> Result<(), Error> {
    #[cfg(unix)]
    {
        use std::os::fd::AsFd as _;

        // One `dup` per call; the findings loop is a single call.
        let duplicate = std::io::stdout()
            .as_fd()
            .try_clone_to_owned()
            .map_err(Error::Output)?;
        let mut out = std::io::BufWriter::new(std::fs::File::from(duplicate));
        write(&mut out)
            .and_then(|()| out.flush())
            .map_err(Error::Output)
    }
    #[cfg(not(unix))]
    {
        let mut out = std::io::stdout().lock();
        write(&mut out)
            .and_then(|()| out.flush())
            .map_err(Error::Output)
    }
}

/// [`run`] with the outcome still typed, for a caller that is not a process.
///
/// It still writes findings to stdout and diagnostics to stderr.
///
/// # Errors
///
/// Returns [`Error`] when the command is malformed, any target or configuration context is invalid,
/// a walk cannot start, or stdout cannot accept the report. Findings and mid-walk/read refusals are
/// outcomes, not startup errors.
pub fn execute<I: IntoIterator<Item = OsString>>(arguments: I) -> Result<ExitStatus, Error> {
    let (paths, format) = match parse(arguments)? {
        Invocation::Help => {
            emit(|out| out.write_all(help().as_bytes()))?;
            return Ok(ExitStatus::Success);
        }
        Invocation::Version => {
            emit(|out| writeln!(out, "{}", version_line()))?;
            return Ok(ExitStatus::Success);
        }
        Invocation::Rules => {
            emit(|out| out.write_all(rules_listing().as_bytes()))?;
            return Ok(ExitStatus::Success);
        }
        Invocation::Check { paths, format } => (paths, format),
    };

    let (config, walked_roots) = prepare_walks(&paths)?;
    if config.ignores_everything() {
        // "Nothing was found" must not look like "nothing could be found".
        diagnostic!(
            "warning: every rule ({}) is disabled by `ignore` in {}; this run cannot report a \
             finding",
            rules::shipping_codes(),
            config.source.as_ref().map_or_else(
                || "the configuration".to_owned(),
                |p| p.display().to_string()
            ),
        );
    }

    let Walked {
        files,
        excluded,
        skipped: unwalkable,
    } = merge_walks(&paths, walked_roots);
    let excluded_measurable = excluded.len();
    // A walk that hit an unreadable `.py` already reported it; "no Python files" would contradict.
    if files.is_empty() && unwalkable.is_empty() {
        if paths.len() == 1 {
            diagnostic!("warning: no Python files under {}", paths[0].display());
        } else {
            diagnostic!("warning: no Python files under the selected paths");
        }
        // Name `exclude` when it emptied the walk. Gated on what the walk removed, not on the
        // configured globs: a glob that matched nothing emptied nothing.
        if excluded_measurable > 0 {
            diagnostic!(
                // Not a completeness claim: `complete` stays true, `exclude` is a boundary.
                "warning: `exclude` in {} removed {excluded_measurable} path(s) that could have \
                 been measured; nothing outside the excluded set was left to check",
                config.source.as_ref().map_or_else(
                    || "the configuration".to_owned(),
                    |p| p.display().to_string()
                ),
            );
        }
    }

    // One list for walk and read refusals, so exit code, document and stderr cannot disagree.
    let (sources, mut skipped, mut warnings, places, copies) = read(&files, &config);
    skipped.extend(unwalkable);
    report_unknown_marker_codes(&sources, &config, &mut warnings);
    warn_sorted(warnings);
    let mut findings = findings(sources, &config);
    // `retain` visits each finding once, in order.
    let mut verdicts = copies.explain(&findings).into_iter();
    findings.retain(|finding| {
        let is_copy = verdicts.next().unwrap_or(false);
        !(places.self_contained(finding) || config.skip_self_contained_trees && is_copy)
    });
    let status = if skipped.is_empty() {
        if findings.is_empty() {
            ExitStatus::Success
        } else {
            ExitStatus::Failure
        }
    } else {
        ExitStatus::Incomplete
    };

    // Before stdout: a closed pipe returns early, and the skips must still reach stderr.
    report_skipped(&skipped, &config);

    match format {
        Format::Text => {
            emit(|out| {
                for finding in &findings {
                    writeln!(out, "{finding}")?;
                }
                write_text_summary(out, &findings, &skipped)
            })?;
            // Gated on the exit status, not `findings.is_empty()`, so a partial run is never
            // "All checks passed!".
            if matches!(status, ExitStatus::Success) {
                success_line()?;
            }
        }
        Format::Json => {
            let excluded = excluded
                .iter()
                .map(|path| path.display().to_string())
                .collect();
            // A closed pipe leaves a truncated document. That is deliberate: inventing a closing
            // brace would hand over valid JSON that silently omits findings.
            emit(|out| {
                out.write_all(
                    Report::new(findings, skipped.clone(), excluded)
                        .to_json()
                        .as_bytes(),
                )
            })?;
        }
    }

    Ok(status)
}

/// Validates and walks every explicit root before any source is read.
fn prepare_walks(paths: &[PathBuf]) -> Result<(Config, Vec<Walked>), Error> {
    let Some(first_path) = paths.first() else {
        return Err(Error::Usage("check needs a path".to_owned()));
    };
    // First: a mistyped path has no configuration, and would be reported as a conflict of two.
    if let Some(missing) = paths.iter().find(|path| !path.exists()) {
        return Err(Error::Missing(missing.clone()));
    }
    let mut loader = config::Loader::default();
    let first = loader.load(first_path)?;
    let config = first.config.clone();
    let excluded = first.excluded.clone();
    for path in paths.iter().skip(1) {
        let candidate = &loader.load(path)?.config;
        if candidate.source != config.source {
            return Err(Error::ConflictingConfigurations {
                first_path: first_path.clone(),
                first_source: config_source_label(&config),
                second_path: path.clone(),
                second_source: config_source_label(candidate),
            });
        }
    }
    let walks = paths
        .iter()
        .map(|path| python_files(path, &excluded))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((config, settle_links(walks, &excluded)))
}

/// The final human-readable line for a non-clean run.
fn write_text_summary(
    out: &mut dyn Write,
    findings: &[Finding],
    skipped: &[Skipped],
) -> std::io::Result<()> {
    if !findings.is_empty() {
        write!(out, "Found {} findings (", findings.len())?;
        let mut separator = "";
        for rule in Rule::ALL {
            let count = findings
                .iter()
                .filter(|finding| finding.code == rule)
                .count();
            if count > 0 {
                write!(out, "{separator}{}: {count}", rule.code())?;
                separator = ", ";
            }
        }
        if skipped.is_empty() {
            writeln!(out, ").")?;
        } else {
            writeln!(
                out,
                "); check incomplete: {} file{} skipped.",
                skipped.len(),
                if skipped.len() == 1 { "" } else { "s" }
            )?;
        }
    } else if !skipped.is_empty() {
        writeln!(
            out,
            "No findings; check incomplete: {} file{} skipped.",
            skipped.len(),
            if skipped.len() == 1 { "" } else { "s" }
        )?;
    }
    Ok(())
}

/// What a run that read the whole tree and found nothing says, worded as ruff words it.
const SUCCESS_LINE: &str = "All checks passed!";

/// [`SUCCESS_LINE`] on stdout, green when the terminal wants colour.
///
/// Not silent: zero bytes would look like a crash or an empty walk. `--format json` never prints
/// it.
fn success_line() -> Result<(), Error> {
    let no_color = std::env::var_os("NO_COLOR");
    if use_colour(std::io::stdout().is_terminal(), no_color.as_deref()) {
        // SGR 32 and reset, written out: two escape sequences do not justify a dependency.
        emit(|out| writeln!(out, "\u{1b}[32m{SUCCESS_LINE}\u{1b}[0m"))
    } else {
        emit(|out| writeln!(out, "{SUCCESS_LINE}"))
    }
}

/// `NO_COLOR=` (empty) counts as unset, per `no-color.org`.
fn use_colour(is_terminal: bool, no_color: Option<&OsStr>) -> bool {
    is_terminal && no_color.is_none_or(OsStr::is_empty)
}

/// Names every file the run could not read, and once what that did to `TPX003`.
fn report_skipped(skipped: &[Skipped], config: &Config) {
    if skipped.is_empty() {
        return;
    }
    // The walk is unordered, so sort for reproducible output.
    let mut lines: Vec<String> = skipped
        .iter()
        .map(|entry| format!("  {}: {}", entry.path, entry.reason))
        .collect();
    lines.sort();
    diagnostic!(
        "warning: {} file(s) skipped:\n{}",
        skipped.len(),
        lines.join("\n")
    );

    if !config.ignores(Rule::DuplicateProse) {
        diagnostic!(
            "warning: TPX003 was computed over an incomplete set of files; a missing file makes a \
             different cluster graph, not the same clusters minus a file"
        );
    }
}

// Hand-written: the grammar is too small to justify an argument-parser dependency.
fn parse<I: IntoIterator<Item = OsString>>(arguments: I) -> Result<Invocation, Error> {
    let mut arguments = arguments.into_iter().map(|argument| {
        argument
            .into_string()
            .map_err(|raw| Error::Usage(format!("argument is not valid UTF-8: {}", raw.display())))
    });

    let Some(first) = arguments.next().transpose()? else {
        return Err(Error::Usage("expected a subcommand".to_owned()));
    };
    // `--help` ignores what follows, as shipped since 0.1.0; the newer flags are strict.
    if matches!(first.as_str(), "--help" | "-h") {
        return Ok(Invocation::Help);
    }
    if matches!(first.as_str(), "--version" | "-V") {
        return alone(Invocation::Version, &first, &mut arguments);
    }
    if first == "--rules" {
        return alone(Invocation::Rules, &first, &mut arguments);
    }
    if first != "check" {
        return Err(Error::Usage(format!("unknown subcommand `{first}`")));
    }

    let mut paths = Vec::new();
    // `Option` so a second `--format` is an error, not last-one-wins.
    let mut format: Option<Format> = None;
    let mut pending = arguments.collect::<Result<Vec<_>, _>>()?.into_iter();

    while let Some(argument) = pending.next() {
        match argument.as_str() {
            "--help" | "-h" => return Ok(Invocation::Help),
            "--format" => {
                let value = pending
                    .next()
                    .ok_or_else(|| Error::Usage("`--format` needs a value".to_owned()))?;
                set_format(&mut format, parse_format(&value)?)?;
            }
            _ if argument.starts_with("--format=") => {
                let value = parse_format(&argument["--format=".len()..])?;
                set_format(&mut format, value)?;
            }
            _ if argument.starts_with('-') => {
                return Err(Error::Usage(format!("unknown option `{argument}`")));
            }
            _ => paths.push(PathBuf::from(argument)),
        }
    }

    if paths.is_empty() {
        return Err(Error::Usage("check needs a path".to_owned()));
    }
    Ok(Invocation::Check {
        paths,
        format: format.unwrap_or_default(),
    })
}

/// A reporting flag takes nothing else, so `--version --rules` or `--rules src` is refused.
fn alone<I: Iterator<Item = Result<String, Error>>>(
    invocation: Invocation,
    flag: &str,
    rest: &mut I,
) -> Result<Invocation, Error> {
    match rest.next().transpose()? {
        None => Ok(invocation),
        Some(extra) => Err(Error::Usage(format!(
            "`{flag}` takes no other arguments; got `{extra}`"
        ))),
    }
}

fn set_format(slot: &mut Option<Format>, format: Format) -> Result<(), Error> {
    if slot.is_some() {
        return Err(Error::Usage(
            "`--format` was given more than once; it takes exactly one value".to_owned(),
        ));
    }
    *slot = Some(format);
    Ok(())
}

fn parse_format(value: &str) -> Result<Format, Error> {
    match value {
        "text" => Ok(Format::Text),
        "json" => Ok(Format::Json),
        other => Err(Error::Usage(format!(
            "unknown format `{other}`; expected `text` or `json`"
        ))),
    }
}

/// Whether a directory may be behind this symlink: a target that exists but cannot be examined counts,
/// a dangling link does not. Only a symlink costs a `stat`.
fn may_link_to_directory(entry: &DirEntry) -> bool {
    entry.path_is_symlink()
        && entry.path().metadata().map_or_else(
            |error| !matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory),
            |target| target.is_dir(),
        )
}

/// The value for [`WalkBuilder::require_git`], which stops the `.gitignore` search at a repository root
/// but, outside a repository, reads no `.gitignore` at all. The markers are the crate's own.
///
/// shortcut: a walk that starts outside git has no boundary at a repository below it; split the walk
/// there if that matters.
fn lies_in_repository(canonical: &Path) -> bool {
    canonical
        .ancestors()
        .any(|directory| directory.join(".git").exists() || directory.join(".jj").exists())
}

/// Every Python file under `root`, in whatever order the walk produced.
///
/// Deliberately unsorted, so a missing sort in [`findings`] cannot hide behind an ordered input.
fn python_files(root: &Path, excluded: &Override) -> Result<(Walked, Directories), Error> {
    let is_file = root.is_file();
    if is_file && !is_python_source(root) {
        return Err(Error::NotPython(root.to_path_buf()));
    }

    // An explicit .py symlink can point to a file with a different extension.
    let walked = if is_file || excluded.is_empty() {
        root.to_path_buf()
    } else {
        // Globs match relative to the config file, so walk the canonical root; `reroot` restores
        // the typed paths in the output.
        std::fs::canonicalize(root).map_err(|error| Error::Walk {
            path: root.to_path_buf(),
            message: error.to_string(),
        })?
    };

    // Resolved before the walk: a root link that changes meanwhile must not vouch for its new target.
    // A file root enters no directory, and a run may name thousands of them.
    let identity = if is_file {
        root.to_path_buf()
    } else {
        path_identity(root)
    };

    let mut builder = WalkBuilder::new(&walked);
    // No ignore rule applies to a file named directly.
    builder.require_git(!is_file && lies_in_repository(&identity));

    // `filter_entry`, not `overrides`: `overrides` prunes before our code runs, so we could not
    // record what `exclude` actually removed. Pruning, root visiting and `.gitignore` precedence
    // behave the same as with `overrides`.
    // ponytail: the walker is serial (`build()`), so this lock is never contended.
    let removed: Arc<Mutex<Vec<PathBuf>>> = Arc::new(Mutex::new(Vec::new()));
    if !excluded.is_empty() {
        let excluded = excluded.clone();
        let observed = Arc::clone(&removed);
        let (typed, canonical) = (root.to_path_buf(), walked.clone());
        builder.filter_entry(move |entry| {
            let is_dir = entry.file_type().is_some_and(|kind| kind.is_dir());
            if !excluded.matched(entry.path(), is_dir).is_ignore() {
                return true;
            }
            // Only paths that could have been measured. A directory counts without descending into
            // it, so excluding a directory of images still reports a removed path.
            if is_dir || is_python_source(entry.path()) || may_link_to_directory(entry) {
                let path = reroot(&typed, &canonical, entry.path().to_path_buf());
                observed
                    .lock()
                    .expect("the walk is serial and nothing in this closure panics")
                    .push(path);
            }
            false
        });
    }

    let shown = |path: PathBuf| reroot(root, &walked, path).display().to_string();
    let mut files = Vec::new();
    let mut entered = HashSet::new();
    let mut links = Vec::new();
    let mut skipped = Vec::new();
    for entry in builder.build() {
        let entry = match entry {
            Ok(entry) => entry,
            // An error below the root is a skip, not exit 2, so one unreadable directory does not
            // discard the whole run. A malformed ignore file is not an error here: as in git, only
            // its bad lines are lost.
            Err(error) => {
                if let ignore::Error::WithPath { path, err } = &error
                    && err.depth().is_some_and(|depth| depth > 0)
                {
                    skipped.push(Skipped {
                        path: shown(path.clone()),
                        // The inner error: `Skipped` already carries the path.
                        reason: err.to_string(),
                    });
                    continue;
                }
                return Err(Error::Walk {
                    path: root.to_path_buf(),
                    message: error.to_string(),
                });
            }
        };

        let may_link_to_directory = may_link_to_directory(&entry);
        // The walk follows a link only when it is the root.
        if entry.file_type().is_some_and(|kind| kind.is_dir())
            || may_link_to_directory && entry.depth() == 0
        {
            entered.insert(reroot(&identity, &walked, entry.into_path()));
            continue;
        }
        if may_link_to_directory {
            links.push(reroot(root, &walked, entry.into_path()));
            continue;
        }
        if !is_python_source(entry.path()) {
            continue;
        }
        match entry.file_type() {
            Some(kind) if kind.is_file() => files.push(reroot(root, &walked, entry.into_path())),
            // Every other `*.py` symlink is a skip, without exception: the walk does not follow links,
            // so the tree was not read whole. Earlier guards on where the target lives all reopened a
            // false green. A symlink named directly as an argument is still measured.
            Some(kind) if kind.is_symlink() => skipped.push(Skipped {
                path: shown(entry.into_path()),
                reason: "symlinks are not followed, so this file was not measured".to_owned(),
            }),
            // A FIFO, socket or device named `*.py` (or an unknown kind): not read, so not complete.
            _ => skipped.push(Skipped {
                path: shown(entry.into_path()),
                reason: "not a regular file".to_owned(),
            }),
        }
    }
    // `Arc::into_inner` is `None` here: the builder still holds the closure's handle.
    let excluded = std::mem::take(
        &mut *removed
            .lock()
            .expect("the walk is serial and nothing in the filter panics"),
    );
    let walk = Walked {
        files,
        excluded,
        skipped,
    };
    Ok((walk, Directories { entered, links }))
}

/// The directories one walk met.
struct Directories {
    /// The canonical path of every directory the walk entered, the root included.
    entered: HashSet<PathBuf>,
    /// Every symlink below the root that may lead to a directory, for [`settle_links`].
    links: Vec<PathBuf>,
}

/// Runs after every walk, because another root may have read a link's target. A link into an excluded
/// directory is excluded; one that leads to unread Python is a skip.
fn settle_links(walks: Vec<(Walked, Directories)>, excluded: &Override) -> Vec<Walked> {
    // Resolving thousands of named files is only worth it for a link to compare them with.
    if walks
        .iter()
        .all(|(_, directories)| directories.links.is_empty())
    {
        return walks.into_iter().map(|(walk, _)| walk).collect();
    }
    let mut accounted = HashSet::new();
    let mut unread = HashSet::new();
    for (walk, directories) in &walks {
        accounted.extend(directories.entered.iter().cloned());
        // A walk that entered no directory had a file as its root.
        if directories.entered.is_empty() {
            accounted.extend(walk.files.iter().map(|file| path_identity(file)));
        }
    }
    walks
        .into_iter()
        .map(|(mut walk, directories)| {
            for link in directories.links {
                let target = path_identity(&link);
                if lies_in_excluded(&target, excluded) {
                    walk.excluded.push(link);
                } else if unread.contains(&target)
                    || leads_to_unread_python(&link, excluded, &mut accounted)
                {
                    unread.insert(target);
                    walk.skipped.push(Skipped {
                        path: link.display().to_string(),
                        reason:
                            "symlinks are not followed, so nothing behind this one was measured"
                                .to_owned(),
                    });
                }
            }
            walk
        })
        .collect()
}

/// Whether `exclude` covers a path that may lie outside the configuration's directory. The matcher
/// alone cuts that directory off by bytes and would read `appgen/a.py` as `gen/a.py` below `app`.
fn is_excluded(path: &Path, is_dir: bool, excluded: &Override) -> bool {
    excluded.matched(path, is_dir).is_ignore()
        && path != excluded.path()
        && path.starts_with(excluded.path())
}

/// Whether `exclude` covers the directory or one above it.
fn lies_in_excluded(directory: &Path, excluded: &Override) -> bool {
    directory
        .ancestors()
        .any(|ancestor| is_excluded(ancestor, true, excluded))
}

/// Searches behind a directory link as if its target were named on the command line, up to the first
/// Python file not in `accounted`, by itself or by its directory. What cannot be examined counts as Python.
///
/// A search that finds none adds its directories to `accounted`, so none is searched twice.
fn leads_to_unread_python(
    link: &Path,
    excluded: &Override,
    accounted: &mut HashSet<PathBuf>,
) -> bool {
    let mut searched = HashSet::new();
    let mut pending = vec![link.to_path_buf()];
    while let Some(link) = pending.pop() {
        let Ok(target) = std::fs::canonicalize(link) else {
            return true;
        };
        if accounted.contains(&target)
            || searched.contains(&target)
            || lies_in_excluded(&target, excluded)
        {
            continue;
        }
        let in_repository = lies_in_repository(&target);
        let mut builder = WalkBuilder::new(&target);
        builder.require_git(in_repository);
        let excluded = excluded.clone();
        builder.filter_entry(move |entry| {
            let is_dir = entry.file_type().is_some_and(|kind| kind.is_dir());
            !is_excluded(entry.path(), is_dir, &excluded)
        });
        for entry in builder.build() {
            let Ok(entry) = entry else {
                return true;
            };
            if entry.file_type().is_some_and(|kind| kind.is_dir()) {
                // From outside git, a `.gitignore` above a repository hid files that its own search reads.
                if in_repository || !lies_in_repository(entry.path()) {
                    searched.insert(entry.into_path());
                }
                continue;
            }
            // Whatever lies directly in an accounted directory has its own verdict already.
            if entry
                .path()
                .parent()
                .is_some_and(|parent| accounted.contains(parent))
            {
                continue;
            }
            if may_link_to_directory(&entry) {
                pending.push(entry.into_path());
            } else if is_python_source(entry.path()) && !accounted.contains(entry.path()) {
                return true;
            }
        }
    }
    accounted.extend(searched);
    false
}

struct Walked {
    /// Every Python file the walk yielded, unsorted — see [`python_files`].
    files: Vec<PathBuf>,
    /// Every path the exclude matcher removed that could have been measured, observed during the
    /// walk, unsorted. A pruned directory is one path.
    excluded: Vec<PathBuf>,
    /// Everything the walk could not measure, in the same shape [`read`] produces: a directory below
    /// the root it could not enter, or a `*.py` entry that is not a regular file.
    skipped: Vec<Skipped>,
}

/// Merges walks without measuring one physical file twice.
///
/// Explicit files win over directory results whatever their CLI position. Canonical paths are
/// identity keys only; reported paths stay as the winning walk reached them.
fn merge_walks(paths: &[PathBuf], walks: Vec<Walked>) -> Walked {
    let mut explicit_files = Vec::new();
    let mut nested_files = Vec::new();
    let mut excluded = Vec::new();
    let mut skipped = Vec::new();

    for (path, walk) in paths.iter().zip(walks) {
        if path.is_file() {
            explicit_files.extend(walk.files);
        } else {
            nested_files.extend(walk.files);
        }
        excluded.extend(walk.excluded);
        skipped.extend(walk.skipped);
    }

    let mut measured = HashSet::new();
    let mut files = Vec::new();
    for file in explicit_files {
        if measured.insert(path_identity(&file)) {
            files.push(file);
        }
    }
    // A walked regular file and a skipped symlink are both identified by directory and name.
    // Following the final component would collapse separate links to the same target.
    // Cache one `canonicalize` per directory, not per file (9% of a 15 000-file run).
    let mut directories: HashMap<PathBuf, Option<PathBuf>> = HashMap::new();
    let mut entry_identity = |file: &Path| {
        file.parent()
            .zip(file.file_name())
            .and_then(|(parent, name)| {
                // The parent of a bare argument like `link.py` is the empty path.
                let parent = if parent.as_os_str().is_empty() {
                    Path::new(".")
                } else {
                    parent
                };
                directories
                    .entry(parent.to_path_buf())
                    .or_insert_with(|| std::fs::canonicalize(parent).ok())
                    .as_ref()
                    .map(|directory| directory.join(name))
            })
            .unwrap_or_else(|| file.to_path_buf())
    };
    for file in nested_files {
        if measured.insert(entry_identity(&file)) {
            files.push(file);
        }
    }

    // By entry, not by target: an excluded link stays excluded when its target is measured.
    let explicit_roots: HashSet<PathBuf> = paths
        .iter()
        .flat_map(|path| [path_identity(path), entry_identity(path)])
        .collect();
    let mut seen_excluded = HashSet::new();
    excluded.retain(|path| {
        let identity = entry_identity(path);
        !explicit_roots.contains(&identity)
            && !measured.contains(&identity)
            && seen_excluded.insert(identity)
    });

    let mut seen_skipped = HashSet::new();
    #[cfg(unix)]
    let mut seen_links = HashSet::new();
    skipped.retain(|entry| {
        let path = Path::new(&entry.path);
        if let Ok(metadata) = path.symlink_metadata()
            && metadata.is_symlink()
        {
            // On a case-insensitive filesystem the same link can have several spellings.
            // A hard-linked symlink has multiple directory entries, so keep those by name.
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                if metadata.nlink() == 1 {
                    return seen_links.insert((metadata.dev(), metadata.ino()));
                }
            }
            return seen_skipped.insert(entry_identity(path));
        }
        seen_skipped.insert(path_identity(path))
    });

    Walked {
        files,
        excluded,
        skipped,
    }
}

/// A canonical identity key for deduplication, never a reported path.
///
/// For a dangling or vanished path the parent is canonicalised and the name reattached.
fn path_identity(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| {
        path.parent()
            .and_then(|parent| std::fs::canonicalize(parent).ok())
            .and_then(|parent| path.file_name().map(|name| parent.join(name)))
            .unwrap_or_else(|| path.to_path_buf())
    })
}

fn config_source_label(config: &Config) -> String {
    config.source.as_ref().map_or_else(
        || "defaults: no [tool.tooprolix] found".to_owned(),
        |source| source.display().to_string(),
    )
}

/// Puts a walked path back under the root as the user typed it.
fn reroot(typed: &Path, walked: &Path, path: PathBuf) -> PathBuf {
    match path.strip_prefix(walked) {
        // The root itself: `typed.join("")` would append a separator.
        Ok(rest) if rest.as_os_str().is_empty() => typed.to_path_buf(),
        Ok(rest) => typed.join(rest),
        // Unreachable. Keep the walked path: a wrong path is visible, a dropped file is not.
        Err(_) => path,
    }
}

/// Reads and extracts every file, returning what parsed, what did not, where each file sits, and
/// the digest of each file that may be a copy.
///
/// Infallible: every failure is a [`Skipped`] entry, and all of them are reported, not just the
/// first.
fn read(
    files: &[PathBuf],
    config: &Config,
) -> (Vec<Source>, Vec<Skipped>, Vec<String>, Places, Copies) {
    let limits = config::PerFileLimits::new(config);
    let budget = Budget::default();
    let modules = Modules::of(files);
    let mut copies = if config.skip_self_contained_trees {
        Copies::of(files)
    } else {
        Copies::default()
    };
    // Reading and parsing are most of a run and need nothing from other files.
    let extracted = in_parallel(files, |file| {
        let text = extract::read_source(file)?;
        let _parsing = budget.hold(text.len());
        let mut blocks = extract::extract(file, &text)?;
        for block in &mut blocks {
            if !block.narrative.is_empty() && block.is_large_enough() && modules.cited_by(block) {
                block.narrative.clear();
            }
        }
        let mut warnings = Vec::new();
        let sources = sources_of(blocks, &text, limits.limits_for(file), &mut warnings);
        // Of this text: the file may change before the verdict, which must not be on another text.
        let digest = copies.digest_of(file, &text);
        Ok::<_, extract::Error>((sources, warnings, digest))
    });

    let mut sources = Vec::new();
    let mut skipped = Vec::new();
    // Collected, not printed: the loop runs in walk order. [`warn_sorted`] orders them.
    let mut warnings = Vec::new();
    // Caches shared across files, so these lookups stay on this thread.
    let mut attributes = Attributes::default();
    let mut places = Places::default();
    for (file, result) in files.iter().zip(extracted) {
        match result {
            Ok((mut read, file_warnings, digest)) => {
                if let Some(digest) = digest {
                    copies.insert(file, digest);
                }
                let place = config
                    .skip_self_contained_trees
                    .then(|| attributes.repository(file))
                    .flatten()
                    .map(|(root, relative)| Place::of(&root, &relative))
                    .unwrap_or_default();
                if attributes.marked(file) || place.kept_apart {
                    for source in &mut read {
                        source.block.narrative.clear();
                    }
                }
                places.insert(file, place);
                sources.extend(read);
                warnings.extend(file_warnings);
            }
            // Io and parse failures alike: this file was not measured.
            Err(error) => skipped.push(Skipped {
                path: file.display().to_string(),
                reason: match error {
                    // `Skipped` already carries the path.
                    extract::Error::Io { source, .. } => format!("could not read: {source}"),
                    error => error.to_string(),
                },
            }),
        }
    }

    (sources, skipped, warnings, places, copies)
}

/// How many bytes of source the workers of one [`read`] parse at once.
///
/// A syntax tree takes about a hundred times its source, so without a bound peak memory grew with
/// the core count: twenty 360 kB files took 352 MiB on ten workers and 119 MiB on one thread. A
/// larger file still runs, alone.
const PARSE_BUDGET: usize = 1 << 20;

/// The bytes of source being parsed now, shared by the workers of one [`read`].
#[derive(Default)]
struct Budget {
    held: Mutex<usize>,
    released: Condvar,
}

impl Budget {
    /// Holds `bytes` of [`PARSE_BUDGET`] until the result is dropped.
    fn hold(&self, bytes: usize) -> Held<'_> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        // Whoever holds a share is parsing, not waiting, so it returns the share and wakes this.
        while *held > 0 && *held + bytes > PARSE_BUDGET {
            held = self
                .released
                .wait(held)
                .unwrap_or_else(PoisonError::into_inner);
        }
        *held += bytes;
        Held {
            budget: self,
            bytes,
        }
    }
}

/// A share of a [`Budget`], returned on drop.
struct Held<'a> {
    budget: &'a Budget,
    bytes: usize,
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        *self
            .budget
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner) -= self.bytes;
        self.budget.released.notify_all();
    }
}

/// `work` applied to every item on all available cores, the results in input order.
///
/// Every item runs on a worker, so how deep a file may nest does not depend on the core count.
/// If no thread can be spawned the work runs here, on the caller's stack.
pub(crate) fn in_parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let claim = || {
        let mut done = Vec::new();
        // Relaxed: the counter only hands out indices; `join` publishes the results.
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(index) else {
                return done;
            };
            done.push((index, work(item)));
        }
    };
    let threads = std::thread::available_parallelism()
        .map_or(1, std::num::NonZeroUsize::get)
        .min(items.len());
    let mut results = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .filter_map(|_| {
                std::thread::Builder::new()
                    // Leave room for the worker frames above the parser.
                    .stack_size(extract::PARSE_STACK + (1 << 20))
                    .spawn_scoped(scope, claim)
                    .ok()
            })
            .collect();
        let mut results = if workers.is_empty() {
            claim()
        } else {
            Vec::new()
        };
        for worker in workers {
            // A worker's panic stays a panic of this run, as it was on one thread.
            results.extend(
                worker
                    .join()
                    .unwrap_or_else(|payload| std::panic::resume_unwind(payload)),
            );
        }
        results
    });
    results.sort_unstable_by_key(|&(index, _)| index);
    results.into_iter().map(|(_, result)| result).collect()
}

fn warn_sorted(mut warnings: Vec<String>) {
    warnings.sort();
    warnings.dedup();
    for warning in warnings {
        diagnostic!("{warning}");
    }
}

/// Pairs every block with the marker on the physical line above it, and reports the near-misses.
///
/// Near-misses are detected here because only this function still has the lines; they are
/// appended to `warnings` for [`warn_sorted`] to order.
fn sources_of(
    blocks: Vec<ProseBlock>,
    text: &str,
    limits: Limits,
    warnings: &mut Vec<String>,
) -> Vec<Source> {
    // Most files yield no blocks, so skip indexing their lines.
    if blocks.is_empty() {
        return Vec::new();
    }
    let lines: Vec<&str> = text
        .universal_newlines()
        .map(|line| line.as_str())
        .collect();

    blocks
        .into_iter()
        .map(|block| {
            // `line_start` is 1-based, so the line above it is index `line_start - 2`.
            let suppressed = block
                .line_start
                .checked_sub(2)
                .and_then(|index| lines.get(index))
                .and_then(|line| parse_marker(line))
                .unwrap_or_default();

            // A failed comment marker becomes the block's first line; a failed docstring marker
            // stays the line above. Check both so the warning does not depend on block kind.
            for line_number in [block.line_start.saturating_sub(1), block.line_start] {
                if line_number > 0
                    && lines
                        .get(line_number - 1)
                        .is_some_and(|line| rules::is_near_miss(line))
                {
                    warnings.push(format!(
                        "warning: {}:{line_number}: this is not an opt-out marker and silences \
                         nothing; the form is `# !TPX001` — `# !TPX001,TPX002` for several, \
                         `# !TPX*` for all",
                        block.path.display(),
                    ));
                }
            }
            Source {
                block,
                suppressed,
                limits,
            }
        })
        .collect()
}

/// Says which relevant blocks have markers naming a code that does not work: one no rule answers to,
/// or one after a comma and a space.
///
/// A warning, not a failure; the finding still appears, so the typo fails closed. A block is
/// relevant if it exceeds an active volume limit or clears the old TPX003 size floor (regardless
/// of `ignore`). Appends to `warnings` for [`warn_sorted`] to order.
fn report_unknown_marker_codes(sources: &[Source], config: &Config, warnings: &mut Vec<String>) {
    for source in sources {
        let volume_rule = Rule::volume_for(source.block.kind);
        let relevant_to_volume = !config.ignores(volume_rule)
            && source
                .limits
                .exceeds(source.block.kind, source.block.size_words());
        let relevant_to_old_floor = source.block.is_large_enough();
        if !relevant_to_volume && !relevant_to_old_floor {
            continue;
        }
        let path = source.block.path.display();
        let line = source.block.line_start.saturating_sub(1);
        for code in source.suppressed.unknown_codes() {
            warnings.push(format!(
                "warning: {path}:{line}: `{code}` in an opt-out marker is not a rule code; it \
                 silences nothing",
            ));
        }
        for code in source.suppressed.spaced_codes() {
            warnings.push(format!(
                "warning: {path}:{line}: `{code}` after a comma and a space is part of the reason \
                 and silences nothing; separate codes with a comma alone and the reason with a \
                 space: `# !TPX001,TPX002 reason`",
            ));
        }
    }
}

/// Every finding for `sources`, ordered.
///
/// Pure: no filesystem, no configuration discovery, no output, so ordering is testable. The
/// self-contained-tree rules read the repository, so [`execute`] applies them after this.
///
/// Marked `TPX003` blocks are filtered before [`duplicates`], because a cluster's weakest edge
/// depends on its membership. A rule in `ignore` is skipped entirely; a marker can only remove
/// findings, never re-enable a rule.
#[must_use]
pub fn findings(sources: Vec<Source>, config: &Config) -> Vec<Finding> {
    let mut findings = Vec::new();

    for source in &sources {
        let rule = Rule::volume_for(source.block.kind);
        if config.ignores(rule) || source.suppressed.silences(rule) {
            continue;
        }
        findings.extend(
            volume(std::slice::from_ref(&source.block), source.limits)
                .overruns
                .iter()
                .map(Finding::from_overrun),
        );
    }

    if !config.ignores(Rule::DuplicateProse) {
        let duplicate_blocks: Vec<ProseBlock> = sources
            .into_iter()
            .filter(|source| !source.suppressed.silences(Rule::DuplicateProse))
            .map(|source| source.block)
            .collect();
        findings.extend(
            duplicates(&duplicate_blocks, config.duplicate_min_similarity)
                .clusters
                .iter()
                .map(Finding::from_cluster),
        );
    }

    // The walk is unordered, so this sort alone makes the output depend only on the contents.
    findings.sort_by(|left, right| left.sort_key().cmp(&right.sort_key()));
    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::volume::Limits;
    use crate::extract::extract;

    fn command(arguments: &[&str]) -> Result<Invocation, Error> {
        parse(arguments.iter().copied().map(OsString::from))
    }

    fn source(path: &str, text: &str, marker: Option<&str>) -> Vec<Source> {
        extract(Path::new(path), text)
            .expect("the fixture is valid Python")
            .into_iter()
            .map(|block| Source {
                block,
                suppressed: marker.and_then(parse_marker).unwrap_or_default(),
                limits: Limits::default(),
            })
            .collect()
    }

    // Only a closed pipe is a clean stop; a full disk must stay loud. End-to-end tests cannot
    // produce `ENOSPC`, so the decision is pinned here.
    #[test]
    fn only_a_closed_pipe_is_a_clean_stop() {
        use std::io::ErrorKind;

        for (kind, clean, what) in [
            (ErrorKind::BrokenPipe, true, "a reader that stopped reading"),
            (ErrorKind::StorageFull, false, "a full disk"),
            (ErrorKind::PermissionDenied, false, "a refused redirect"),
            (ErrorKind::Other, false, "an unclassified io failure"),
        ] {
            let error = Error::Output(std::io::Error::new(kind, "measured"));

            assert_eq!(
                reader_stopped_reading(&error),
                clean,
                "{what} ({kind:?}) was judged wrongly"
            );
        }

        assert!(
            !reader_stopped_reading(&Error::Walk {
                path: PathBuf::from("."),
                message: "measured".to_owned(),
            }),
            "an error carrying no io at all was read as a closed pipe"
        );
    }

    #[test]
    fn colour_needs_a_terminal_and_the_absence_of_no_color() {
        for (terminal, no_color, expected) in [
            (true, None, true),
            (true, Some(""), true),
            (true, Some("1"), false),
            (true, Some("0"), false),
            (false, None, false),
            (false, Some("1"), false),
        ] {
            assert_eq!(
                use_colour(terminal, no_color.map(OsStr::new)),
                expected,
                "terminal={terminal}, NO_COLOR={no_color:?}"
            );
        }
    }

    /// A long comment run, as a `(path, source)` pair, sized to fire `TPX001` at the default 100.
    fn long_comment(path: &str, subject: &str) -> (String, String) {
        let line = format!("# {subject} is described here at length and on purpose.\n");
        (path.to_owned(), format!("import os\n{}", line.repeat(20)))
    }

    #[test]
    fn the_grammar_is_the_one_the_help_documents() {
        let expected_paths = vec![PathBuf::from("src"), PathBuf::from("tests")];
        for arguments in [
            vec!["check", "--format", "json", "src", "tests"],
            vec!["check", "src", "--format=json", "tests"],
            vec!["check", "src", "tests", "--format", "json"],
        ] {
            assert_eq!(
                command(&arguments).expect("multiple paths are valid"),
                Invocation::Check {
                    paths: expected_paths.clone(),
                    format: Format::Json,
                }
            );
        }
        assert_eq!(
            command(&["check", "src"]).expect("valid"),
            Invocation::Check {
                paths: vec![PathBuf::from("src")],
                format: Format::Text
            }
        );
        assert_eq!(
            command(&["check", ".", "--format", "json"]).expect("valid"),
            Invocation::Check {
                paths: vec![PathBuf::from(".")],
                format: Format::Json
            }
        );
        assert_eq!(
            command(&["check", "--format=json", "a.py"]).expect("valid"),
            Invocation::Check {
                paths: vec![PathBuf::from("a.py")],
                format: Format::Json
            }
        );
        assert_eq!(command(&["--help"]).expect("valid"), Invocation::Help);
        assert_eq!(
            command(&["check", "--help"]).expect("valid"),
            Invocation::Help
        );
        // `-V`, not `-v`, as in ruff, where `-v` is `--verbose`.
        assert_eq!(command(&["--version"]).expect("valid"), Invocation::Version);
        assert_eq!(command(&["-V"]).expect("valid"), Invocation::Version);
        assert_eq!(command(&["--rules"]).expect("valid"), Invocation::Rules);

        let documented = help();
        for required in [
            "check <path>...",
            "one combined report",
            "one TPX003 input set",
            "same configuration source",
            "only finds duplicates inside that file",
        ] {
            assert!(
                documented.contains(required),
                "--help is missing `{required}`: {documented}"
            );
        }
    }

    // `--format yaml` falling back to text would feed prose to a machine-readable pipeline.
    #[test]
    fn a_malformed_command_line_is_never_a_silent_default() {
        for arguments in [
            vec![],
            vec!["lint", "src"],
            vec!["check"],
            vec!["check", "src", "--format"],
            vec!["check", "src", "--format", "yaml"],
            vec!["check", "src", "--format=yaml"],
            vec!["check", "src", "--format", "json", "--format", "text"],
            vec!["check", "src", "--format=json", "--format=json"],
            vec!["check", "src", "--fix"],
            vec!["--version", "--rules"],
            vec!["--rules", "--version"],
            vec!["-V", "--help"],
            vec!["--rules", "src"],
        ] {
            assert!(
                command(&arguments).is_err(),
                "accepted a malformed command line: {arguments:?}"
            );
        }
    }

    // Blocks arrive in reverse order and both detectors contribute, so dropping the sort in
    // `findings` fails this test.
    #[test]
    fn the_findings_are_ordered_whatever_order_the_blocks_arrive_in() {
        let (zebra, zebra_text) = long_comment("z.py", "the zebra module");
        let (alpha, alpha_text) = long_comment("a.py", "the alpha module");
        let shared = "import os\n# One rationale, written once and copied into a second module verbatim,\n\
                      # which is what makes it a duplicate rather than a coincidence.\n";

        let mut sources = source(&zebra, &zebra_text, None);
        sources.extend(source("m.py", shared, None));
        sources.extend(source(&alpha, &alpha_text, None));
        sources.extend(source("b.py", shared, None));

        let rendered: Vec<String> = findings(sources, &Config::default())
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            rendered
                .iter()
                .map(|line| line.split(':').next().expect("a path"))
                .collect::<Vec<_>>(),
            vec!["a.py", "b.py", "z.py"],
            "got {rendered:#?}"
        );
    }

    // Paired: a never-firing rule passes the marked half, an unread marker the unmarked half.
    #[test]
    fn a_marker_removes_exactly_its_own_finding() {
        let (path, text) = long_comment("api.py", "the retry policy");

        let unmarked = findings(source(&path, &text, None), &Config::default());
        let marked = findings(source(&path, &text, Some("# !TPX001")), &Config::default());
        let wrong_code = findings(source(&path, &text, Some("# !TPX002")), &Config::default());
        let mistyped = findings(source(&path, &text, Some("# !TPX999")), &Config::default());
        let blanket = findings(source(&path, &text, Some("# !TPX*")), &Config::default());
        // The 0.1.0 spelling silences nothing now: a hard replacement, no alias.
        let zero_one_zero = findings(
            source(&path, &text, Some("# tooprolix: noqa TPX001")),
            &Config::default(),
        );

        assert_eq!(unmarked.len(), 1, "the fixture must be able to fire");
        assert_eq!(unmarked[0].code, Rule::CommentVolume);
        assert!(marked.is_empty(), "the marker did not silence its rule");
        assert_eq!(
            wrong_code.len(),
            1,
            "a marker for TPX002 silenced TPX001: {wrong_code:#?}"
        );
        assert_eq!(
            mistyped.len(),
            1,
            "an unknown code silenced a real rule: {mistyped:#?}"
        );
        assert!(
            blanket.is_empty(),
            "the blanket token must silence everything"
        );
        assert_eq!(
            zero_one_zero.len(),
            1,
            "the 0.1.0 marker still silenced a rule — the replacement is hard, with no alias \
             period: {zero_one_zero:#?}"
        );
    }

    // Only the "fewer than two members is not a finding" half: identical blocks cannot tell
    // before- from after-clustering suppression. The next test covers that.
    #[test]
    fn a_cluster_that_falls_below_two_members_disappears_entirely() {
        let shared = "import os\n# One rationale, written once and copied into two more modules verbatim,\n\
                      # which is what makes this a cluster rather than a coincidence.\n";
        let three: Vec<Source> = source("a.py", shared, None)
            .into_iter()
            .chain(source("b.py", shared, None))
            .chain(source("c.py", shared, None))
            .collect();
        let two_marked: Vec<Source> = source("a.py", shared, None)
            .into_iter()
            .chain(source("b.py", shared, Some("# !TPX003")))
            .chain(source("c.py", shared, Some("# !TPX003")))
            .collect();

        let all = findings(three, &Config::default());
        let reduced = findings(two_marked, &Config::default());

        assert_eq!(all.len(), 1);
        assert!(
            all[0].to_string().contains("in 3 places"),
            "{}",
            all[0].to_string()
        );
        assert!(
            reduced.is_empty(),
            "a cluster of one survived: {reduced:#?}"
        );
    }

    // `a.py` and `b.py` are identical; `c.py` differs by one word, so it still clusters at 0.900
    // and is the weakest link. Marking `c.py` must report `a.py ~ b.py` at 1.000, not an edge to
    // the suppressed file.
    #[test]
    fn a_marker_recomputes_the_weakest_edge_over_the_surviving_members() {
        let exact = "import os\n# The retry budget here is deliberately small, and that matters because\n\
                     # the upstream service rate limits us on every fourth call.\n";
        let loose = "import os\n# The retry budget here is deliberately small, and that matters because\n\
                     # the upstream service rate limits us on every fourth request.\n";
        let unmarked: Vec<Source> = source("a.py", exact, None)
            .into_iter()
            .chain(source("b.py", exact, None))
            .chain(source("c.py", loose, None))
            .collect();
        let loose_member_marked: Vec<Source> = source("a.py", exact, None)
            .into_iter()
            .chain(source("b.py", exact, None))
            .chain(source("c.py", loose, Some("# !TPX003")))
            .collect();

        let before = findings(unmarked, &Config::default());
        let after = findings(loose_member_marked, &Config::default());

        // The fixture can show the difference at all.
        assert_eq!(before.len(), 1, "{before:#?}");
        let before_line = before[0].to_string();
        assert!(
            before_line.contains("in 3 places") && before_line.contains("c.py:2-3"),
            "the loose member never joined the cluster, so nothing is being suppressed: \
             {before_line}"
        );
        assert!(
            before_line.contains("~ c.py:2-3, similarity 0.900"),
            "the loose member is not the weakest link, so removing it would change nothing: \
             {before_line}"
        );

        assert_eq!(after.len(), 1, "{after:#?}");
        let after_line = after[0].to_string();
        assert_eq!(
            after_line,
            "a.py:2-3: TPX003 same explanation in 2 places: b.py:2-3 \
             (weakest a.py:2-3 ~ b.py:2-3, similarity 1.000)"
        );
        assert!(
            !after_line.contains("c.py"),
            "the finding names the file the user suppressed: {after_line}"
        );
    }

    #[test]
    fn a_rule_in_ignore_stays_off_and_no_marker_turns_it_back_on() {
        let (path, text) = long_comment("api.py", "the retry policy");
        let ignored = Config {
            ignore: vec![Rule::CommentVolume],
            ..Config::default()
        };

        assert!(findings(source(&path, &text, None), &ignored).is_empty());
        assert!(
            findings(source(&path, &text, Some("# !TPX003")), &ignored).is_empty(),
            "a marker for another rule re-enabled an ignored one"
        );
    }

    #[test]
    fn one_block_can_produce_two_findings_under_two_codes() {
        let line = "# The settlement window is described here at length and on purpose.\n";
        let long_and_shared = format!("import os\n{}", line.repeat(20));

        let sources: Vec<Source> = source("a.py", &long_and_shared, None)
            .into_iter()
            .chain(source("b.py", &long_and_shared, None))
            .collect();

        let found = findings(sources, &Config::default());
        let at_a: Vec<Rule> = found
            .iter()
            .filter(|finding| finding.at.path == "a.py")
            .map(|finding| finding.code)
            .collect();

        assert_eq!(at_a, vec![Rule::CommentVolume, Rule::DuplicateProse]);
    }

    #[test]
    fn the_configured_limit_is_the_last_size_still_allowed() {
        let text = format!("\"\"\"Overview.\n{}\"\"\"\n", "word ".repeat(9));
        let limited = |docstring_max_volume: usize| -> Vec<Source> {
            source("api.py", &text, None)
                .into_iter()
                .map(|source| Source {
                    limits: Limits {
                        docstring_max_volume,
                        ..Limits::default()
                    },
                    ..source
                })
                .collect()
        };

        assert!(
            findings(limited(10), &Config::default()).is_empty(),
            "a block of exactly the limit fired"
        );
        assert_eq!(
            findings(limited(9), &Config::default()).len(),
            1,
            "a block one word over the limit stayed silent"
        );
    }

    #[test]
    fn explicit_paths_prepare_their_shared_configuration_once() {
        let root = std::env::temp_dir().join(format!(
            "tooprolix-shared-preparation-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create fixture");
        std::fs::write(
            root.join("pyproject.toml"),
            "[tool.tooprolix]\nexclude = [\"vendor\"]\n",
        )
        .expect("write config");
        for package in ["one", "two"] {
            std::fs::create_dir_all(root.join(package)).expect("create package");
            std::fs::write(root.join(package).join("pyproject.toml"), "[project]\n")
                .expect("write a config without the table");
        }
        let paths: Vec<_> = ["first.py", "second.py", "one/a.py", "one/b.py", "two/c.py"]
            .into_iter()
            .map(|name| {
                let path = root.join(name);
                std::fs::write(&path, "x = 1\n").expect("write source");
                path
            })
            .collect();
        config::CONFIG_READS.set(0);
        config::MATCHER_BUILDS.set(0);

        let result = prepare_walks(&paths);
        let counts = (config::CONFIG_READS.get(), config::MATCHER_BUILDS.get());
        std::fs::remove_dir_all(&root).expect("remove fixture");

        let (config, walks) = result.expect("the paths share one valid config");
        assert_eq!(config.exclude, ["vendor"]);
        let files: Vec<_> = walks.into_iter().flat_map(|walk| walk.files).collect();
        assert_eq!(files, paths);
        assert_eq!(
            counts,
            (3, 1),
            "each of the three files is read once, and the one table gives one matcher"
        );
    }

    // Workers never parse more than the budget at once, except one file larger than it, alone.
    #[test]
    fn workers_hold_no_more_than_the_parse_budget() {
        let sizes: Vec<usize> = [PARSE_BUDGET / 3; 30]
            .into_iter()
            .chain([PARSE_BUDGET * 2])
            .collect();
        let budget = Budget::default();
        let parsing = AtomicUsize::new(0);
        let (peak, small_peak) = (AtomicUsize::new(0), AtomicUsize::new(0));

        in_parallel(&sizes, |&size| {
            let _held = budget.hold(size);
            let now = parsing.fetch_add(size, Ordering::SeqCst) + size;
            peak.fetch_max(now, Ordering::SeqCst);
            if size < PARSE_BUDGET {
                small_peak.fetch_max(now, Ordering::SeqCst);
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
            parsing.fetch_sub(size, Ordering::SeqCst);
        });

        assert_eq!(
            peak.into_inner(),
            PARSE_BUDGET * 2,
            "the large file ran alone"
        );
        assert!(small_peak.into_inner() <= PARSE_BUDGET);
        assert_eq!(*budget.held.lock().expect("no worker panicked"), 0);
    }

    #[test]
    fn in_parallel_keeps_order_and_panics() {
        let items: Vec<u64> = (0..2_000).collect();
        // Uneven work, so workers finish out of order.
        let squares = in_parallel(&items, |&item| {
            (0..item % 97).fold(item, |carried, _| std::hint::black_box(carried)) * item
        });
        let expected: Vec<u64> = items.iter().map(|item| item * item).collect();
        assert!(squares == expected, "results came back out of input order");

        assert!(in_parallel(&[] as &[u64], |&item| item).is_empty());

        let outcome = std::panic::catch_unwind(|| {
            in_parallel(&items, |&item| {
                assert_ne!(item, 1_234, "deliberate");
                item
            })
        });
        assert!(outcome.is_err(), "a worker's panic was swallowed");
    }

    // Each per-file glob compiles once per run: compiling it per file cost 22% of a 1 763-file run
    // with four entries.
    #[test]
    fn a_run_compiles_each_per_file_glob_once() {
        let root = std::env::temp_dir().join(format!(
            "tooprolix-per-file-compiles-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(root.join("strict")).expect("create fixture");
        std::fs::write(
            root.join("pyproject.toml"),
            "[tool.tooprolix.per-file-comment-max-volume]\n\"strict/\" = 0\n\
             [tool.tooprolix.per-file-docstring-max-volume]\n\"*.py\" = 7\n",
        )
        .expect("write config");
        let files: Vec<_> = ["a.py", "b.py", "strict/c.py"]
            .into_iter()
            .map(|name| {
                let path = root.join(name);
                std::fs::write(&path, "# why\nx = 1\n").expect("write source");
                path
            })
            .collect();
        let config = config::load(&root).expect("valid config");
        config::PER_FILE_BUILDS.set(0);

        let (sources, ..) = read(&files, &config);
        let builds = config::PER_FILE_BUILDS.get();
        std::fs::remove_dir_all(&root).expect("remove fixture");

        let mut limits: Vec<_> = sources
            .iter()
            .map(|source| {
                let name = source.block.path.file_name().expect("a file name");
                (name.to_string_lossy().into_owned(), source.limits)
            })
            .collect();
        limits.sort_by(|left, right| left.0.cmp(&right.0));
        let default = Limits::default().comment_max_volume;
        assert_eq!(
            limits,
            [("a.py", default, 7), ("b.py", default, 7), ("c.py", 0, 7)].map(
                |(name, comment, docstring)| (
                    name.to_owned(),
                    Limits {
                        comment_max_volume: comment,
                        docstring_max_volume: docstring,
                    }
                )
            )
        );
        assert_eq!(builds, 2, "one compile per entry, not per entry and file");
    }

    #[test]
    fn the_walk_finds_python_and_refuses_everything_else() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dup-corpus");

        let (walked, _) =
            python_files(&root, &Override::empty()).expect("the fixture tree is readable");
        assert!(
            walked.excluded.is_empty(),
            "a walk with no `exclude` configured reported that it excluded something: {:?}",
            walked.excluded
        );
        let mut names: Vec<String> = walked
            .files
            .iter()
            .map(|file| {
                file.file_name()
                    .expect("a file has a name")
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();

        assert_eq!(
            names,
            vec![
                "client.py",
                "config.py",
                "legacy.py",
                "poller.py",
                "worker.py"
            ]
        );
        assert!(python_files(&root.join("nope"), &Override::empty()).is_err());
        assert!(
            python_files(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("README.md")
                    .as_path(),
                &Override::empty()
            )
            .is_err(),
            "a non-Python file named directly is not an empty result"
        );
    }
}
