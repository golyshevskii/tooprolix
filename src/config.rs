//! `[tool.tooprolix]` in `pyproject.toml`: eight keys, and every way of getting them wrong.
//!
//! Keys: `docs/rules-and-configuration.md`. No file, or no `[tool.tooprolix]`, means
//! [`Limits::default`]. The file is the nearest `pyproject.toml` at or above the canonicalised
//! checked path, so `cd` cannot change it. An excluded file does not set `complete: false` in
//! [`crate::finding::Report`].
//!
//! | situation | behaviour |
//! |---|---|
//! | `tool` or `tool.tooprolix` not a table, unknown key, unknown `ignore` code | exit 2 |
//! | `exclude` entry empty, `!`-prefixed, with `\`, `..` or a leading `/`, or not a glob | exit 2 |
//! | limit or `per-file-*-max-volume` entry malformed | exit 2 |
//! | `duplicate-min-similarity` not a number in `[0.5, 1.0]` | exit 2 |
//! | limit `0` | every block of that kind is a finding |
//! | several per-file globs match one file | the smallest limit applies |
//! | `ignore` names every code | accepted; [`crate::cli`] warns |
//!
//! Every exit-2 error names the file and the offending key or entry.

use std::collections::{HashMap, hash_map::Entry};
use std::path::{Path, PathBuf};

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use ignore::overrides::{Override, OverrideBuilder};
use thiserror::Error as ThisError;

use crate::detect::duplicate::SIMILARITY_THRESHOLD;
use crate::detect::volume::Limits;
use crate::extract::ProseKind;
use crate::rules::{Rule, shipping_codes};

#[cfg(test)]
thread_local! {
    pub(crate) static CONFIG_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static MATCHER_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static PER_FILE_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The file the configuration is read from: a Python project already has one.
pub const CONFIG_FILE: &str = "pyproject.toml";

/// The table inside [`CONFIG_FILE`], as a path of keys.
const TABLE_PATH: [&str; 2] = ["tool", "tooprolix"];

/// Every key `[tool.tooprolix]` understands; it gates the `match` in [`from_document`].
const KNOWN_KEYS: [&str; 8] = [
    "ignore",
    "exclude",
    "comment-max-volume",
    "docstring-max-volume",
    "per-file-comment-max-volume",
    "per-file-docstring-max-volume",
    "skip-self-contained-trees",
    "duplicate-min-similarity",
];

/// Everything `[tool.tooprolix]` can say.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Config {
    /// The word limits handed to [`crate::detect::volume::volume`].
    pub limits: Limits,
    /// Rules switched off for the whole project, in the order the shipping registry lists them.
    pub ignore: Vec<Rule>,
    /// Gitignore-syntax globs whose matches are never walked, relative to [`Config::source`]'s
    /// own directory, normalised, in file order.
    pub exclude: Vec<String>,
    /// The file these settings came from, or `None` when nothing was found and the defaults apply.
    pub source: Option<PathBuf>,
    /// `per-file-*-max-volume` entries, by glob within each table; read by [`Config::limits_for`].
    pub per_file_limits: Vec<PerFileLimit>,
    /// Whether `TPX003` leaves migrations, and copies that only examples or separate bundles
    /// hold, alone (`crate::trees`).
    pub skip_self_contained_trees: bool,
    /// The Jaccard similarity at or above which `TPX003` joins two blocks, in `[0.5, 1.0]`.
    pub duplicate_min_similarity: f64,
}

/// One `"glob" = words` entry of a `per-file-*-max-volume` table.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PerFileLimit {
    /// Which limit the entry sets: `per-file-comment-…` or `per-file-docstring-…`.
    pub kind: ProseKind,
    /// The glob, normalised exactly as an `exclude` entry is, relative to [`Config::source`]'s
    /// own directory.
    pub glob: String,
    /// The word limit for blocks of [`Self::kind`] in the files the glob matches.
    pub max_volume: usize,
}

impl Default for Config {
    /// The corpus-measured limits, nothing ignored, nothing excluded, no file, trees skipped.
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            ignore: Vec::new(),
            exclude: Vec::new(),
            source: None,
            per_file_limits: Vec::new(),
            skip_self_contained_trees: true,
            duplicate_min_similarity: SIMILARITY_THRESHOLD,
        }
    }
}

impl Config {
    /// Whether `rule` is switched off for the whole project.
    #[must_use]
    pub fn ignores(&self, rule: Rule) -> bool {
        self.ignore.contains(&rule)
    }

    /// Whether every shipping rule is switched off, so the run cannot produce a finding.
    ///
    /// [`crate::cli`] warns about it: such an exit 0 was not earned.
    #[must_use]
    pub fn ignores_everything(&self) -> bool {
        Rule::ALL.iter().all(|rule| self.ignores(*rule))
    }

    /// The limits that apply to `file`: each kind takes the smallest matching
    /// `per-file-*-max-volume` entry, lower or higher than the global limit.
    ///
    /// Smallest, not last, so table order cannot lift a ban. Globs match like `exclude`.
    ///
    /// Compiles every glob on each call; a run compiles them once through `PerFileLimits`.
    #[must_use]
    pub fn limits_for(&self, file: &Path) -> Limits {
        PerFileLimits::new(self).limits_for(file)
    }
}

