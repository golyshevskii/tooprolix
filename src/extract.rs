//! Prose block extraction: the single owner of "what is one prose block?".
//!
//! * **Sources** — `.py`, case-insensitive; anything else is [`Error::UnsupportedSource`].
//! * **Docstrings** — a string literal first in a module, class or function body, nested `def`s
//!   included.
//! * **Comments** — own-line comments glue across blank lines and a lone `\` join; code, a
//!   trailing or an excluded comment ends the run. A trailing comment is its own block unless it
//!   is another tool's directive (`# fmt: skip`); an own-line directive stays in its run, and
//!   `TPX003` neither compares it nor counts it as a line.
//! * **Excluded** — a shebang at the start of the file (after an optional UTF-8 BOM), an own-line
//!   encoding cookie on line 1 or on line 2 after a blank line or a comment without a cookie,
//!   `# noqa…`, `# type: …`, and the opt-out marker ([`crate::rules::is_marker`]).

use std::borrow::Cow;
use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use ruff_python_ast::statement_visitor::{StatementVisitor, walk_stmt};
use ruff_python_ast::token::{Token, TokenKind, Tokens};
use ruff_python_ast::{self as ast, Stmt};
use ruff_python_parser::{ParseError, parse_module};
use ruff_python_trivia::{has_leading_content, is_python_whitespace};
use ruff_source_file::{LineIndex, LineRanges, UniversalNewlines};
use ruff_text_size::{Ranged, TextRange};
use thiserror::Error as ThisError;

/// Minimum physical line span of a `TPX003` candidate, in `line_end - line_start + 1`.
///
/// Nearly all exact duplicate pairs in the corpus are one-liners like `"""Initialize the class."""`
/// (`corpus/REPORT.md`).
pub const MIN_BLOCK_LINES: usize = 2;

/// Minimum number of [`normalize`]d words in a `TPX003` candidate.
///
/// The middle of a measured 6–10 plateau (`corpus/REPORT.md`).
pub const MIN_BLOCK_WORDS: usize = 8;

/// The stack of a CLI worker and the least a library caller grows, enough for any ordinary source.
/// AST drop recurses even after Ruff returns.
pub(crate) const PARSE_STACK: usize = 64 << 20;

/// Everything that can go wrong while reading prose out of a source file.
#[derive(Debug, ThisError)]
#[non_exhaustive]
pub enum Error {
    /// The source is not valid Python, so no prose could be read from it.
    ///
    /// Wraps the exactly-pinned `0.0.x` parser's error. The text after the prefix is not part of
    /// the contract and may change on a patch bump; match on the variant.
    #[error("could not parse Python source: {0}")]
    Parse(#[from] ParseError),

    /// The path is not a Python file.
    #[error("{0} is not a source tooprolix extracts prose from")]
    UnsupportedSource(PathBuf),

    /// The file could not be read from disk, or is not UTF-8.
    ///
    /// Produced only by [`read_source`]. Encoding cookies are not honoured: non-UTF-8 content fails
    /// here as `InvalidData`.
    #[error("could not read {}: {source}", path.display())]
    Io {
        /// The file that could not be read.
        path: PathBuf,
        /// The underlying failure, kind intact — [`crate::cli`] renders on it.
        source: std::io::Error,
    },
}

/// Which syntax carried the prose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProseKind {
    /// A module, class or function docstring.
    Docstring,
    /// One or more glued own-line `#` comments.
    Comment,
}

impl ProseKind {
    /// The lower-case name of this kind, for reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Docstring => "docstring",
            Self::Comment => "comment",
        }
    }
}

/// Writes one block's address: `path:line`, or `path:line-end_line` when it spans more than one.
///
/// The single address format, shared by [`crate::finding::Location`] and both detectors' `Display`
/// impls. Lives here because `finding` depends on `detect`. An inverted span prints `path:line`.
pub(crate) fn write_address(
    formatter: &mut fmt::Formatter<'_>,
    path: &dyn fmt::Display,
    line: usize,
    end_line: usize,
) -> fmt::Result {
    write!(formatter, "{path}:{line}")?;
    if end_line > line {
        write!(formatter, "-{end_line}")?;
    }
    Ok(())
}

/// One block of prose, located in one file. Construct blocks with [`extract`].
///
/// Lines are plain 1-based `usize` so the `ruff_*` pin does not leak into the public API.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ProseBlock {
    /// Which syntax carried the prose.
    pub kind: ProseKind,
    /// The path exactly as it was handed to [`extract`].
    pub path: PathBuf,
    /// First physical line of the block, 1-based and inclusive.
    pub line_start: usize,
    /// Last physical line of the block, 1-based and inclusive.
    pub line_end: usize,
    /// The prose verbatim, as it appears in the file, markers and all.
    pub raw: String,
    /// [`normalize`]d form of [`Self::raw`] — of a docstring, of the string Python reads from it —
    /// and the unit [`MIN_BLOCK_WORDS`] and the volume rules are measured in.
    pub normalized: String,
    /// [`narrative`] form of [`Self::raw`] — the block **without** its API-reference scaffolding,
    /// and the string `TPX003` compares.
    ///
    /// Differs from [`Self::normalized`] when the block has scaffolding (`Args:`, `:param:`,
    /// examples) or relational operators, which this form keeps: `reject when size > 0` here,
    /// `reject when size 0` there. Empty means nothing but scaffolding, a module header (a comment
    /// that ends before the first statement after the module docstring), commented-out code, or
    /// text cleared by [`crate::cli`]: a file `.gitattributes` marks generated or vendored, a
    /// migration, an example, or a note naming another module, or a file whose header says a tool
    /// writes it;
    /// [`crate::detect::duplicate::duplicates`] skips such a block, volume still counts it.
    pub narrative: String,
    /// Whether this is a docstring whose narrative is one line: a summary filled in per callable,
    /// where one changed word is another claim rather than a near copy. Set by [`compared_form`].
    pub(crate) lone_summary: bool,
    /// Whether this is the docstring of a public object, which `help()` shows with that object, so
    /// `TPX003` does not report copies that are all such. A name opening with `_`, a test and
    /// anything inside a function are not public.
    pub(crate) public_reference: bool,
    /// For [`Self::public_reference`], a hash of the code its docstring documents, or `None` under
    /// two statements: where two copies share it, the function was copied and one can go.
    pub(crate) code: Option<u64>,
}

impl ProseBlock {
    /// Physical line span in the file (not lines of text), the unit [`MIN_BLOCK_LINES`] was
    /// measured in.
    #[must_use]
    pub const fn size_lines(&self) -> usize {
        // Fields are public inside the crate, so an inverted span is reachable.
        self.line_end.saturating_sub(self.line_start) + 1
    }

    /// Number of [`normalize`]d words, the unit [`MIN_BLOCK_WORDS`] was measured in.
    #[must_use]
    pub fn size_words(&self) -> usize {
        self.normalized.split_whitespace().count()
    }

    /// Whether the block is large enough for `TPX003` to compare: both halves, each needed on the
    /// corpus. Marker warnings keep this floor; `TPX003` itself reads `is_comparable`.
    #[must_use]
    pub fn is_large_enough(&self) -> bool {
        self.size_lines() >= MIN_BLOCK_LINES && self.size_words() >= MIN_BLOCK_WORDS
    }

    /// [`Self::is_large_enough`] for a comment run without its tool directives and rulings, from
    /// the first line of prose to the last: neither may lift a one-line note over the floor.
    pub(crate) fn is_comparable(&self) -> bool {
        let prose = |line: &str| line.contains(char::is_alphanumeric) && !is_directive_line(line);
        // Dropping lines only removes lines and words, so the old floor is the cheap gate.
        if !self.is_large_enough() {
            return false;
        }
        if matches!(self.kind, ProseKind::Docstring)
            || self
                .raw
                .universal_newlines()
                .all(|line| prose(line.as_str()))
        {
            return true;
        }
        let mut kept = self
            .raw
            .universal_newlines()
            .enumerate()
            .filter(|(_, line)| prose(line.as_str()))
            .map(|(position, _)| position);
        let first = kept.next();
        let lines = first.map_or(0, |first| kept.last().unwrap_or(first) - first + 1);
        lines >= MIN_BLOCK_LINES
            && normalize(&without_directive_lines(&self.raw))
                .split_whitespace()
                .count()
                >= MIN_BLOCK_WORDS
    }

    /// Where this block is: the single owner of the total order every ordered output sorts by.
    /// `kind` breaks ties between a docstring and a comment run at the same span.
    pub(crate) fn coordinates(&self) -> Coordinates<'_> {
        (&self.path, self.line_start, self.line_end, self.kind)
    }
}

/// Where a block is: `(path, line_start, line_end, kind)`.
pub(crate) type Coordinates<'a> = (&'a Path, usize, usize, ProseKind);

/// Relational operators, which survive comparison normalisation as words of their own.
///
/// Erasing `>` made `with size 0` and `with size > 0` identical at 1.000; `!` and `-` close
/// `!=` ~ `=` and `> -1` ~ `> 1`. Everything else stays erased, which is what lets `snake_case`
/// match `snake case`. Whether one occurrence counts is contextual: [`is_operator_here`].
const OPERATOR_TOKENS: [char; 5] = ['<', '>', '=', '!', '-'];