/// [`Config::limits_for`] with the per-file globs compiled once, for a run over many files.
pub(crate) struct PerFileLimits {
    limits: Limits,
    /// The configuration file's directory, which the globs are relative to.
    base: Option<PathBuf>,
    /// Every entry whose glob compiled.
    entries: Vec<(ProseKind, usize, Gitignore)>,
}

impl PerFileLimits {
    pub(crate) fn new(config: &Config) -> Self {
        let base = config.source.as_deref().and_then(Path::parent);
        let entries = base.map_or_else(Vec::new, |base| {
            config
                .per_file_limits
                .iter()
                .filter_map(|entry| {
                    let builder = per_file_matcher(base, &entry.glob).ok()?;
                    Some((entry.kind, entry.max_volume, builder.build().ok()?))
                })
                .collect()
        });
        Self {
            limits: config.limits,
            base: base.map(Path::to_path_buf),
            entries,
        }
    }

    /// See [`Config::limits_for`].
    pub(crate) fn limits_for(&self, file: &Path) -> Limits {
        let mut limits = self.limits;
        let Some(base) = self.base.as_deref().filter(|_| !self.entries.is_empty()) else {
            return limits;
        };
        let Ok(file) = std::fs::canonicalize(file) else {
            return limits;
        };
        // `matched_path_or_any_parents` panics on a path outside its root.
        if !file.starts_with(base) {
            return limits;
        }
        let smallest = |kind: ProseKind| {
            self.entries
                .iter()
                .filter(|(entry_kind, _, matcher)| {
                    *entry_kind == kind
                        && matcher
                            .matched_path_or_any_parents(&file, false)
                            .is_ignore()
                })
                .map(|&(_, max_volume, _)| max_volume)
                .min()
        };
        if let Some(limit) = smallest(ProseKind::Comment) {
            limits.comment_max_volume = limit;
        }
        if let Some(limit) = smallest(ProseKind::Docstring) {
            limits.docstring_max_volume = limit;
        }
        limits
    }
}

/// An immutable configuration snapshot and the matcher validated with it.
#[derive(Debug)]
pub(crate) struct Prepared {
    pub(crate) config: Config,
    pub(crate) excluded: Override,
}

impl Prepared {
    fn new(config: Config) -> Result<Self, Error> {
        let excluded = exclude_matcher(&config)?;
        Ok(Self { config, excluded })
    }
}

/// One invocation's snapshots, keyed by discovered path rather than effective source.
#[derive(Default)]
pub(crate) struct Loader {
    prepared: HashMap<Option<PathBuf>, Prepared>,
}

impl Loader {
    pub(crate) fn load(&mut self, target: &Path) -> Result<&Prepared, Error> {
        match self.prepared.entry(discover(target)) {
            Entry::Occupied(entry) => Ok(entry.into_mut()),
            Entry::Vacant(entry) => {
                let prepared = prepare(entry.key().clone())?;
                Ok(entry.insert(prepared))
            }
        }
    }
}

/// Everything that can go wrong reading a configuration file.
///
/// Every variant names the file, which may be far above the checked path.
#[derive(Debug, ThisError)]
#[non_exhaustive]
pub enum Error {
    /// The file was found but could not be read.
    #[error("could not read {}: {source}", path.display())]
    Read {
        /// The file that could not be read.
        path: PathBuf,
        /// The underlying failure.
        source: std::io::Error,
    },

    /// The file is not valid TOML.
    #[error("could not parse {}: {message}", path.display())]
    Parse {
        /// The file that could not be parsed.
        path: PathBuf,
        /// The parser's own complaint.
        message: String,
    },

    /// `[tool.tooprolix]` holds a key this version does not know.
    #[error(
        "unknown key `{key}` in [tool.tooprolix] of {} (known keys: {known})",
        path.display()
    )]
    UnknownKey {
        /// The file the key was found in.
        path: PathBuf,
        /// The key nobody answers to.
        key: String,
        /// The keys that are understood, comma separated.
        known: String,
    },

    /// A value has the wrong type or an impossible value.
    #[error("`{key}` in [tool.tooprolix] of {}: {problem}", path.display())]
    BadValue {
        /// The file the value was found in.
        path: PathBuf,
        /// The key whose value is wrong.
        key: String,
        /// What is wrong with it.
        problem: String,
    },

    /// `ignore` names a code no rule answers to.
    #[error(
        "`ignore` in [tool.tooprolix] of {} names `{code}`, which is not a tooprolix rule \
         (shipping rules: {known})",
        path.display()
    )]
    UnknownCode {
        /// The file the code was found in.
        path: PathBuf,
        /// The code nobody answers to.
        code: String,
        /// The codes that do exist, comma separated.
        known: String,
    },
}

/// Loads the configuration that applies to `target`, or the defaults if there is none.
///
/// A `target` that cannot be canonicalised gets the defaults: a missing target is
/// [`crate::cli`]'s error, not a configuration one.
///
/// # Errors
///
/// Every variant of [`Error`]: a configuration file that exists and is wrong is fatal.
pub fn load(target: &Path) -> Result<Config, Error> {
    prepare(discover(target)).map(|prepared| prepared.config)
}