/// Whether this occurrence of `character` is a relational operator rather than prose punctuation.
///
/// `alnum_on_line`: an alphanumeric already appeared on this line; `line_has_alnum`: one appears
/// anywhere on it.
fn is_operator_here(
    character: char,
    previous: Option<char>,
    next: Option<char>,
    alnum_on_line: bool,
    line_has_alnum: bool,
) -> bool {
    // A wordless line (`# =====`) is decoration; keeping its operators diluted genuine matches.
    if !line_has_alnum {
        return false;
    }
    match character {
        '<' | '=' => true,
        // Leading `>` is a Markdown quote or doctest prompt; mid-line it is a comparison.
        '>' => alnum_on_line,
        // Only as `!=`, so `Done!` still matches `Done`.
        '!' => next == Some('='),
        // A sign binds to a digit and not to a preceding word: `> -1` yes, `non-blocking` no.
        '-' => {
            next.is_some_and(|following| following.is_ascii_digit())
                && !previous.is_some_and(char::is_alphanumeric)
        }
        _ => false,
    }
}

/// Collapses `text` to the **counting** form: lower-case alphanumeric words, single spaces, no
/// line breaks.
///
/// Every non-alphanumeric character becomes a space; Unicode letters survive. This is the unit
/// [`MIN_BLOCK_WORDS`] and the volume limits were calibrated in, so operators are not kept here:
/// keeping them inflated `TPX001`/`TPX002` counts. The crate-internal `normalize_comparable` keeps
/// them for `TPX003`. Must match `corpus/measure.py::normalise`, which measured the limits.
#[must_use]
pub fn normalize(text: &str) -> String {
    fold(text, false)
}

/// Collapses `text` to the **comparison** form: [`normalize`], plus [`OPERATOR_TOKENS`] as words.
///
/// What `TPX003` compares, via [`narrative`]. Operators are emitted space-separated, so `size>0`
/// and `size > 0` compare alike.
#[must_use]
pub(crate) fn normalize_comparable(text: &str) -> String {
    fold(text, true)
}

fn fold(text: &str, keep_operators: bool) -> String {
    let mut folded = String::with_capacity(text.len());
    // Line by line: the operator rules are line-scoped.
    for line in text.universal_newlines() {
        let line_has_alnum = line.chars().any(char::is_alphanumeric);
        let mut characters = line.chars().peekable();
        let mut previous: Option<char> = None;
        let mut alnum_on_line = false;
        while let Some(character) = characters.next() {
            if character.is_alphanumeric() {
                alnum_on_line = true;
                folded.extend(character.to_lowercase());
            } else if keep_operators
                && OPERATOR_TOKENS.contains(&character)
                && is_operator_here(
                    character,
                    previous,
                    characters.peek().copied(),
                    alnum_on_line,
                    line_has_alnum,
                )
            {
                folded.push(' ');
                folded.push(character);
                folded.push(' ');
            } else {
                folded.push(' ');
            }
            previous = Some(character);
        }
        folded.push(' ');
    }
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Google-style section headers, matched against a line's trimmed text **exactly**.
///
/// `Example:`/`Note:` are prose sections and stay out; omissions fail safe (more narrative).
const GOOGLE_SECTIONS: [&str; 6] = [
    "Args:",
    "Attributes:",
    "Keyword Args:",
    "Raises:",
    "Returns:",
    "Yields:",
];

/// `NumPy`-style section names, matched against the line **above a row of dashes**.
const NUMPY_SECTIONS: [&str; 6] = [
    "Attributes",
    "Keyword Arguments",
    "Parameters",
    "Raises",
    "Returns",
    "Yields",
];

/// reST / Sphinx info-field names, matched against the text between the first two colons.
///
/// Inline roles (`:class:`, `:func:`, …) are cross-references inside a sentence and stay out.
const SPHINX_FIELDS: [&str; 20] = [
    "arg",
    "argument",
    "cvar",
    "except",
    "exception",
    "ivar",
    "key",
    "keyword",
    "param",
    "parameter",
    "raise",
    "raises",
    "return",
    "returns",
    "rtype",
    "type",
    "var",
    "vartype",
    "yield",
    "yields",
];

/// The [`SPHINX_FIELDS`] entries that take **no** argument, so `:name:` is their only legal form.
///
/// `:return policy:` is an unlisted field, not `return`; accepting it discarded a real sentence.
const SPHINX_FIELDS_WITHOUT_ARGUMENT: [&str; 6] =
    ["return", "returns", "rtype", "vartype", "yield", "yields"];

/// The block without its API-reference scaffolding, [`normalize`]d but for its relational operators —
/// what `TPX003` compares.
///
/// A parameter table repeated across `post`/`put` cannot be merged, so it is not compared.
/// Removed: Google `GOOGLE_SECTIONS` blocks, underlined `NUMPY_SECTIONS` blocks, Sphinx
/// `SPHINX_FIELDS` lines with their continuations, closed ```` ``` ```` fences and doctest input.
/// Anything unrecognised stays narrative, so a parser gap can only keep a finding; comment runs
/// are narrative in full. Known ceiling: an un-underlined paragraph at a `NumPy` section's
/// indentation is removed with it.
///
/// # Examples
///
/// ```
/// use tooprolix::extract::narrative;
///
/// let docstring = "\"\"\"Sends a POST request.\n\n    :param url: URL for the new request.\n    :rtype: requests.Response\n    \"\"\"";
/// assert_eq!(narrative(docstring), "sends a post request");
/// ```
#[must_use]
pub fn narrative(text: &str) -> String {
    normalize_comparable(&without_scaffolding(text))
}

/// The text of a block that `TPX003` reads: a docstring without its string prefix (`r`, `u`), a
/// comment run without its tool directives.
pub(crate) fn compared_text(kind: ProseKind, raw: &str) -> Cow<'_, str> {
    match kind {
        ProseKind::Docstring => Cow::Borrowed(without_string_prefix(raw)),
        ProseKind::Comment => without_directive_lines(raw),
    }
}

/// A docstring's literal without its prefix, which is syntax and not a word. Trimming letters stops
/// at the opening quote.
fn without_string_prefix(literal: &str) -> &str {
    literal.trim_start_matches(['r', 'R', 'u', 'U'])
}

/// A block's [`narrative`] of its [`compared_text`] and whether it is a
/// [`ProseBlock::lone_summary`], from one pass over the scaffolding.
pub(crate) fn compared_form(kind: ProseKind, raw: &str) -> (String, bool) {
    let kept = without_scaffolding(&compared_text(kind, raw));
    let lone = matches!(kind, ProseKind::Docstring)
        && kept
            .lines()
            .filter(|line| line.contains(char::is_alphanumeric))
            .nth(1)
            .is_none();
    (normalize_comparable(&kept), lone)
}

/// The lines [`narrative`] keeps, as written.
pub(crate) fn without_scaffolding(text: &str) -> String {
    let lines: Vec<&str> = text
        .universal_newlines()
        .map(|line| line.as_str())
        .collect();
    let mut kept = String::with_capacity(text.len());
    let mut position = 0;
    // A cursor, because each branch decides how many lines to skip.
    while position < lines.len() {
        // Doctest output is copied out here so the section grammar never sees it: printed `Args:`
        // must not start a parameter table.
        if let Some((input_end, output_end)) = doctest_run(&lines, position) {
            for line in &lines[input_end..output_end] {
                kept.push_str(line);
                kept.push('\n');
            }
            position = output_end;
            continue;
        }
        if let Some(after) = scaffolding_at(&lines, position) {
            debug_assert!(
                after > position,
                "a section must consume at least its header"
            );
            position = after;
            continue;
        }
        kept.push_str(lines[position]);
        kept.push('\n');
        position += 1;
    }
    kept
}

/// The doctest starting at `start`, as `(end of the input run, end of its output)`.
///
/// `doctest`'s own boundaries: output runs until a blank line or the next `>>>`.
fn doctest_run(lines: &[&str], start: usize) -> Option<(usize, usize)> {
    if !is_prompt(lines[start].trim(), ">>>") {
        return None;
    }
    let mut input_end = start + 1;
    while let Some(line) = lines.get(input_end) {
        let text = line.trim();
        if !(is_prompt(text, ">>>") || is_prompt(text, "...")) {
            break;
        }
        input_end += 1;
    }
    let mut output_end = input_end;
    while let Some(line) = lines.get(output_end) {
        let text = line.trim();
        if text.is_empty() || text.starts_with(">>>") {
            break;
        }
        output_end += 1;
    }
    Some((input_end, output_end))
}

/// Whether `trimmed` opens with `marker` used as a `doctest` prompt rather than as ordinary text.
///
/// Like `doctest`, the marker must be followed by whitespace or the end of the line, so
/// `>>>The caller…` stays prose.
fn is_prompt(trimmed: &str, marker: &str) -> bool {
    trimmed
        .strip_prefix(marker)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

/// Indentation width of a line — the depth the section grammars compare.
///
/// As in the `CPython` tokenizer: a tab advances to the next multiple of eight and a form feed
/// resets the column. Each half alone was a measured defect.
fn indent_of(line: &str) -> usize {
    let mut width = 0;
    for character in line.chars() {
        match character {
            '\x0c' => width = 0,
            '\t' => width += 8 - width % 8,
            _ if character.is_whitespace() => width += 1,
            _ => break,
        }
    }
    width
}

/// The index just past the scaffolding section starting at `start`, or `None` (keep as narrative).
fn scaffolding_at(lines: &[&str], start: usize) -> Option<usize> {
    let line = lines[start];
    let trimmed = line.trim();

    if trimmed.starts_with("```") {
        // An unterminated fence is not a fence.
        let close = lines[start + 1..]
            .iter()
            .position(|following| following.trim().starts_with("```"))?;
        return Some(start + 1 + close + 1);
    }

    // Doctests are handled by `doctest_run`: their output is kept, and this can only skip.

    if GOOGLE_SECTIONS.contains(&trimmed) {
        return Some(indented_body(lines, start + 1, indent_of(line)));
    }

    if let Some(name) = underlined_header(lines, start) {
        // An unknown underlined header (`Notes`) and its body stay narrative.
        return NUMPY_SECTIONS
            .contains(&name)
            .then(|| numpy_body(lines, start + 2, indent_of(line)));
    }

    if sphinx_field(trimmed).is_some() {
        return Some(indented_body(lines, start + 1, indent_of(line)));
    }

    None
}

/// The index just past a block of lines that are blank or indented deeper than `header_indent`.
fn indented_body(lines: &[&str], from: usize, header_indent: usize) -> usize {
    let mut position = from;
    while let Some(line) = lines.get(position) {
        if !line.trim().is_empty() && indent_of(line) <= header_indent {
            break;
        }
        position += 1;
    }
    position
}

/// The index just past a `NumPy` section body: up to the next underlined header or a shallower line.
fn numpy_body(lines: &[&str], from: usize, header_indent: usize) -> usize {
    let mut position = from;
    while let Some(line) = lines.get(position) {
        if !line.trim().is_empty() && indent_of(line) < header_indent {
            break;
        }
        if underlined_header(lines, position).is_some() {
            break;
        }
        position += 1;
    }
    position
}

/// The header name at `start`, if the line below it is a row of dashes **as long as the name** at
/// the same indentation.
///
/// Exact length as `numpydoc`/D409 require; a mismatched row is malformed, not a section.
fn underlined_header<'a>(lines: &[&'a str], start: usize) -> Option<&'a str> {
    let header = lines[start];
    let name = header.trim();
    if name.is_empty() {
        return None;
    }
    let underline = lines.get(start + 1)?;
    let dashes = underline.trim();
    (dashes.chars().count() == name.chars().count()
        && dashes.bytes().all(|byte| byte == b'-')
        && indent_of(underline) == indent_of(header))
    .then_some(name)
}

/// The reST info-field name a line opens with, if it opens with one.
///
/// As in docutils, a field marker is followed by whitespace or the end of the line, which keeps
/// roles like `` :return:`the buffer` `` narrative.
fn sphinx_field(trimmed: &str) -> Option<&str> {
    let (inside, after) = trimmed.strip_prefix(':')?.split_once(':')?;
    if !(after.is_empty() || after.starts_with(char::is_whitespace)) {
        return None;
    }
    let mut words = inside.split_whitespace();
    let name = words.next()?;
    if words.next().is_some() && SPHINX_FIELDS_WITHOUT_ARGUMENT.contains(&name) {
        return None;
    }
    SPHINX_FIELDS.contains(&name).then_some(name)
}

/// Whether [`extract`] reads prose from `path` — decided by the extension, and by nothing else.
///
/// The single owner of that question, public so every walker uses it rather than re-spelling it
/// (case-insensitive: `LOUD.PY` counts). Nothing is read from disk, so a directory `pkg.py` is
/// `true`.
///
/// Kept a predicate rather than a `PythonSource` newtype: a newtype would move the `None` decision
/// to every caller without preventing a second spelling.
#[must_use]
pub fn is_python_source(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("py"))
}

/// Extracts every prose block of `source`, which is the contents of `path`.
///
/// Nothing is read from disk. The result is sorted by `(path, line_start, line_end, kind)`. Small
/// blocks are kept for volume; [`crate::detect::duplicate::duplicates`] applies its own floor.
///
/// # Errors
///
/// * [`Error::Parse`] — `source` is not valid Python.
/// * [`Error::UnsupportedSource`] — `path` does not have a `py` extension.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// // One line: rustdoc hides doctest lines starting with `# `.
/// let source = "# Retries are capped at three attempts here,\n# the upstream service throttles us.\n";
/// let blocks = tooprolix::extract::extract(Path::new("client.py"), source)?;
///
/// assert_eq!(blocks.len(), 1);
/// assert_eq!(blocks[0].line_start, 1);
/// assert_eq!(blocks[0].line_end, 2);
/// # Ok::<(), tooprolix::Error>(())
/// ```
pub fn extract(path: &Path, source: &str) -> Result<Vec<ProseBlock>, Error> {
    if !is_python_source(path) {
        return Err(Error::UnsupportedSource(path.to_path_buf()));
    }
    // Keep both syntax trees (source and commented-out code) on the grown stack through drop.
    let mut blocks = match missing_parse_stack(source) {
        Some(stack) => stacker::grow(stack, || python_blocks(path, source)),
        None => python_blocks(path, source),
    }?;

    blocks.sort_by(|left, right| left.coordinates().cmp(&right.coordinates()));
    Ok(blocks)
}

/// The stack to grow for `source`, or `None` when the current one is enough.
///
/// Long operator chains took up to 128 stack bytes per input byte in debug and 64 in release on
/// macOS arm64. Double those estimates: a fixed size, however large, aborts on a longer source.
/// The system commits only the pages a tree really reaches.
fn missing_parse_stack(source: &str) -> Option<usize> {
    let per_byte = if cfg!(debug_assertions) { 256 } else { 128 };
    let remaining = stacker::remaining_stack().unwrap_or(0);
    if remaining >= 256 << 10 {
        if source.len() <= remaining / per_byte {
            return None;
        }
        // Long names and prose cannot nest operators. Only scan when the byte count alone
        // would grow the stack. Even keyword operators need a separator between them.
        if nesting_bytes(source) <= remaining / per_byte {
            return None;
        }
    }
    Some(PARSE_STACK.max(nesting_bytes(source).saturating_mul(per_byte)))
}

fn nesting_bytes(source: &str) -> usize {
    source.bytes().filter(|b| !b.is_ascii_alphabetic()).count()
}

/// Reads `path` into a string, as [`extract`]'s companion for callers that have a filesystem.
///
/// Returns the text, not blocks: the CLI also reads the opt-out marker from the source.
///
/// # Errors
///
/// [`Error::Io`] — the file does not exist, cannot be opened, or is not UTF-8.
pub fn read_source(path: &Path) -> Result<String, Error> {
    std::fs::read_to_string(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// The docstring of a body, if its first statement is a standalone string literal (ruff's rule).
fn docstring_of(body: &[Stmt]) -> Option<&ast::ExprStringLiteral> {
    let Stmt::Expr(expression) = body.first()? else {
        return None;
    };
    expression.value.as_string_literal_expr()
}

fn code_after_docstring(body: &[Stmt]) -> Option<TextRange> {
    match body {
        [_, first, .., last] => Some(TextRange::new(first.start(), last.end())),
        _ => None,
    }
}

struct Docstring<'a> {
    literal: &'a ast::ExprStringLiteral,
    /// [`ProseBlock::public_reference`].
    public: bool,
    /// [`code_after_docstring`], of a class or function.
    code: Option<TextRange>,
}

struct Docstrings<'a> {
    found: Vec<Docstring<'a>>,
    /// Whether a public name in the body being visited is reachable from its module.
    public: bool,
}

impl<'a> StatementVisitor<'a> for Docstrings<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        let (Stmt::ClassDef(ast::StmtClassDef { name, body, .. })
        | Stmt::FunctionDef(ast::StmtFunctionDef { name, body, .. })) = stmt
        else {
            walk_stmt(self, stmt);
            return;
        };
        let is_class = matches!(stmt, Stmt::ClassDef(_));
        // The names pytest collects: nobody reads a test through `help()`.
        let is_test = name.starts_with(if is_class { "Test" } else { "test_" });
        let outer = self.public;
        let public = outer && !name.starts_with('_') && !is_test;
        self.found
            .extend(docstring_of(body).map(|literal| Docstring {
                literal,
                public,
                code: code_after_docstring(body),
            }));
        self.public = public && is_class;
        walk_stmt(self, stmt);
        self.public = outer;
    }
}

fn python_blocks(path: &Path, source: &str) -> Result<Vec<ProseBlock>, Error> {
    let parsed = parse_module(source)?;
    let index = LineIndex::from_source_text(source);
    let body = &parsed.syntax().body;

    let mut collector = Docstrings {
        found: docstring_of(body)
            .map(|literal| Docstring {
                literal,
                public: is_public_module(path),
                // Not compared: holdout round 7 graded the rule without it.
                code: None,
            })
            .into_iter()
            .collect(),
        public: true,
    };
    collector.visit_body(body);

    let mut blocks: Vec<ProseBlock> = Vec::with_capacity(collector.found.len());
    // Inner bodies first, so each outer one takes their hashes instead of reading them again.
    let mut inner_codes = Vec::new();
    for docstring in collector.found.into_iter().rev() {
        let range = docstring.literal.range();
        let mut block = block(path, ProseKind::Docstring, source, &index, range);
        // Its value, not its spelling: a prefix, an escape or a comment between parts is no word.
        block.normalized = normalize(docstring.literal.value.to_str());
        block.public_reference = docstring.public;
        if let Some(range) = docstring.code
            && docstring.public
            && block.is_large_enough()
        {
            let code = hash_of_code(source, parsed.tokens(), range, &mut inner_codes);
            inner_codes.push((range, code));
            block.code = Some(code);
        }
        blocks.push(block);
    }
    // A module header (licence, authorship, provenance) is per-file boilerplate: volume counts it,
    // TPX003 does not compare it. The module docstring does not end the header.
    let first_statement = body.get(usize::from(docstring_of(body).is_some()));
    let header = first_statement.map_or(source, |stmt| &source[..stmt.start().to_usize()]);
    let first_statement = first_statement.map_or(usize::MAX, |stmt| {
        index.line_index(stmt.range().start()).get()
    });
    blocks.extend(
        comment_blocks(path, source, parsed.tokens(), &index)
            .into_iter()
            .map(|mut block| {
                if block.line_end < first_statement
                    || is_commented_out_code(&without_directive_lines(&block.raw))
                {
                    block.narrative.clear();
                }
                block
            }),
    );
    if is_generated(header) {
        for block in &mut blocks {
            block.narrative.clear();
        }
    }
    Ok(blocks)
}