fn prepare(path: Option<PathBuf>) -> Result<Prepared, Error> {
    let Some(path) = path else {
        return Prepared::new(Config::default());
    };

    #[cfg(test)]
    CONFIG_READS.set(CONFIG_READS.get() + 1);
    let text = std::fs::read_to_string(&path).map_err(|source| Error::Read {
        path: path.clone(),
        source,
    })?;
    // `to_string()`, not `message()`: only `Display` includes the line, column and snippet.
    let document: toml::Table = text
        .parse()
        .map_err(|error: toml::de::Error| Error::Parse {
            path: path.clone(),
            message: error.to_string(),
        })?;

    from_document(&document, path)
}

/// The nearest [`CONFIG_FILE`] at or above `target`, canonicalising first; `None` if `target`
/// does not resolve.
fn discover(target: &Path) -> Option<PathBuf> {
    let resolved = std::fs::canonicalize(target).ok()?;
    // A file's configuration is its directory's configuration; a directory is its own.
    let mut directory: &Path = if resolved.is_dir() {
        &resolved
    } else {
        resolved.parent()?
    };

    loop {
        let candidate = directory.join(CONFIG_FILE);
        if candidate.is_file() {
            return Some(candidate);
        }
        directory = directory.parent()?;
    }
}

/// Reads `[tool.tooprolix]` out of an already-parsed document.
fn from_document(document: &toml::Table, path: PathBuf) -> Result<Prepared, Error> {
    let mut config = Config {
        source: Some(path.clone()),
        ..Config::default()
    };

    // A wrong type is fatal, not "absent": treating it as absent silently dropped `ignore`.
    let mut table = document;
    for key in TABLE_PATH {
        match table.get(key) {
            Some(value) => {
                table = value.as_table().ok_or_else(|| Error::BadValue {
                    path: path.clone(),
                    key: key.to_owned(),
                    problem: format!("expected a table, found {}", value.type_str()),
                })?;
            }
            // No `[tool]`, or no `[tool.tooprolix]` inside it: the defaults, and no complaint.
            None => {
                return Prepared::new(Config {
                    source: None,
                    ..config
                });
            }
        }
    }

    for (key, value) in table {
        // `KNOWN_KEYS` gates the dispatch, so an arm missing from it is rejected; a listed key
        // with no arm hits the same error (`every_advertised_key_is_actually_accepted`).
        if !KNOWN_KEYS.contains(&key.as_str()) {
            return Err(Error::UnknownKey {
                path,
                key: key.clone(),
                known: KNOWN_KEYS.join(", "),
            });
        }
        match key.as_str() {
            "ignore" => config.ignore = read_ignore(value, &path)?,
            "exclude" => config.exclude = read_exclude(value, &path)?,
            "comment-max-volume" => {
                config.limits.comment_max_volume = read_limit(value, key, &path)?;
            }
            "docstring-max-volume" => {
                config.limits.docstring_max_volume = read_limit(value, key, &path)?;
            }
            "per-file-comment-max-volume" => {
                let entries = read_per_file(value, key, ProseKind::Comment, &path)?;
                config.per_file_limits.extend(entries);
            }
            "per-file-docstring-max-volume" => {
                let entries = read_per_file(value, key, ProseKind::Docstring, &path)?;
                config.per_file_limits.extend(entries);
            }
            "skip-self-contained-trees" => {
                config.skip_self_contained_trees =
                    value.as_bool().ok_or_else(|| Error::BadValue {
                        path: path.clone(),
                        key: key.clone(),
                        problem: format!("expected true or false, found {}", value.type_str()),
                    })?;
            }
            "duplicate-min-similarity" => {
                config.duplicate_min_similarity = read_similarity(value, key, &path)?;
            }
            _ => {
                return Err(Error::UnknownKey {
                    path,
                    key: key.clone(),
                    known: KNOWN_KEYS.join(", "),
                });
            }
        }
    }

    // Validate before comparing sources so a malformed configuration keeps its diagnostic.
    Prepared::new(config)
}

/// Reads `ignore`, deduplicated in registry order so equal files give equal [`Config`]s.
fn read_ignore(value: &toml::Value, path: &Path) -> Result<Vec<Rule>, Error> {
    let entries = value.as_array().ok_or_else(|| Error::BadValue {
        path: path.to_path_buf(),
        key: "ignore".to_owned(),
        problem: format!(
            "expected an array of rule codes, found {}",
            value.type_str()
        ),
    })?;

    let mut ignored = Vec::new();
    for entry in entries {
        let code = entry.as_str().ok_or_else(|| Error::BadValue {
            path: path.to_path_buf(),
            key: "ignore".to_owned(),
            problem: format!("expected a rule code string, found {}", entry.type_str()),
        })?;
        let rule = Rule::from_code(code).ok_or_else(|| Error::UnknownCode {
            path: path.to_path_buf(),
            code: code.to_owned(),
            known: shipping_codes(),
        })?;
        ignored.push(rule);
    }

    ignored.sort_unstable();
    ignored.dedup();
    Ok(ignored)
}

/// Reads `exclude`, normalised, in file order: gitignore globs are last-match-wins.
///
/// [`exclude_matcher`] spells each entry `!{entry}` because [`OverrideBuilder`] is a whitelist, so
/// some inputs that compile would silently exclude everything or nothing. Refused:
///
/// * empty or blank: the bare `!` excludes the whole tree;
/// * a leading `!` after trimming and normalising: it excludes nothing;
/// * a `\`: the matcher reads it as an escape, so `vendor\**` matches nothing;
/// * anything [`normalise_glob`] refuses, and anything that does not compile.
///
/// Entries are trimmed, so a path that begins or ends with a space cannot be excluded. An entry
/// naming an absent path is accepted silently: shared configs name paths some repos lack.
///
/// Known gaps: NFD and NFC names do not match (fails loud), and `vendor/**` with
/// `tooprolix check vendor` gives an empty walk, as in ruff.
fn read_exclude(value: &toml::Value, path: &Path) -> Result<Vec<String>, Error> {
    let entries = value.as_array().ok_or_else(|| Error::BadValue {
        path: path.to_path_buf(),
        key: "exclude".to_owned(),
        problem: format!("expected an array of globs, found {}", value.type_str()),
    })?;

    let mut excluded = Vec::with_capacity(entries.len());
    for entry in entries {
        let raw = entry.as_str().ok_or_else(|| Error::BadValue {
            path: path.to_path_buf(),
            key: "exclude".to_owned(),
            problem: format!("expected a glob string, found {}", entry.type_str()),
        })?;

        // Normalise first, then judge the normalised form: a `./` hop would otherwise smuggle
        // `!vendor` past the guards.
        let glob = raw.trim();

        if glob.is_empty() {
            return Err(Error::BadValue {
                path: path.to_path_buf(),
                key: "exclude".to_owned(),
                problem: "an empty glob would exclude the whole tree; remove the entry instead"
                    .to_owned(),
            });
        }
        let normalised = normalise_glob(glob).map_err(|problem| Error::BadValue {
            path: path.to_path_buf(),
            key: "exclude".to_owned(),
            problem: format!("`{raw}` {problem}"),
        })?;
        // Look past the anchor `normalise_glob` may prepend.
        if normalised.trim_start_matches('/').starts_with('!') {
            return Err(Error::BadValue {
                path: path.to_path_buf(),
                key: "exclude".to_owned(),
                problem: format!(
                    "`{raw}` starts with `!`, which would negate the exclusion into a no-op; \
                     `exclude` entries are exclusions already, and re-inclusion is not supported"
                ),
            });
        }
        // The matcher reads `\` as an escape, so `vendor\**` matches nothing. Refused, not
        // rewritten: a backslash is a legal POSIX filename character.
        if normalised.contains('\\') {
            return Err(Error::BadValue {
                path: path.to_path_buf(),
                key: "exclude".to_owned(),
                problem: format!(
                    "`{raw}` contains a backslash, which is not a path separator here: globs are \
                     matched with `/` on every platform, and `\\` is read as an escape, so this \
                     entry would silently exclude nothing. Write `/` instead. (This also refuses \
                     `\\!name`, the escape for a file literally called `!name`; name it with a \
                     glob that does not lead with the escape.)"
                ),
            });
        }
        // Compile here so the error quotes `raw`, not the normalised form.
        OverrideBuilder::new(".")
            .add(&format!("!{normalised}"))
            .map_err(|error| Error::BadValue {
                path: path.to_path_buf(),
                key: "exclude".to_owned(),
                problem: format!("`{raw}` is not a valid glob: {error}"),
            })?;
        excluded.push(normalised);
    }

    Ok(excluded)
}

/// Turns an `exclude` entry into the one glob that says what it means, or refuses it.
///
/// Separator noise collapses (`.//x`, `x/./y`, `x//y`). Measured against ruff 0.16.0:
///
/// * `x` matches at any depth.
/// * `x/` and `./x` mean the entry beside the configuration file and get a leading `/`, which is
///   how gitignore anchors; a trailing `/` stays, meaning directory only.
/// * `/x` is refused: ruff reads `/vendor` as nothing and `/*.py` as everything.
/// * `..` is refused: it leaves the tree and matches nothing.
/// * An entry that normalises to nothing (`.`, `./`, `/`) is refused: it would exclude
///   everything.
fn normalise_glob(glob: &str) -> Result<String, String> {
    // Anchoring is decided here, on the raw spelling.
    let mut leading_dot_hop = false;
    let mut segments = Vec::new();
    for segment in glob.split('/') {
        match segment {
            // A separator run or a `.` hop: no path component, so nothing to keep.
            "" => {}
            "." => leading_dot_hop |= segments.is_empty(),
            ".." => {
                return Err(
                    "escapes the directory of the configuration file with `..`, so no path this walk can reach will ever match it".to_owned(),
                );
            }
            component => segments.push(component),
        }
    }

    if segments.is_empty() {
        return Err("names no path at all; an empty glob would exclude the whole tree".to_owned());
    }
    if glob.starts_with('/') {
        // The user's own entry minus the slash: a trailing `/` must survive, or `./x` would also
        // exclude a file named `x`.
        let suggestion = glob.trim_start_matches('/').trim_start_matches("./");
        // Suggest a fix only if the later `!` and `\` guards in `read_exclude` would accept it.
        // ponytail: those two are all the later guards; add any new one here.
        let advice = if suggestion.starts_with('!') || suggestion.contains('\\') {
            "remove it".to_owned()
        } else {
            format!("write `./{suggestion}` instead")
        };
        return Err(format!(
            "is anchored with a leading `/`, which this tool does not accept because ruff's own \
             reading of it depends on the shape; {advice}"
        ));
    }

    let mut normalised = String::with_capacity(glob.len() + 1);
    if leading_dot_hop || glob.ends_with('/') {
        normalised.push('/');
    }
    normalised.push_str(&segments.join("/"));
    if glob.ends_with('/') {
        normalised.push('/');
    }
    Ok(normalised)
}