/// A hash of the code in `range` without comments and layout, the same in every run.
///
/// `inner` holds the bodies hashed so far, the first in the source on top. Those inside `range`
/// are taken off and stand for their code: reading them once per level is quadratic in nesting.
fn hash_of_code(
    source: &str,
    tokens: &Tokens,
    range: TextRange,
    inner: &mut Vec<(TextRange, u64)>,
) -> u64 {
    let mut hasher = DefaultHasher::new();
    let mut start = range.start();
    while let Some((body, code)) = inner.pop_if(|(body, _)| range.contains_range(*body)) {
        hash_tokens(
            source,
            tokens.in_range(TextRange::new(start, body.start())),
            &mut hasher,
        );
        code.hash(&mut hasher);
        start = body.end();
    }
    hash_tokens(
        source,
        tokens.in_range(TextRange::new(start, range.end())),
        &mut hasher,
    );
    hasher.finish()
}

fn hash_tokens(source: &str, tokens: &[Token], hasher: &mut DefaultHasher) {
    for token in tokens {
        match token.kind() {
            TokenKind::Comment | TokenKind::NonLogicalNewline => {}
            // Their text is the indentation and line ending of the file, not code.
            kind @ (TokenKind::Indent | TokenKind::Dedent | TokenKind::Newline) => {
                kind.hash(hasher);
            }
            // By lines: Python reads CRLF inside a string literal as LF.
            _ => source[token.range()]
                .universal_newlines()
                .for_each(|line| line.as_str().hash(hasher)),
        }
    }
}

/// Whether `help()` shows the docstring of the module at `path` to a user of the package.
fn is_public_module(path: &Path) -> bool {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    stem == "__init__" || !(stem.starts_with('_') || stem.starts_with("test_"))
}

/// Whether a file's `header`, its comments and module docstring before the first statement, says
/// that a tool writes it: a line with `@generated`, one with `generated` and an order not to edit,
/// or one opening with `Generated by` or `Generated from`. Inside a docstring that opening needs its
/// capital: a wrapped sentence can go on with `generated by the server`.
fn is_generated(header: &str) -> bool {
    let header = &header[header.bom_start_offset().to_usize()..];
    header.universal_newlines().any(|line| {
        // A docstring may open with a string prefix: `r"""Generated by`.
        let unprefixed = line.trim_start_matches(['r', 'R', 'u', 'U']);
        let text = if unprefixed.starts_with(['"', '\'']) {
            unprefixed
        } else {
            line.as_str()
        }
        .trim_start_matches(|c: char| !c.is_alphanumeric() && c != '@');
        let lowered = text.to_ascii_lowercase();
        if !lowered.contains("generated") {
            return false;
        }
        let mut opening = lowered.as_str();
        for word in ["this file ", "is ", "was ", "auto", "matically ", "-"] {
            opening = opening.strip_prefix(word).unwrap_or(opening);
        }
        let opens_a_line =
            line.trim_start().starts_with('#') || text.starts_with(char::is_uppercase);
        lowered.contains("@generated")
            || ["do not edit", "do not modify", "don't edit"]
                .iter()
                .any(|order| lowered.contains(order))
            || opens_a_line
                && ["generated by ", "generated from "]
                    .iter()
                    .any(|notice| opening.starts_with(notice))
    })
}