/// The walk filter for [`Config::exclude`], based at the configuration file's directory so an
/// entry means the same from any working directory.
///
/// Only the one file [`discover`] finds applies; a `pyproject.toml` below the walk root is never
/// read. Empty ([`Override::is_empty`]) when nothing is excluded.
///
/// # Errors
///
/// [`Error::BadValue`], naming the entry and the file, for a glob the walker cannot compile.
pub(crate) fn exclude_matcher(config: &Config) -> Result<Override, Error> {
    if config.exclude.is_empty() {
        return Ok(Override::empty());
    }
    // A non-empty `exclude` came from a file; the fallback avoids a panic.
    let source = config.source.as_deref().unwrap_or(Path::new(CONFIG_FILE));
    let base = source.parent().unwrap_or(Path::new("."));

    let mut builder = OverrideBuilder::new(base);
    for glob in &config.exclude {
        // `OverrideBuilder` is a whitelist: bare `vendor` would mean "walk only vendor".
        // `!vendor` excludes it and leaves other paths to the `.gitignore` layer.
        builder
            .add(&format!("!{glob}"))
            .map_err(|error| Error::BadValue {
                path: source.to_path_buf(),
                key: "exclude".to_owned(),
                problem: format!("`{glob}` is not a valid glob: {error}"),
            })?;
    }

    #[cfg(test)]
    MATCHER_BUILDS.set(MATCHER_BUILDS.get() + 1);
    builder.build().map_err(|error| Error::BadValue {
        path: source.to_path_buf(),
        key: "exclude".to_owned(),
        problem: error.to_string(),
    })
}

/// A matcher builder that reads globs the way `exclude`'s [`OverrideBuilder`] does: an unclosed
/// `[` is an error, where plain gitignore would read `a[` as a literal name that matches nothing.
fn per_file_matcher(base: &Path, glob: &str) -> Result<GitignoreBuilder, ignore::Error> {
    #[cfg(test)]
    PER_FILE_BUILDS.set(PER_FILE_BUILDS.get() + 1);
    let mut builder = GitignoreBuilder::new(base);
    builder.allow_unclosed_class(false);
    // A TOML key starting with # names a path. Gitignore would discard it as a comment.
    if glob.starts_with('#') {
        builder.add_line(None, &format!(r"\{glob}"))?;
    } else {
        builder.add_line(None, glob)?;
    }
    Ok(builder)
}

/// Reads one `per-file-*-max-volume` table: `"glob" = words`, sorted by glob as the TOML table is.
///
/// Globs go through [`normalise_glob`] like `exclude`, with the same `!` and `\` guards: such a
/// glob would match no file.
fn read_per_file(
    value: &toml::Value,
    key: &str,
    kind: ProseKind,
    path: &Path,
) -> Result<Vec<PerFileLimit>, Error> {
    let bad = |problem: String| Error::BadValue {
        path: path.to_path_buf(),
        key: key.to_owned(),
        problem,
    };
    let table = value.as_table().ok_or_else(|| {
        bad(format!(
            "expected a table of `\"glob\" = words`, found {}",
            value.type_str()
        ))
    })?;

    let mut entries = Vec::with_capacity(table.len());
    for (raw, limit) in table {
        let glob =
            normalise_glob(raw.trim()).map_err(|problem| bad(format!("`{raw}` {problem}")))?;
        if glob.trim_start_matches('/').starts_with('!') || glob.contains('\\') {
            return Err(bad(format!(
                "`{raw}` starts with `!` or contains a backslash, so it would match no file; \
                 write a plain glob with `/` separators"
            )));
        }
        per_file_matcher(Path::new("."), &glob)
            .map_err(|error| bad(format!("`{raw}` is not a valid glob: {error}")))?;
        entries.push(PerFileLimit {
            kind,
            glob,
            max_volume: read_limit(limit, key, path)?,
        });
    }
    Ok(entries)
}

/// Reads one of the two `*-max-volume` keys, **in words**.
///
/// `0` is valid. Negative and non-integer values are errors, never a silent default.
fn read_limit(value: &toml::Value, key: &str, path: &Path) -> Result<usize, Error> {
    let number = value.as_integer().ok_or_else(|| Error::BadValue {
        path: path.to_path_buf(),
        key: key.to_owned(),
        problem: format!(
            "expected a whole number of words, found {}",
            value.type_str()
        ),
    })?;

    usize::try_from(number).map_err(|_| Error::BadValue {
        path: path.to_path_buf(),
        key: key.to_owned(),
        problem: format!("expected a whole number of words, found {number}"),
    })
}

/// Reads `duplicate-min-similarity`: a float or a whole `1`, in `[0.5, 1.0]`.
///
/// Below 0.5 the candidate prefixes keep growing and speed is unmeasured; NaN fails the range.
#[allow(
    clippy::cast_precision_loss,
    reason = "only a whole 1 passes the range check"
)]
fn read_similarity(value: &toml::Value, key: &str, path: &Path) -> Result<f64, Error> {
    let bad = |problem: String| Error::BadValue {
        path: path.to_path_buf(),
        key: key.to_owned(),
        problem,
    };
    let number = match value {
        toml::Value::Float(number) => *number,
        toml::Value::Integer(number) => *number as f64,
        other => {
            return Err(bad(format!(
                "expected a number from 0.5 to 1.0, found {}",
                other.type_str()
            )));
        }
    };
    if (0.5..=1.0).contains(&number) {
        Ok(number)
    } else {
        Err(bad(format!(
            "expected a number from 0.5 to 1.0, found {number}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::volume::{DEFAULT_COMMENT_MAX_VOLUME, DEFAULT_DOCSTRING_MAX_VOLUME};

    fn parse(toml_text: &str) -> Result<Config, Error> {
        let document: toml::Table = toml_text.parse().expect("the fixture is valid TOML");
        from_document(&document, PathBuf::from("pyproject.toml")).map(|prepared| prepared.config)
    }

    #[test]
    fn invocation_snapshots_do_not_cache_public_loads_or_later_invocations() {
        let root =
            std::env::temp_dir().join(format!("tooprolix-config-snapshot-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("create fixture");
        let target = root.join("source.py");
        let file = root.join(CONFIG_FILE);
        std::fs::write(&target, "x = 1\n").expect("write source");
        std::fs::write(&file, "[tool.tooprolix]\nexclude = [\"vendor\"]\n")
            .expect("write valid config");
        let mut invocation = Loader::default();
        let initial = invocation
            .load(&target)
            .expect("valid config")
            .config
            .clone();

        std::fs::write(&file, "[tool.tooprolix]\nexclude = [\"[\"]\n")
            .expect("replace with an invalid glob");
        let snapshot = invocation
            .load(&target)
            .expect("reuse snapshot")
            .config
            .clone();
        let public_result = load(&target);
        let next_invocation_result = Loader::default()
            .load(&target)
            .map(|entry| entry.config.clone());
        std::fs::remove_dir_all(&root).expect("remove fixture");

        assert_eq!(snapshot, initial);
        assert_eq!(snapshot.exclude, ["vendor"]);
        for result in [public_result, next_invocation_result] {
            assert!(
                matches!(result, Err(Error::BadValue { key, .. }) if key == "exclude"),
                "a fresh load must validate the current glob"
            );
        }
    }

    #[test]
    fn a_project_with_no_table_gets_the_measured_defaults() {
        for text in [
            "",
            "[project]\nname = \"x\"\n",
            "[tool.ruff]\nline-length = 120\n",
        ] {
            let config = parse(text).expect("no table is not an error");

            assert_eq!(config.limits, Limits::default());
            assert_eq!(config.limits.comment_max_volume, DEFAULT_COMMENT_MAX_VOLUME);
            assert_eq!(
                config.limits.docstring_max_volume,
                DEFAULT_DOCSTRING_MAX_VOLUME
            );
            assert!(config.ignore.is_empty());
            assert!(config.skip_self_contained_trees);
            assert!((config.duplicate_min_similarity - SIMILARITY_THRESHOLD).abs() < f64::EPSILON);
            assert_eq!(config.source, None, "no table means no configuration file");
        }
    }

    #[test]
    fn a_table_of_the_wrong_type_is_an_error_and_not_a_silent_default() {
        for (text, what) in [
            (
                "[tool]\ntooprolix = \"disabled\"\n",
                "a string where the table goes",
            ),
            ("[tool]\ntooprolix = []\n", "an array where the table goes"),
            ("tool = \"everything\"\n", "a string where [tool] goes"),
            ("tool = 3\n", "a number where [tool] goes"),
        ] {
            let Err(error) = parse(text) else {
                panic!("{what} was read as no configuration at all");
            };
            let rendered = error.to_string();

            assert!(
                rendered.contains("tooprolix") || rendered.contains("tool"),
                "{what}: the message names neither key: {rendered}"
            );
            assert!(
                rendered.contains("pyproject.toml"),
                "{what}: the message does not name the file: {rendered}"
            );
        }
    }

    /// The two limits differ from each other and from the defaults, so a swap is visible.
    #[test]
    fn each_key_reaches_its_own_field() {
        let config = parse(
            "[tool.tooprolix]\n\
             ignore = [\"TPX003\"]\n\
             comment-max-volume = 40\n\
             docstring-max-volume = 90\n\
             duplicate-min-similarity = 0.9\n\
             skip-self-contained-trees = false\n",
        )
        .expect("the fixture is a valid configuration");

        assert!(!config.skip_self_contained_trees);
        assert!((config.duplicate_min_similarity - 0.9).abs() < f64::EPSILON);

        assert_eq!(config.limits.comment_max_volume, 40);
        assert_eq!(config.limits.docstring_max_volume, 90);
        assert_eq!(config.ignore, vec![Rule::DuplicateProse]);
        assert!(config.ignores(Rule::DuplicateProse));
        assert!(!config.ignores(Rule::CommentVolume));
        assert!(!config.ignores_everything());
    }

    #[test]
    fn ignoring_every_code_is_legal_and_detectable() {
        let config = parse("[tool.tooprolix]\nignore = [\"TPX001\", \"TPX002\", \"TPX003\"]\n")
            .expect("ignoring everything is a legal configuration");

        assert!(config.ignores_everything());
        for rule in Rule::ALL {
            assert!(config.ignores(rule));
        }
    }

    #[test]
    fn a_zero_limit_is_accepted_and_means_no_words_are_allowed() {
        let config = parse("[tool.tooprolix]\ncomment-max-volume = 0\n").expect("zero is legal");

        assert_eq!(config.limits.comment_max_volume, 0);
        assert!(
            !config.ignores(Rule::CommentVolume),
            "zero must not be a back door to disabling the rule"
        );
    }

    /// Both ends of the measured range are legal, and so is a whole `1`.
    #[test]
    fn a_similarity_inside_the_range_is_accepted_including_a_whole_one() {
        for (value, expected) in [("0.5", 0.5), ("1.0", 1.0), ("1", 1.0), ("0.8", 0.8)] {
            let config = parse(&format!(
                "[tool.tooprolix]\nduplicate-min-similarity = {value}\n"
            ))
            .unwrap_or_else(|error| panic!("{value} was rejected: {error}"));

            assert!(
                (config.duplicate_min_similarity - expected).abs() < f64::EPSILON,
                "{value} read as {}",
                config.duplicate_min_similarity
            );
        }
    }

    /// Below 0.5 is unmeasured for speed; above 1.0 and NaN can never match.
    #[test]
    fn a_similarity_outside_the_range_is_an_error_that_names_the_key() {
        for value in [
            "0.49", "1.01", "0", "2", "-0.75", "nan", "inf", "\"0.8\"", "true",
        ] {
            let error = parse(&format!(
                "[tool.tooprolix]\nduplicate-min-similarity = {value}\n"
            ))
            .expect_err(&format!("{value} was accepted"));
            let rendered = error.to_string();

            assert!(
                matches!(&error, Error::BadValue { key, .. } if key == "duplicate-min-similarity"),
                "{value}: {rendered}"
            );
            assert!(
                rendered.contains("duplicate-min-similarity")
                    && rendered.contains("pyproject.toml"),
                "{value}: the message names neither the key nor the file: {rendered}"
            );
        }
    }

    /// Every key in [`KNOWN_KEYS`] is accepted by the `match` in [`from_document`].
    #[test]
    fn every_advertised_key_is_actually_accepted() {
        for key in KNOWN_KEYS {
            // A value of the right type for each, so only the KEY is under test here.
            let value = match key {
                "ignore" => "[\"TPX003\"]",
                "exclude" => "[\"vendor\"]",
                "per-file-comment-max-volume" | "per-file-docstring-max-volume" => {
                    "{ \"vendor\" = 0 }"
                }
                "skip-self-contained-trees" => "false",
                "duplicate-min-similarity" => "0.9",
                _ => "10",
            };

            let result = parse(&format!("[tool.tooprolix]\n{key} = {value}\n"));

            assert!(
                result.is_ok(),
                "`{key}` is advertised as a known key and then rejected: {:?}",
                result.err().map(|error| error.to_string())
            );
        }
    }

    /// Order matters: gitignore globs are last-match-wins.
    #[test]
    fn exclude_is_read_in_file_order_and_touches_no_other_field() {
        let config = parse(
            "[tool.tooprolix]\nexclude = [\"vendor\", \"tests/fixtures\", \"*.generated.py\"]\n",
        )
        .expect("the fixture is a valid configuration");

        assert_eq!(
            config.exclude,
            vec!["vendor", "tests/fixtures", "*.generated.py"]
        );
        // Stored trimmed.
        assert_eq!(
            parse("[tool.tooprolix]\nexclude = [\"  vendor  \"]\n")
                .expect("padding is not an error")
                .exclude,
            vec!["vendor"]
        );
        assert_eq!(config.limits, Limits::default());
        assert!(config.ignore.is_empty());
        assert!(
            !config.ignores_everything(),
            "excluding paths must not read as disabling rules"
        );
    }

    /// Expected strings are spelled out, so a normaliser mangling every case alike cannot pass.
    #[test]
    fn normalisation_collapses_redundant_separators_and_anchors_the_root_only_spellings() {
        for (written, expected) in [
            // A bare name, at any depth, and unchanged.
            ("broken", "broken"),
            ("crates/*/resources", "crates/*/resources"),
            ("a/./b", "a/b"),
            ("a//b", "a/b"),
            // A `./` hop means the root one, however many separators it is written with.
            ("./broken", "/broken"),
            (".//broken", "/broken"),
            ("././broken", "/broken"),
            // A trailing `/` means the root one AND directory-only, so both slashes survive.
            ("broken/", "/broken/"),
            ("./broken/", "/broken/"),
        ] {
            let config = parse(&format!("[tool.tooprolix]\nexclude = [\"{written}\"]\n"))
                .unwrap_or_else(|error| panic!("`{written}` was rejected: {error}"));

            assert_eq!(
                config.exclude,
                vec![expected.to_owned()],
                "`{written}` did not normalise to `{expected}`"
            );
        }
    }

    /// Entries that compile but would silently exclude everything or nothing.
    #[test]
    fn an_exclude_entry_that_would_silently_do_the_wrong_thing_is_refused() {
        for (text, expected, what) in [
            (
                "[tool.tooprolix]\nexclude = [\"\"]\n",
                "empty",
                "an empty glob, which excludes everything",
            ),
            (
                "[tool.tooprolix]\nexclude = [\"   \"]\n",
                "empty",
                "a blank glob, which excludes everything",
            ),
            (
                "[tool.tooprolix]\nexclude = [\"!vendor\"]\n",
                "!",
                "a negated glob, which excludes nothing",
            ),
            // Behind leading whitespace.
            (
                "[tool.tooprolix]\nexclude = [\" !vendor\"]\n",
                "!",
                "a negated glob behind a leading space",
            ),
            (
                "[tool.tooprolix]\nexclude = [\"\\t!vendor\"]\n",
                "!",
                "a negated glob behind a tab",
            ),
            // Behind a `./` hop, which normalisation strips.
            (
                "[tool.tooprolix]\nexclude = [\"./!vendor\"]\n",
                "!",
                "a negated glob behind a `./` hop",
            ),
            (
                "[tool.tooprolix]\nexclude = [\".//!vendor\"]\n",
                "!",
                "a negated glob behind a separator run",
            ),
            // A backslash is a matcher escape. Literal TOML strings: a basic string rejects `\*`.
            (
                "[tool.tooprolix]\nexclude = ['vendor\\**']\n",
                "backslash",
                "a Windows-shaped separator, which the matcher reads as an escape",
            ),
            (
                "[tool.tooprolix]\nexclude = ['\\!vendor']\n",
                "backslash",
                "an escaped `!`, refused with the rest of the backslash class",
            ),
            (
                "[tool.tooprolix]\nexclude = [\"a[\"]\n",
                "a[",
                "a glob that does not compile",
            ),
            // Messages echo the entry as written, not the normalised `/a[`.
            (
                "[tool.tooprolix]\nexclude = [\"./a[\"]\n",
                "./a[",
                "a malformed glob behind a `./` hop, echoed as written",
            ),
            (
                "[tool.tooprolix]\nexclude = \"vendor\"\n",
                "string",
                "a bare string instead of an array",
            ),
            (
                "[tool.tooprolix]\nexclude = [3]\n",
                "integer",
                "a non-string entry",
            ),
        ] {
            let error = parse(text).expect_err(&format!("{what} was accepted"));
            let rendered = error.to_string();

            assert!(
                rendered.contains(expected),
                "{what}: the message does not name `{expected}`: {rendered}"
            );
            assert!(
                rendered.contains("exclude") && rendered.contains("pyproject.toml"),
                "{what}: the message names neither the key nor the file: {rendered}"
            );
        }
    }

    /// Every malformed setting is fatal and names itself, never a silent default.
    #[test]
    fn every_malformed_setting_is_an_error_that_names_itself() {
        let cases = [
            (
                "[tool.tooprolix]\nignore-me = [\"TPX001\"]\n",
                "ignore-me",
                "an unknown key",
            ),
            (
                "[tool.tooprolix]\nignore = [\"TPX999\"]\n",
                "TPX999",
                "an unknown code",
            ),
            (
                "[tool.tooprolix]\nignore = [\"TPX004\"]\n",
                "TPX004",
                "a non-existent code",
            ),
            (
                "[tool.tooprolix]\ndocstring-max-volume = -1\n",
                "-1",
                "a negative limit",
            ),
            (
                "[tool.tooprolix]\ndocstring-max-volume = \"200\"\n",
                "string",
                "a quoted limit",
            ),
            (
                "[tool.tooprolix]\ndocstring-max-volume = 1.5\n",
                "float",
                "a fractional limit",
            ),
            (
                "[tool.tooprolix]\nignore = \"TPX001\"\n",
                "string",
                "a bare string ignore",
            ),
            (
                "[tool.tooprolix]\nskip-self-contained-trees = \"no\"\n",
                "found string",
                "a quoted switch",
            ),
            (
                "[tool.tooprolix]\nignore = [1]\n",
                "integer",
                "a non-string code",
            ),
            (
                "[tool.tooprolix]\nper-file-comment-max-volume = 0\n",
                "integer",
                "a per-file key that is not a table",
            ),
            (
                "[tool.tooprolix.per-file-comment-max-volume]\n\"z.py\" = -1\n",
                "-1",
                "a negative per-file limit",
            ),
            (
                "[tool.tooprolix.per-file-docstring-max-volume]\n\"z.py\" = \"0\"\n",
                "string",
                "a quoted per-file limit",
            ),
            (
                "[tool.tooprolix.per-file-comment-max-volume]\n\"!z.py\" = 0\n",
                "!z.py",
                "a negated per-file glob",
            ),
            (
                "[tool.tooprolix.per-file-comment-max-volume]\n\"src\\\\z.py\" = 0\n",
                "backslash",
                "a backslash per-file glob",
            ),
            (
                "[tool.tooprolix.per-file-comment-max-volume]\n\"/z.py\" = 0\n",
                "./z.py",
                "a slash-anchored per-file glob",
            ),
            (
                "[tool.tooprolix.per-file-comment-max-volume]\n\"../z.py\" = 0\n",
                "..",
                "a per-file glob that escapes the tree",
            ),
            (
                "[tool.tooprolix.per-file-comment-max-volume]\n\"a[\" = 0\n",
                "a[",
                "an uncompilable per-file glob",
            ),
        ];

        for (text, expected_detail, what) in cases {
            let error = parse(text).expect_err(&format!("{what} was accepted"));
            let rendered = error.to_string();

            assert!(
                rendered.contains(expected_detail),
                "{what}: the message does not name `{expected_detail}`: {rendered}"
            );
            assert!(
                rendered.contains("pyproject.toml"),
                "{what}: the message does not name the file: {rendered}"
            );
        }
    }
}