/// Whether a comment run is disabled code, not prose: without its `#` markers and shared
/// indentation it parses as Python with `=` or a bracket in code, which a list of words lacks.
fn is_commented_out_code(raw: &str) -> bool {
    // Leading spaces and tabs, as `textwrap.dedent`: ASCII, so every cut is a char boundary.
    fn leading(line: &str) -> &str {
        &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
    }

    // Only `#` goes, so the space after it stays indentation; a gap line (`\`, blank) is blank.
    let lines: Vec<&str> = raw
        .universal_newlines()
        .map(|line| line.as_str().trim_start().strip_prefix('#').unwrap_or(""))
        .collect();
    let mut content = lines.iter().filter(|line| !line.trim().is_empty());
    let first = content.next().map_or("", |line| leading(line));
    let shared = content.fold(first, |shared, line| {
        let common = shared
            .bytes()
            .zip(leading(line).bytes())
            .take_while(|(left, right)| left == right)
            .count();
        &shared[..common]
    });
    let code = lines
        .iter()
        .map(|line| line.strip_prefix(shared).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n");
    // Necessary for the tokens below, and far cheaper than parsing every comment run.
    code.contains(['=', '(', '[', '{'])
        && parse_module(&code).is_ok_and(|parsed| {
            parsed.tokens().iter().any(|token| {
                matches!(
                    token.kind(),
                    TokenKind::Equal | TokenKind::Lpar | TokenKind::Lsqb | TokenKind::Lbrace
                )
            })
        })
}

/// Own-line comment runs, glued across gaps that carry no content.
///
/// The gap is read from the source, not line numbers: a dropped pragma still leaves its bytes, so
/// it still ends the run.
fn comment_blocks(
    path: &Path,
    source: &str,
    tokens: &[Token],
    index: &LineIndex,
) -> Vec<ProseBlock> {
    let mut blocks = Vec::new();
    // (first, last)
    let mut run: Option<(TextRange, TextRange)> = None;

    for token in tokens
        .iter()
        .filter(|token| token.kind() == TokenKind::Comment)
    {
        let range = token.range();
        let trailing = has_leading_content(range.start(), source);
        if (!trailing && is_header_comment(source, range, index)) || is_pragma(&source[range]) {
            continue;
        }
        // A trailing comment is its own block; the code before it already ends any run.
        if trailing {
            if !is_tool_directive(&source[range]) {
                blocks.push(comment_run(path, source, index, range, range));
            }
            continue;
        }

        run = match run {
            Some((first, last))
                if is_blank_gap(&source[TextRange::new(last.end(), range.start())]) =>
            {
                Some((first, range))
            }
            Some((first, last)) => {
                blocks.push(comment_run(path, source, index, first, last));
                Some((range, range))
            }
            None => Some((range, range)),
        };
    }
    if let Some((first, last)) = run {
        blocks.push(comment_run(path, source, index, first, last));
    }
    blocks
}

fn comment_run(
    path: &Path,
    source: &str,
    index: &LineIndex,
    first: TextRange,
    last: TextRange,
) -> ProseBlock {
    block(
        path,
        ProseKind::Comment,
        source,
        index,
        TextRange::new(first.start(), last.end()),
    )
}

/// Whether the bytes between two own-line comments carry no content: whitespace plus `\` line
/// joins, so a backslash cannot escape the volume limit.
///
/// `\`+CR goes first so `\`+CRLF is covered too; plain `trim` first avoids allocating.
fn is_blank_gap(gap: &str) -> bool {
    gap.trim().is_empty()
        || gap
            .replace("\\\r", "")
            .replace("\\\n", "")
            .trim()
            .is_empty()
}

/// Whether a comment is another tool's directive: coverage, formatter, type checker, linter or
/// security scanner.
///
/// A trailing one is no block. An own-line one stays in its run, since dropping `# fmt: off` would
/// split the run and hide its volume; `TPX003` skips it ([`is_directive_line`]).
/// A prefix without its own `:` must be a whole word: `# pragmatic choice` is prose.
fn is_tool_directive(text: &str) -> bool {
    const WORDS: [&str; 2] = ["pragma", "nosec"];
    const KEYS: [&str; 7] = [
        "fmt:", "ty:", "pyright:", "mypy:", "ruff:", "isort:", "pylint:",
    ];
    let body = text.trim_start_matches('#').trim_start();
    let starts_with = |prefix: &str| {
        body.get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
    };
    // tooweak's opt-out, `# !TWK004: why`, with the same word ends and upper case as in tooweak.
    let is_tooweak_marker = body
        .split(|c: char| c.is_whitespace() || ",:;(#".contains(c))
        .next()
        .and_then(|word| word.strip_prefix("!TWK"))
        .is_some_and(|code| code.len() == 3 && code.bytes().all(|b| b.is_ascii_digit()));
    is_tooweak_marker
        || KEYS.iter().any(|key| starts_with(key))
        || WORDS.iter().any(|word| opens_with_word(body, word))
}

fn opens_with_word(body: &str, word: &str) -> bool {
    body.get(..word.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(word))
        && !body[word.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
}

/// Whether one line of a comment run is a tool directive alone, `# pylint: disable=…`: `TPX003`
/// neither compares it nor counts it toward the floor ([`ProseBlock::is_comparable`]); volume
/// still counts it.
fn is_directive_line(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with('#') && is_tool_directive(line)
}

fn without_directive_lines(text: &str) -> Cow<'_, str> {
    if !text
        .universal_newlines()
        .any(|line| is_directive_line(line.as_str()))
    {
        return Cow::Borrowed(text);
    }
    let mut kept = String::with_capacity(text.len());
    for line in text
        .universal_newlines()
        .filter(|line| !is_directive_line(line.as_str()))
    {
        kept.push_str(line.as_str());
        kept.push('\n');
    }
    Cow::Owned(kept)
}

/// Only an own-line comment can be a shebang or an encoding declaration.
fn is_header_comment(source: &str, range: TextRange, index: &LineIndex) -> bool {
    // Only two line boundaries matter. Avoid a binary search for every comment.
    let starts = index.line_starts();
    if starts.get(2).is_some_and(|&third| range.start() >= third) {
        return false;
    }
    let text = &source[range];
    if text.starts_with("#!") && range.start() == source.bom_start_offset() {
        return true;
    }
    if !has_encoding_cookie(text) {
        return false;
    }
    if starts.get(1).is_none_or(|&second| range.start() < second) {
        return true;
    }
    // Python only consults line two after a blank line or a comment without a cookie.
    let first = source
        .line_str(source.bom_start_offset())
        .trim_start_matches(is_python_whitespace);
    first.is_empty() || (first.starts_with('#') && !has_encoding_cookie(first))
}

/// Whether a comment is a machine directive rather than prose.
fn is_pragma(text: &str) -> bool {
    let body = text.trim_start_matches('#').trim_start();
    // The marker line is decided by its single owner, `rules::is_marker`. Near-misses are not
    // excluded: dropping one mid-run would split the run; `crate::cli` warns about them instead.
    // Type checkers read `type:` in lower case only: `# Type: …` is a sentence.
    opens_with_word(body, "noqa") || body.starts_with("type:") || crate::rules::is_marker(text)
}

/// Whether `body` carries a PEP 263 encoding declaration.
///
/// PEP 263: `coding[:=]\s*([-_.a-zA-Z0-9]+)`. A name must follow, so `# our approach to coding:`
/// stays prose.
fn has_encoding_cookie(body: &str) -> bool {
    let mut rest = body;
    while let Some(position) = rest.find("coding") {
        rest = &rest[position + "coding".len()..];
        let Some(after) = rest.strip_prefix([':', '=']) else {
            continue;
        };
        if after
            .trim_start_matches([' ', '\t'])
            .starts_with(|character: char| {
                character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
            })
        {
            return true;
        }
    }
    false
}

fn block(
    path: &Path,
    kind: ProseKind,
    source: &str,
    index: &LineIndex,
    range: TextRange,
) -> ProseBlock {
    let raw = source[range].to_owned();
    let (narrative, lone_summary) = compared_form(kind, &raw);
    ProseBlock {
        kind,
        path: path.to_path_buf(),
        line_start: index.line_index(range.start()).get(),
        line_end: index.line_index(range.end()).get(),
        normalized: normalize(&raw),
        narrative,
        lone_summary,
        public_reference: false,
        code: None,
        raw,
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use insta::assert_debug_snapshot;

    use crate::detect::volume::{Limits, volume};

    use super::{
        MIN_BLOCK_LINES, MIN_BLOCK_WORDS, ProseBlock, ProseKind, extract, narrative, normalize,
        normalize_comparable,
    };

    const SAMPLE_PY: &str = include_str!("../tests/fixtures/extract/sample.py");

    fn blocks(path: &str, source: &str) -> Vec<ProseBlock> {
        extract(Path::new(path), source).expect("the fixture is a supported source")
    }

    // The `#`-run spans the blank line between the fixture's two comment groups.
    #[test]
    fn extracts_the_python_fixture() {
        let mut extracted = blocks("tests/fixtures/extract/sample.py", SAMPLE_PY);
        for block in &mut extracted {
            // The value of a std hash may change with the toolchain.
            block.code = block.code.map(|_| 0);
        }

        let duplicate_candidates: Vec<&ProseBlock> = extracted
            .iter()
            .filter(|block| block.is_large_enough())
            .collect();
        assert_debug_snapshot!(duplicate_candidates);
        // Only the last block has scaffolding; keeps the fixture able to show the split.
        let split = duplicate_candidates
            .iter()
            .filter(|block| block.narrative != block.normalized)
            .count();
        assert_eq!(split, 1, "got {duplicate_candidates:?}");
    }

    #[test]
    fn line_breaks_and_indentation_do_not_change_the_normalised_text() {
        let flat = "# The retry budget here is deliberately small, and that matters.\n\
                    # It is checked twice.\n";
        let wrapped = "#   The retry budget here\n\
                       #        is deliberately small,\n\
                       #   and that matters.  It is\n\
                       #\tchecked twice.\n";

        let from_flat = blocks("a.py", flat);
        let from_wrapped = blocks("a.py", wrapped);

        assert_eq!(normalize(flat), normalize(wrapped));
        assert_eq!(from_flat.len(), 1, "got {from_flat:?}");
        assert_eq!(from_wrapped.len(), 1, "got {from_wrapped:?}");
        assert_eq!(from_flat[0].normalized, from_wrapped[0].normalized);
        assert_eq!(
            from_flat[0].normalized,
            "the retry budget here is deliberately small and that matters it is checked twice"
        );
        assert_ne!(from_flat[0].raw, from_wrapped[0].raw);
    }

    #[test]
    fn source_reference_punctuation_remains_word_boundaries() {
        assert_eq!(normalize("path/to/file.py:42-43"), "path to file py 42 43");
    }

    #[test]
    fn operator_normalization_recognizes_python_line_endings() {
        for (source, expected) in [
            (
                "the owner retains the buffer\n> until the operation completes",
                "the owner retains the buffer until the operation completes",
            ),
            (
                "the value must be > 0\n===\nand < 10",
                "the value must be > 0 and < 10",
            ),
        ] {
            for ending in ["\n", "\r\n", "\r"] {
                assert_eq!(
                    normalize_comparable(&source.replace('\n', ending)),
                    expected,
                    "{ending:?}"
                );
            }
        }
    }

    // Every shape [`is_operator_here`] decides gets a row: pairs a reader calls different.
    #[test]
    fn these_shapes_must_not_normalise_alike() {
        // (what it is, left, right).
        let cases = [
            (
                "a comparison against its absence",
                "the request is rejected when the declared size > 0 and no body follows",
                "the request is rejected when the declared size 0 and no body follows",
            ),
            (
                "opposite bounds",
                "the request is rejected when the declared size > 0 and no body follows",
                "the request is rejected when the declared size < 0 and no body follows",
            ),
            (
                "an inclusive bound against a strict one",
                "the retry budget is >= 4 attempts before the call is abandoned",
                "the retry budget is > 4 attempts before the call is abandoned",
            ),
            (
                "a negated equality against an equality",
                "the request is rejected when the declared value != 0 and no body follows",
                "the request is rejected when the declared value = 0 and no body follows",
            ),
            (
                "a negative bound against a positive one",
                "the request is rejected when the declared limit > -1 and no body follows",
                "the request is rejected when the declared limit > 1 and no body follows",
            ),
            // A line that merely starts with punctuation still has words.
            (
                "a comparison on a line that opens with a comment marker",
                "# the request is rejected when the declared size > 0 and no body follows",
                "# the request is rejected when the declared size 0 and no body follows",
            ),
        ];

        // Every row, not the first failing one.
        let collapsed: Vec<&str> = cases
            .into_iter()
            .filter(|(_, left, right)| normalize_comparable(left) == normalize_comparable(right))
            .map(|(what, _, _)| what)
            .collect();

        assert!(
            collapsed.is_empty(),
            "{} of {} distinct statements normalised to one string: {collapsed:#?}",
            collapsed.len(),
            cases.len()
        );
    }

    // The mirror table: every clause of [`is_operator_here`] can also keep too much.
    #[test]
    fn these_shapes_must_normalise_alike() {
        // (what it is, left, right).
        let cases = [
            (
                "an operator spaced differently, which is one statement written twice",
                "reject the payload when size>0 and no body follows the header",
                "reject the payload when size   >   0 and no body follows the header",
            ),
            (
                "a Markdown blockquote, whose `>` is quoting and not a comparison",
                "> the caller keeps ownership of the buffer for the whole call\n> and must not retain it",
                "the caller keeps ownership of the buffer for the whole call\nand must not retain it",
            ),
            (
                "a quoted comment, where the marker and the quote both precede the prose",
                "# > the caller keeps ownership of the buffer for the whole call",
                "# the caller keeps ownership of the buffer for the whole call",
            ),
            (
                "a hyphen inside a compound word, which is prose and not a minus sign",
                "the adapter is non-blocking and state-of-the-art for this workload",
                "the adapter is non blocking and state of the art for this workload",
            ),
            (
                "an exclamation mark, which terminates a sentence and negates nothing",
                "the caller keeps ownership of the buffer!",
                "the caller keeps ownership of the buffer",
            ),
            // The only row that pins the look-behind half of the `-` clause.
            (
                "a hyphen binding a word to a digit, which is a name and not a signed number",
                "the payload is decoded as utf-8 before the adapter inspects it",
                "the payload is decoded as utf 8 before the adapter inspects it",
            ),
            // A wordless underline line carries no operators, whatever its character.
            (
                "a reST heading underline, which is typography and not a comparison",
                "# Setup\n# =====\n# The caller keeps ownership of the buffer for the whole call.",
                "# Setup\n# The caller keeps ownership of the buffer for the whole call.",
            ),
            (
                "an angle-bracket rule, the same shape one character over",
                "# Setup\n# <<<<<\n# The caller keeps ownership of the buffer for the whole call.",
                "# Setup\n# The caller keeps ownership of the buffer for the whole call.",
            ),
            (
                "a Markdown horizontal rule, which behaved correctly only by accident",
                "# Setup\n# -----\n# The caller keeps ownership of the buffer for the whole call.",
                "# Setup\n# The caller keeps ownership of the buffer for the whole call.",
            ),
        ];

        let split: Vec<&str> = cases
            .into_iter()
            .filter(|(_, left, right)| normalize_comparable(left) != normalize_comparable(right))
            .map(|(what, _, _)| what)
            .collect();

        assert!(
            split.is_empty(),
            "{} of {} identical statements normalised apart: {split:#?}",
            split.len(),
            cases.len()
        );
    }

    #[test]
    fn a_one_word_docstring_is_extracted_but_duplicate_ineligible() {
        let extracted = blocks("a.py", "def f():\n    \"\"\"Init.\"\"\"\n");

        assert_eq!(extracted.len(), 1, "got {extracted:?}");
        assert!(!extracted[0].is_large_enough());
    }

    #[test]
    fn a_multi_line_block_with_too_few_words_is_extracted_but_duplicate_ineligible() {
        let source = "def f():\n    \"\"\"\n    Short.\n    \"\"\"\n";

        let extracted = blocks("a.py", source);

        assert_eq!(extracted.len(), 1, "got {extracted:?}");
        assert!(!extracted[0].is_large_enough());
    }

    #[test]
    fn a_one_line_block_reaches_volume_without_becoming_duplicate_eligible() {
        let source = format!(
            "# {}\n",
            (1..=151)
                .map(|index| format!("w{index}"))
                .collect::<Vec<_>>()
                .join(" ")
        );

        let extracted = blocks("a.py", &source);
        let report = volume(&extracted, Limits::default());

        assert_eq!(extracted.len(), 1, "volume cannot see a dropped block");
        assert!(!extracted[0].is_large_enough());
        assert_eq!(report.overruns.len(), 1);
        assert_eq!(report.overruns[0].words, 151);
    }

    #[test]
    fn a_block_passing_both_halves_is_kept() {
        let source = "# a comment block that spans two physical lines\n\
                      # and carries plenty of words\n";

        let extracted = blocks("a.py", source);

        assert_eq!(extracted.len(), 1, "got {extracted:?}");
        assert!(extracted[0].size_lines() >= MIN_BLOCK_LINES);
        assert!(extracted[0].size_words() >= MIN_BLOCK_WORDS);
    }

    #[test]
    fn a_comment_that_merely_mentions_coding_is_prose() {
        let source = "# This section explains our approach to coding:\n\
                      # every service response stays readable across old clients.\n";

        let extracted = blocks("a.py", source);

        assert_eq!(extracted.len(), 1, "got {extracted:?}");
        assert_eq!((extracted[0].line_start, extracted[0].line_end), (1, 2));
    }

    #[test]
    fn header_like_comments_after_code_are_prose() {
        let source = "x = 1  #! keep this value\ny = 2  # encoding: use the default\n";

        let extracted = blocks("a.py", source);

        assert_eq!(extracted.len(), 2, "got {extracted:?}");
        assert_eq!(extracted[0].raw, "#! keep this value");
        assert_eq!(extracted[1].raw, "# encoding: use the default");
    }

    #[test]
    fn an_indented_hash_bang_is_prose() {
        let extracted = blocks("a.py", "  #! keep this value\n");

        assert_eq!(extracted.len(), 1, "got {extracted:?}");
        assert_eq!(extracted[0].raw, "#! keep this value");
    }

    #[test]
    fn a_cookie_like_comment_after_code_or_a_cookie_is_prose() {
        for prefix in ["x = 1  ", "x = 1\n", "# coding: utf-8\n"] {
            let source = format!("{prefix}# encoding: use the default\n");
            let extracted = blocks("a.py", &source);

            assert_eq!(extracted.len(), 1, "{source:?} gave {extracted:?}");
            assert_eq!(extracted[0].raw, "# encoding: use the default");
        }
    }

    #[test]
    fn valid_encoding_cookies_are_excluded_even_with_a_byte_order_mark() {
        for source in [
            "\u{feff}# coding: utf-8\n",
            "\u{feff}#!/usr/bin/env python3\r\n# coding=utf-8\r\n",
            "\u{feff}\n  # coding: utf-8\n",
        ] {
            assert!(blocks("a.py", source).is_empty(), "{source:?}");
        }
    }

    // Each pragma test sits the pragma above a two-line run, so a leak is visible in the block
    // span rather than hidden by the size floor.
    #[test]
    fn the_shebang_branch_alone_keeps_the_shebang_out() {
        let source = "#!/usr/bin/env python3\n\
                      # the first real comment line carrying plenty of words for the size gate\n\
                      # and a second real line\n";

        let extracted = blocks("a.py", source);

        assert_eq!(extracted.len(), 1, "got {extracted:?}");
        assert_eq!((extracted[0].line_start, extracted[0].line_end), (2, 3));
        assert!(
            !extracted[0].normalized.contains("usr bin env"),
            "the shebang leaked into the run: {}",
            extracted[0].normalized
        );
    }

    #[test]
    fn the_shebang_branch_survives_a_byte_order_mark() {
        let source = "\u{feff}#!/usr/bin/env python3\n\
                      # the first real comment line carrying plenty of words for the size gate\n\
                      # and a second real line\n";

        let extracted = blocks("a.py", source);

        assert_eq!(extracted.len(), 1, "got {extracted:?}");
        assert_eq!((extracted[0].line_start, extracted[0].line_end), (2, 3));
        assert!(
            !extracted[0].normalized.contains("usr bin env"),
            "a BOM let the shebang into the run: {}",
            extracted[0].normalized
        );
    }

    // Fails if extraction re-spells the marker grammar in either direction, including excluding
    // `is_near_miss` lines.
    #[test]
    fn a_comment_is_excluded_as_a_marker_exactly_when_the_marker_parser_accepts_it() {
        // Eight words per line, so only block boundaries are under test.
        let prose = "# one two three four five six seven eight\n";
        let accepted = format!("# ! TPX001\n{prose}{prose}");
        let rejected = format!("{prose}# tooprolix: noqa\n{prose}");

        let excluded = extract(Path::new("a.py"), &accepted).expect("valid Python");
        let kept = extract(Path::new("a.py"), &rejected).expect("valid Python");

        assert_eq!(excluded.len(), 1, "{excluded:#?}");
        assert_eq!(
            (excluded[0].line_start, excluded[0].line_end),
            (2, 3),
            "a spelling the marker parser accepts was counted as prose"
        );
        assert!(
            !excluded[0].normalized.contains("tpx001"),
            "the marker's own words entered the block it excuses: {}",
            excluded[0].normalized
        );

        assert_eq!(
            kept.len(),
            1,
            "a non-marker split one comment run: {kept:#?}"
        );
        assert_eq!(
            (kept[0].line_start, kept[0].line_end),
            (1, 3),
            "a line the marker parser rejects was excluded anyway"
        );
        assert!(
            kept[0].normalized.contains("noqa"),
            "the 0.1.0 spelling was dropped from the prose it now belongs to: {}",
            kept[0].normalized
        );
    }

    #[test]
    fn the_opt_out_marker_branch_alone_keeps_the_marker_out() {
        let source = "# !TPX001\n\
                      # the first real comment line carrying plenty of words for the size gate\n\
                      # and a second real line\n";

        let extracted = blocks("a.py", source);

        assert_eq!(extracted.len(), 1, "got {extracted:?}");
        assert_eq!((extracted[0].line_start, extracted[0].line_end), (2, 3));
        assert!(
            !extracted[0].normalized.contains("tpx001"),
            "the opt-out marker leaked into the run: {}",
            extracted[0].normalized
        );
    }

    #[test]
    fn the_opt_out_marker_does_not_enlarge_a_one_line_block() {
        let suppressed = "# !TPX001\n\
                          # one line comment with quite a lot of words in it indeed\n";

        let extracted = blocks("a.py", suppressed);

        assert_eq!(extracted.len(), 1, "got {extracted:?}");
        assert_eq!((extracted[0].line_start, extracted[0].line_end), (2, 2));
        assert_eq!(extracted[0].size_words(), 12);
        assert!(!extracted[0].is_large_enough());
        assert!(!extracted[0].normalized.contains("tpx001"));
    }

    #[test]
    fn size_lines_does_not_underflow_on_an_inverted_span() {
        let block = ProseBlock {
            kind: ProseKind::Comment,
            path: PathBuf::from("a.py"),
            line_start: 5,
            line_end: 2,
            raw: String::new(),
            normalized: String::new(),
            narrative: String::new(),
            lone_summary: false,
            public_reference: false,
            code: None,
        };

        assert_eq!(block.size_lines(), 1);
    }

    #[test]
    fn the_encoding_cookie_branch_alone_keeps_the_cookie_out() {
        let source = "# -*- coding: utf-8 -*-\n\
                      # the first real comment line carrying plenty of words for the size gate\n\
                      # and a second real line\n";

        let extracted = blocks("a.py", source);

        assert_eq!(extracted.len(), 1, "got {extracted:?}");
        assert_eq!((extracted[0].line_start, extracted[0].line_end), (2, 3));
        assert!(
            !extracted[0].normalized.contains("coding utf 8"),
            "the encoding cookie leaked into the run: {}",
            extracted[0].normalized
        );
    }

    #[test]
    fn the_noqa_branch_alone_keeps_noqa_out() {
        let source = "# noqa: E501,F401\n\
                      # the first real comment line carrying plenty of words for the size gate\n\
                      # and a second real line\n";

        let extracted = blocks("a.py", source);

        assert_eq!(extracted.len(), 1, "got {extracted:?}");
        assert_eq!((extracted[0].line_start, extracted[0].line_end), (2, 3));
        assert!(
            !extracted[0].normalized.contains("noqa"),
            "the noqa pragma leaked into the run: {}",
            extracted[0].normalized
        );
    }

    #[test]
    fn the_type_comment_branch_alone_keeps_type_comments_out() {
        let source = "# type: ignore[assignment]\n\
                      # the first real comment line carrying plenty of words for the size gate\n\
                      # and a second real line\n";

        let extracted = blocks("a.py", source);

        assert_eq!(extracted.len(), 1, "got {extracted:?}");
        assert_eq!((extracted[0].line_start, extracted[0].line_end), (2, 3));
        assert!(
            !extracted[0].normalized.contains("ignore assignment"),
            "the type comment leaked into the run: {}",
            extracted[0].normalized
        );
    }

    // Its value, as Python and `help()` have it, not its spelling.
    #[test]
    fn a_docstring_is_counted_by_its_value() {
        for (spelling, words) in [
            (r#""""one.\n\ntwo.""""#, 2),
            (r#"("pyt" "hon code")"#, 2),
            (r#"r"one\ntwo""#, 2),
        ] {
            let extracted = blocks("a.py", &format!("{spelling}\n"));

            assert_eq!(extracted[0].size_words(), words, "{spelling}");
        }
    }

    // A type comment is lower-case and `noqa` a whole word; anything else is a sentence, and dropping
    // it hides its volume.
    #[test]
    fn prose_that_resembles_a_pragma_is_kept() {
        let kept = |comment: &str| !blocks("a.py", &format!("x = 1\n{comment}\n")).is_empty();

        for prose in [
            "# Type: the kind of ledger entry",
            "# noqa_rules are useful",
        ] {
            assert!(kept(prose), "{prose} was dropped as a pragma");
        }
        for pragma in ["# noqa", "#NoQA:E501", "# noqa E501", "# type:ignore"] {
            assert!(!kept(pragma), "{pragma} was kept as prose");
        }
    }

    // Glued, the four lines would pass the size floor, so a missing exclusion leaks.
    #[test]
    fn a_file_of_only_pragma_comments_yields_no_blocks() {
        let source = "#!/usr/bin/env python3\n\
                      # -*- coding: utf-8 -*-\n\
                      # noqa: E501,F401\n\
                      # type: ignore[assignment]\n";

        let extracted = blocks("a.py", source);

        assert!(extracted.is_empty(), "got {extracted:?}");
    }

    #[test]
    fn a_trailing_comment_is_not_glued_to_the_following_comment_run() {
        let source = "x = 1  # trailing prose with a good number of words in it right here\n\
                      # own line comment number one carrying plenty of words for the gate\n\
                      # own line comment number two\n";

        let extracted = blocks("a.py", source);

        assert_eq!(extracted.len(), 2, "got {extracted:?}");
        assert_eq!((extracted[0].line_start, extracted[0].line_end), (1, 1));
        assert_eq!((extracted[1].line_start, extracted[1].line_end), (2, 3));
        assert!(
            !extracted[1].normalized.contains("trailing"),
            "the trailing comment leaked into the own-line run: {}",
            extracted[1].normalized
        );
    }

    #[test]
    fn a_trailing_comment_is_its_own_one_line_block() {
        let source = "x = 1  # why this is one\n\
                      # an own-line note\n\
                      y = 2\n";

        let extracted = blocks("a.py", source);

        let addresses: Vec<(usize, usize, &str)> = extracted
            .iter()
            .map(|block| (block.line_start, block.line_end, block.normalized.as_str()))
            .collect();
        assert_eq!(
            addresses,
            vec![(1, 1, "why this is one"), (2, 2, "an own line note")]
        );
        assert!(
            extracted
                .iter()
                .all(|block| block.kind == ProseKind::Comment)
        );
    }

    #[test]
    fn a_trailing_directive_or_marker_is_not_a_block() {
        let source =
            "import os  # noqa: F401\nx = 1  # type: ignore[assignment]\ny = 2  # !TPX001\n";

        assert!(blocks("a.py", source).is_empty());
    }

    // The own-line side is `new_tool_directive_prefixes_do_not_hide_comment_volume` in
    // `tests/cli.rs`.
    #[test]
    fn a_trailing_tool_directive_is_not_a_block() {
        for directive in [
            "# pragma: no cover",
            "# pragma: no cover - optional extra",
            "# PRAGMA NO COVER",
            "# fmt: skip",
            "# fmt:skip",
            "# ty: ignore[unresolved-import]",
            "# pyright: ignore[reportAttributeAccessIssue]",
            "# mypy: ignore-errors",
            "# nosec",
            "# nosec B101",
            "# ruff: noqa: E501",
            "# isort: skip",
            "# pylint: disable=invalid-name",
            "# !TWK004",
            "#!TWK004",
            "# !TWK004: the sums are never equal",
            "# !TWK004 !TWK005: why",
            "# !TWK004, !TWK005",
            "# !TWK004;why",
            "# !TWK004(why)",
            "# !TWK004# why",
        ] {
            let source = format!("x = 1  {directive}\n");

            assert!(blocks("a.py", &source).is_empty(), "{directive}");
        }
    }

    // A mistyped marker switches nothing off in tooweak, so it is reported. Words before a marker are prose.
    #[test]
    fn prose_that_resembles_a_tooweak_marker_is_kept() {
        for prose in [
            "# TWK004 is off here",
            "# !TWK",
            "# !TWKxyz is a name",
            "# !TWK4",
            "# !TWK0041",
            "# !TWK004x",
            "# !TWK004_old",
            "# !TWK004/1",
            "# !TWK004-1",
            "# !twk004",
            "# see !TWK004",
            "# !HTTP2 is mandatory",
        ] {
            let source = format!("x = 1  {prose}\n");

            assert_eq!(blocks("a.py", &source).len(), 1, "{prose}");
        }
    }

    // Volume still counts the directive: `new_tool_directive_prefixes_do_not_hide_comment_volume`.
    #[test]
    fn an_own_line_tool_directive_is_not_compared() {
        let note = "import pytest\n\
                    # The imports stay below importorskip so old environments skip cleanly,\n\
                    # and the tests reach the protected helpers by design.\n";

        let with = blocks(
            "a.py",
            &format!("{note}# pylint: disable=wrong-import-position\n# !TWK004: why\nimport os\n"),
        );
        let without = blocks("b.py", &format!("{note}import os\n"));

        assert_eq!(with[0].narrative, without[0].narrative);
        assert!(
            with[0].is_comparable(),
            "the two lines of prose still count"
        );
    }

    // A docstring line is text, whatever it starts with: only a comment can be a directive.
    #[test]
    fn a_docstring_keeps_its_directive_shaped_lines() {
        let source = "def f():\n    \"\"\"Explain how this module silences one lint rule.\n\n    \
                      # pylint: disable=invalid-name\n    \"\"\"\n";

        let extracted = blocks("a.py", source);

        assert!(
            extracted[0].narrative.contains("pylint"),
            "{}",
            extracted[0].narrative
        );
    }

    #[test]
    fn a_tool_directive_needs_its_whole_word_and_a_trailing_position() {
        let source =
            "x = 1  # pragmatic choice\ny = 2  # pragma_table is required\n# pragma: no cover\n";

        let lines: Vec<usize> = blocks("a.py", source)
            .iter()
            .map(|block| block.line_start)
            .collect();

        assert_eq!(lines, vec![1, 2, 3]);
    }

    #[test]
    fn code_between_two_comment_runs_splits_them() {
        let source = "# the first run of comment lines with enough words to be kept\n\
                      # and a second line\n\
                      x = 1\n\
                      # the second run of comment lines with enough words to be kept\n\
                      # and its own second line\n";

        let extracted = blocks("a.py", source);

        assert_eq!(extracted.len(), 2, "got {extracted:?}");
        assert_eq!((extracted[0].line_start, extracted[0].line_end), (1, 2));
        assert_eq!((extracted[1].line_start, extracted[1].line_end), (4, 5));
    }

    // Otherwise the volume limit could be dodged by pressing Enter.
    #[test]
    fn blank_lines_and_other_whitespace_do_not_end_a_comment_run() {
        let source = "# alpha beta gamma delta epsilon zeta\n\n   \n\t\n\u{c}\n\\\n# eta theta iota kappa lambda mu\r\n\r\n\\\r\n\\\r# nu xi omicron pi rho sigma\n";

        let extracted = blocks("a.py", source);

        assert_eq!(extracted.len(), 1, "got {extracted:?}");
        assert_eq!((extracted[0].line_start, extracted[0].line_end), (1, 11));
        assert_eq!(extracted[0].size_words(), 18);
        assert_eq!(
            extracted[0].raw,
            "# alpha beta gamma delta epsilon zeta\n\n   \n\t\n\u{c}\n\\\n# eta theta iota kappa lambda mu\r\n\r\n\\\r\n\\\r# nu xi omicron pi rho sigma"
        );
    }

    // Dropped pragmas and the marker still leave their bytes in the gap.
    #[test]
    fn code_a_pragma_or_a_marker_between_comment_runs_still_ends_the_run() {
        for separator in [
            "x = 1",
            "x = 1  # a trailing note about that one statement",
            "# noqa: E501,F401",
            "# type: ignore[assignment]",
            "# !TPX001",
        ] {
            let source = format!(
                "# alpha beta gamma delta epsilon zeta\n\n{separator}\n\n# eta theta iota kappa lambda mu\n"
            );

            // The trailing separator is its own block on line 3.
            let extracted: Vec<ProseBlock> = blocks("a.py", &source)
                .into_iter()
                .filter(|block| block.line_start != 3)
                .collect();

            assert_eq!(extracted.len(), 2, "{separator}: {extracted:?}");
            assert_eq!(
                (extracted[0].line_start, extracted[0].line_end),
                (1, 1),
                "{separator}"
            );
            assert_eq!(
                (extracted[1].line_start, extracted[1].line_end),
                (5, 5),
                "{separator}"
            );
            assert_eq!(extracted[0].size_words(), 6, "{separator}");
            assert_eq!(extracted[1].size_words(), 6, "{separator}");
        }
    }

    #[test]
    fn a_string_after_the_first_statement_is_not_a_docstring() {
        let source = "import os\n\n\"\"\"\nNot a docstring, because the import came first, and\nthis text is long enough to pass both halves.\n\"\"\"\n";

        let extracted = blocks("a.py", source);

        assert!(extracted.is_empty(), "got {extracted:?}");
    }

    // Four lines and over eight words, so the size floor cannot mask a leak.
    #[test]
    fn a_non_string_first_statement_is_not_a_docstring() {
        let source = "[\n\
                      \x20   \"the first configured retry policy name\",\n\
                      \x20   \"the second configured retry policy name\",\n\
                      ]\n";

        let extracted = blocks("a.py", source);

        assert!(extracted.is_empty(), "got {extracted:?}");
    }

    // No "call it twice and compare" test: `extract` is pure, so that one cannot fail.
    #[test]
    fn blocks_are_ordered_by_line() {
        let extracted = blocks("tests/fixtures/extract/sample.py", SAMPLE_PY);

        assert!(
            extracted.len() > 1,
            "ordering over 0 or 1 blocks is vacuous; got {extracted:?}"
        );
        let lines: Vec<usize> = extracted.iter().map(|block| block.line_start).collect();
        let mut sorted = lines.clone();
        sorted.sort_unstable();
        assert_eq!(lines, sorted, "got {extracted:?}");
    }

    #[test]
    fn invalid_python_is_an_error_not_an_empty_result() {
        let error = extract(Path::new("a.py"), "def broken(:\n")
            .expect_err("the fixture is not valid Python");

        assert!(
            error.to_string().contains("could not parse Python source"),
            "got: {error}"
        );
    }

    #[test]
    fn a_path_that_is_not_python_is_an_error() {
        for path in ["notes.txt", "Makefile", "config.json", "script.pyi"] {
            let error = extract(
                Path::new(path),
                "# a comment carrying quite a few words indeed\n",
            )
            .expect_err("only *.py is read");

            assert!(
                error.to_string().contains("not a source"),
                "{path}: got {error}"
            );
        }
    }

    #[test]
    fn a_google_section_takes_its_indented_body_with_it() {
        let docstring = "\"\"\"Execute a task with the agent.\n\n\
                         Args:\n\
                         \x20   task: Task to execute.\n\
                         \x20   context: Context to execute the task in.\n\n\
                         Returns:\n\
                         \x20   Output of the agent\n\n\
                         Raises:\n\
                         \x20   TimeoutError: If execution exceeds the maximum execution time.\n\
                         \x20   ValueError: If the max execution time is not a positive integer.\n\
                         \"\"\"";

        let kept = narrative(docstring);

        assert_eq!(kept, "execute a task with the agent");
        assert!(
            normalize(docstring).contains("timeouterror"),
            "the fixture must carry the sections the assertion says are gone"
        );
    }

    #[test]
    fn a_sphinx_field_takes_its_continuation_lines_but_a_role_is_narrative() {
        let docstring = "r\"\"\"Sends a POST request.\n\n\
                         :param url: URL for the new :class:`Request` object.\n\
                         :param data: (optional) Dictionary, list of tuples, bytes, or file-like\n\
                         \x20   object to send in the body of the :class:`Request`.\n\
                         :return: :class:`Response <Response>` object\n\
                         :rtype: requests.Response\n\
                         \"\"\"";
        let role_only = ":class:`Response` is returned whenever the server answers at all.";

        assert_eq!(narrative(docstring), "r sends a post request");
        assert_eq!(narrative(role_only), normalize_comparable(role_only));
    }

    // `NumPy` is nearly absent from the corpus, so this test is the branch's only defence.
    #[test]
    fn a_numpy_section_is_recognised_by_its_underline_and_only_by_it() {
        let underlined = "\"\"\"Summarise the run.\n\n\
                          Parameters\n\
                          ----------\n\
                          config : Mapping\n\
                          \x20   The configuration to summarise.\n\n\
                          Notes\n\
                          -----\n\
                          The summary is advisory only.\n\
                          \"\"\"";
        let unmarked = "\"\"\"Summarise the run.\n\n\
                        Parameters\n\
                        config : Mapping\n\
                        \"\"\"";

        // `Notes` is not in the closed list.
        assert_eq!(
            narrative(underlined),
            "summarise the run notes the summary is advisory only"
        );
        assert_eq!(narrative(unmarked), normalize_comparable(unmarked));
    }

    #[test]
    fn a_fenced_block_and_a_doctest_are_not_narrative_but_the_output_is() {
        let fenced = "\"\"\"Returns a schema that matches a float value.\n\n\
                      ```py\n\
                      schema = core_schema.float_schema(le=0.8)\n\
                      ```\n\
                      \"\"\"";
        // The `...` line is the only thing that pins the PS2 arm of the doctest branch.
        let doctest = "\"\"\"Get a checkpoint tuple from the database.\n\n\
                       Examples:\n\
                       \x20   >>> config = {\n\
                       \x20   ...     \"thread_id\": \"1\",\n\
                       \x20   ... }\n\
                       \x20   >>> print(checkpoint_tuple)\n\
                       \x20   CheckpointTuple(...)\n\
                       \"\"\"";

        // Printed `Args:` must not turn the explanation below into a parameter table.
        let printing_a_section_header = "\"\"\"Do the thing.\n\n\
                                         >>> print_contract()\n\
                                         Args:\n\
                                         \x20   the caller keeps ownership of the buffer.\n\
                                         \"\"\"";

        assert_eq!(
            narrative(fenced),
            "returns a schema that matches a float value"
        );
        assert_eq!(
            narrative(doctest),
            "get a checkpoint tuple from the database examples checkpointtuple"
        );
        assert_eq!(
            narrative(printing_a_section_header),
            "do the thing args the caller keeps ownership of the buffer",
            "the output of a doctest was re-parsed as a section"
        );
    }

    // Every new branch of [`narrative`] adds its malformed shape here: dropping too much text
    // silently deletes a finding.
    #[test]
    fn a_malformed_or_unrecognised_construct_leaves_the_narrative_unchanged() {
        // (what it is, the fixture).
        let cases = [
            (
                "a section header outside the closed list",
                "\"\"\"Do the thing.\n\n\
                 Note:\n\
                 \x20   The caller keeps ownership of the buffer.\n\
                 \"\"\"",
            ),
            (
                "a header that is nearly, but not, one from the list",
                "\"\"\"Do the thing.\n\n\
                 Arguments:\n\
                 \x20   buffer: the caller keeps ownership.\n\
                 \"\"\"",
            ),
            (
                "a fence that is never closed",
                "\"\"\"Do the thing.\n\n\
                 ```py\n\
                 never_closed = True\n\
                 \"\"\"",
            ),
            (
                "a NumPy underline shorter than its header",
                "\"\"\"Do the thing.\n\n\
                 Parameters\n\
                 ---\n\
                 The caller keeps ownership of the buffer, which is the whole contract here.\n\
                 \"\"\"",
            ),
            (
                "a NumPy underline longer than its header",
                "\"\"\"Do the thing.\n\n\
                 Returns\n\
                 ------------\n\
                 The caller keeps ownership of the buffer, which is the whole contract here.\n\
                 \"\"\"",
            ),
            (
                "a reST role on one line, which is a cross-reference and not a field entry",
                "\"\"\"Do the thing.\n\n\
                 :return:`the buffer` is handed back with ownership, which is the whole contract.\n\
                 \"\"\"",
            ),
            (
                "a `>>>` with no blank after it, which `doctest` itself rejects",
                "\"\"\"Do the thing.\n\n\
                 >>>The caller keeps ownership of the buffer, which is the whole contract here.\n\
                 \"\"\"",
            ),
            (
                "a field name carrying an argument the reST field does not take",
                "\"\"\"Do the thing.\n\n\
                 :return policy: the caller keeps ownership of the buffer, the whole contract here.\n\
                 \"\"\"",
            ),
            // A blockquote `>` must never read as a doctest prompt.
            (
                "a Markdown blockquote, whose `>` is prose and not a `doctest` prompt",
                "\"\"\"Do the thing.\n\n\
                 > The caller keeps ownership of the buffer, which is the whole contract here.\n\
                 \"\"\"",
            ),
        ];

        // Every row, not the first failing one.
        let swallowed: Vec<&str> = cases
            .into_iter()
            .filter(|(_, text)| narrative(text) != normalize_comparable(text))
            .map(|(what, _)| what)
            .collect();

        assert!(
            swallowed.is_empty(),
            "the parser swallowed narrative on {} of {} shapes: {swallowed:#?}",
            swallowed.len(),
            cases.len()
        );
    }

    #[test]
    fn a_form_feed_resets_the_column_so_the_paragraph_after_it_is_narrative() {
        // A genuine `Args:` section, then a paragraph indented with a tab and a form feed.
        let text = "\"\"\"Do the thing.\n\n\
                    \x20   Args:\n\
                    \x20       buffer: a knob\n\n\
                    \t\x0cThe caller keeps ownership of the buffer, which is the whole contract.\n\
                    \"\"\"";

        let narrative = narrative(text);

        assert!(
            !narrative.contains("knob"),
            "the parameter table survived: {narrative}"
        );
        assert!(
            narrative.contains("the caller keeps ownership of the buffer"),
            "the form-feed paragraph was swallowed into the section body: {narrative}"
        );
    }

    #[test]
    fn a_tab_indented_section_body_is_scaffolding_like_a_space_indented_one() {
        // The same docstring twice, differing only in how the entry is indented.
        let tabbed = "\"\"\"Update a webhook entry based on project_id or group_id.\n\n\
                      \x20   Args:\n\
                      \twebhook: object containing the updated fields and either project_id\n\
                      \tor group_id as the identifier.\n\
                      \x20   \"\"\"";
        let spaced = "\"\"\"Update a webhook entry based on project_id or group_id.\n\n\
                      \x20   Args:\n\
                      \x20       webhook: object containing the updated fields and either project_id\n\
                      \x20       or group_id as the identifier.\n\
                      \x20   \"\"\"";

        let expected = "update a webhook entry based on project id or group id";
        assert_eq!(narrative(spaced), expected, "the control must strip");
        assert_eq!(
            narrative(tabbed),
            expected,
            "the tab-indented entry survived"
        );
    }

    #[test]
    fn a_comment_run_is_narrative_in_full() {
        // Every marker the grammar knows, behind a `#`.
        let run = "# Args:\n\
                   #     the retry budget here is deliberately small\n\
                   # :param timeout: and that matters, because the upstream\n\
                   # >>> service rate limits us on every fourth call\n";

        assert_eq!(narrative(run), normalize_comparable(run));
    }
}
