//! Prose volume: one block of prose longer than the repository allows.
//!
//! `TPX001` is a comment run over [`Limits::comment_max_volume`], `TPX002` a docstring over
//! [`Limits::docstring_max_volume`]. Limits count normalised words ([`ProseBlock::size_words`]),
//! never lines, so whatever renders a limit must name the unit. Punctuation counts as a separator:
//! `path/to/file.py:42` is five words. A block of exactly the limit is silent: `max` is the
//! largest allowed size, as in ruff's `max-complexity`.
//!
//! The docstring default (200) was chosen by the price of false positives, the comment default (100)
//! by blind labels (`docs/rules-and-configuration.md`); comments are shorter, so their limit is
//! lower.
//!
//! Renderers must name the opt-out marker as the remedy, or splitting a docstring becomes the
//! cheap way to go green; a block that is also in a `TPX003` cluster yields both findings.

use std::fmt;

use crate::extract::{ProseBlock, ProseKind, write_address};

/// Default for [`Limits::docstring_max_volume`], in normalised words (`TPX002`).
pub const DEFAULT_DOCSTRING_MAX_VOLUME: usize = 200;

/// Default for [`Limits::comment_max_volume`], in normalised words (`TPX001`).
pub const DEFAULT_COMMENT_MAX_VOLUME: usize = 100;

/// The largest prose block, in normalised words, each kind may carry without a finding.
///
/// Fields mirror the `[tool.tooprolix]` keys. Not `#[non_exhaustive]`: the CLI builds it with a
/// struct literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Largest allowed comment run, in normalised words. Above it, `TPX001`.
    pub comment_max_volume: usize,
    /// Largest allowed docstring, in normalised words. Above it, `TPX002`.
    pub docstring_max_volume: usize,
}

impl Default for Limits {
    /// The corpus-measured defaults.
    fn default() -> Self {
        Self {
            comment_max_volume: DEFAULT_COMMENT_MAX_VOLUME,
            docstring_max_volume: DEFAULT_DOCSTRING_MAX_VOLUME,
        }
    }
}

impl Limits {
    // Keep findings and marker diagnostics on the same volume eligibility policy.
    pub(crate) fn exceeds(self, kind: ProseKind, words: usize) -> bool {
        let max_volume = self.max_volume(kind);
        // `0` bans the kind, and `# ---` is a comment of no words.
        max_volume == 0 || words > max_volume
    }

    /// The limit that applies to `kind`, in normalised words.
    ///
    /// The only kind-to-limit mapping; a second `match` elsewhere can drift.
    #[must_use]
    pub const fn max_volume(self, kind: ProseKind) -> usize {
        match kind {
            ProseKind::Comment => self.comment_max_volume,
            ProseKind::Docstring => self.docstring_max_volume,
        }
    }
}

/// One finding: one block of prose longer than its kind is allowed to be.
///
/// Not a [`crate::detect::duplicate::Cluster`]: a cluster always has two or more members.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Overrun<'a> {
    /// The block itself; address and kind are read from it, never copied.
    pub block: &'a ProseBlock,
    /// [`ProseBlock::size_words`] of [`Self::block`], stored so the rendered number is the one
    /// compared.
    pub words: usize,
    /// The limit [`Self::words`] exceeded, in normalised words.
    pub max_volume: usize,
}

impl fmt::Display for Overrun<'_> {
    /// A one-line rendering for tests and diagnostics, not the user-facing line.
    ///
    /// The normalised text is in the sort key but not rendered: findings only the text separates
    /// render identically, so their order cannot change the bytes.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_address(
            formatter,
            &self.block.path.display(),
            self.block.line_start,
            self.block.line_end,
        )?;
        write!(
            formatter,
            ": {} prose volume ({} words > max {}, {} lines)",
            self.block.kind.as_str(),
            self.words,
            self.max_volume,
            self.block.size_lines(),
        )
    }
}

/// Everything one volume scan produced.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Report<'a> {
    /// The findings, ordered by `ProseBlock::coordinates` and then normalised text. Two findings
    /// at one address are both kept.
    pub overruns: Vec<Overrun<'a>>,
}

/// Every block longer than `limits` allows its kind to be, sorted.
///
/// `blocks` is what [`crate::extract::extract`] produced. A block of exactly `max_volume` words
/// is not a finding.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// use tooprolix::detect::volume::{Limits, volume};
/// use tooprolix::extract::extract;
///
/// // 202 normalised words in a module docstring, against a default limit of 200.
/// let source = format!("\"\"\"Overview.\n{}\"\"\"\n", "word ".repeat(201));
/// let blocks = extract(Path::new("api.py"), &source)?;
///
/// let report = volume(&blocks, Limits::default());
/// assert_eq!(report.overruns.len(), 1);
/// assert_eq!(report.overruns[0].words, 202);
/// assert_eq!(report.overruns[0].max_volume, 200);
///
/// // The same blocks under a limit this repository raised for itself: silence.
/// let relaxed = Limits { docstring_max_volume: 500, ..Limits::default() };
/// assert!(volume(&blocks, relaxed).overruns.is_empty());
/// # Ok::<(), tooprolix::Error>(())
/// ```
#[must_use]
pub fn volume<'a>(blocks: &'a [ProseBlock], limits: Limits) -> Report<'a> {
    let mut overruns: Vec<Overrun<'a>> = blocks
        .iter()
        .filter_map(|block| {
            let max_volume = limits.max_volume(block.kind);
            let words = block.size_words();
            limits.exceeds(block.kind, words).then_some(Overrun {
                block,
                words,
                max_volume,
            })
        })
        .collect();

    // Sorted so the output is a function of the input set; the text breaks coordinate ties.
    overruns.sort_by(|left, right| {
        (left.block.coordinates(), &left.block.normalized)
            .cmp(&(right.block.coordinates(), &right.block.normalized))
    });
    Report { overruns }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        DEFAULT_COMMENT_MAX_VOLUME, DEFAULT_DOCSTRING_MAX_VOLUME, Limits, Overrun, volume,
    };
    use crate::extract::{ProseKind, extract};

    /// A module docstring of exactly `words` normalised words, across two physical lines.
    fn docstring_of(words: usize) -> String {
        let body: Vec<String> = (1..=words).map(|index| format!("w{index}")).collect();
        format!("\"\"\"{}\n{}\"\"\"\n", body[0], body[1..].join(" "))
    }

    /// An own-line comment run of exactly `words` normalised words, across two physical lines.
    fn comment_of(words: usize) -> String {
        let body: Vec<String> = (1..=words).map(|index| format!("w{index}")).collect();
        format!("# {}\n# {}\n", body[0], body[1..].join(" "))
    }

    fn blocks_of(path: &str, source: &str) -> Vec<crate::extract::ProseBlock> {
        extract(Path::new(path), source).expect("the fixture is valid Python")
    }

    fn rendered(found: &[Overrun<'_>]) -> String {
        found
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Names the numbers, so a drift reports as one changed constant.
    #[test]
    fn the_default_limits_are_the_measured_constants() {
        // Arrange / Act
        let limits = Limits::default();

        assert_eq!(limits.docstring_max_volume, 200);
        assert_eq!(limits.comment_max_volume, 100);
        assert_eq!(limits.docstring_max_volume, DEFAULT_DOCSTRING_MAX_VOLUME);
        assert_eq!(limits.comment_max_volume, DEFAULT_COMMENT_MAX_VOLUME);
    }

    /// Sizes are literals, not the constant, so a drifted limit fails here.
    #[test]
    fn a_docstring_of_exactly_the_limit_is_silent() {
        let blocks = blocks_of("api.py", &docstring_of(200));
        assert_eq!(blocks[0].size_words(), 200, "the fixture must be exact");

        let report = volume(&blocks, Limits::default());

        assert!(
            report.overruns.is_empty(),
            "200 words is the maximum ALLOWED, not the smallest flagged: {:?}",
            report.overruns
        );
    }

    #[test]
    fn a_docstring_one_word_over_the_limit_is_a_finding() {
        let blocks = blocks_of("api.py", &docstring_of(201));
        assert_eq!(blocks[0].size_words(), 201, "the fixture must be exact");

        let report = volume(&blocks, Limits::default());

        assert_eq!(report.overruns.len(), 1);
        assert_eq!(report.overruns[0].block.kind, ProseKind::Docstring);
        assert_eq!(report.overruns[0].words, 201);
        assert_eq!(report.overruns[0].max_volume, 200);
    }

    /// The prefix of `r"""` made a raw docstring of exactly the limit a finding, and a comment
    /// between the parts of a joined docstring counted as its words.
    #[test]
    fn only_the_words_of_a_docstring_are_counted() {
        for source in [
            "\"\"\"one two three\"\"\"",
            "r\"\"\"one two three\"\"\"",
            "U'one two three'",
            "(\"one two\"  # a note on the join\n R\" three\")",
        ] {
            let blocks = extract(Path::new("api.py"), source).expect("the source is valid Python");
            let docstring = blocks
                .iter()
                .find(|block| block.kind == ProseKind::Docstring)
                .expect("the source opens with a docstring");

            assert_eq!(docstring.size_words(), 3, "{source}");
        }
    }

    #[test]
    fn a_comment_of_exactly_the_limit_is_silent() {
        let blocks = blocks_of("api.py", &comment_of(100));
        assert_eq!(blocks[0].size_words(), 100, "the fixture must be exact");

        let report = volume(&blocks, Limits::default());

        assert!(
            report.overruns.is_empty(),
            "100 words is the maximum ALLOWED for a comment run: {:?}",
            report.overruns
        );
    }

    #[test]
    fn a_comment_one_word_over_the_limit_is_a_finding() {
        let blocks = blocks_of("api.py", &comment_of(101));
        assert_eq!(blocks[0].size_words(), 101, "the fixture must be exact");

        let report = volume(&blocks, Limits::default());

        assert_eq!(report.overruns.len(), 1);
        assert_eq!(report.overruns[0].block.kind, ProseKind::Comment);
        assert_eq!(report.overruns[0].words, 101);
        assert_eq!(report.overruns[0].max_volume, 100);
    }

    /// 175 words sits between the two limits, so swapping them inverts the result.
    #[test]
    fn the_two_limits_are_not_interchangeable() {
        let mut blocks = blocks_of("doc.py", &docstring_of(175));
        blocks.extend(blocks_of("cmt.py", &comment_of(175)));

        let report = volume(&blocks, Limits::default());

        assert_eq!(
            report.overruns.len(),
            1,
            "at 175 words only the comment is over its own limit: {:?}",
            report.overruns
        );
        assert_eq!(report.overruns[0].block.kind, ProseKind::Comment);
        assert_eq!(report.overruns[0].block.path, Path::new("cmt.py"));
    }

    #[test]
    fn the_limits_are_read_from_the_argument() {
        let blocks = blocks_of("api.py", &docstring_of(175));
        let strict = Limits {
            docstring_max_volume: 100,
            ..Limits::default()
        };
        let relaxed = Limits {
            docstring_max_volume: 1000,
            ..Limits::default()
        };

        let under_strict = volume(&blocks, strict);
        let under_relaxed = volume(&blocks, relaxed);

        assert_eq!(
            under_strict.overruns.len(),
            1,
            "a lowered limit was ignored"
        );
        assert_eq!(under_strict.overruns[0].max_volume, 100);
        assert!(
            under_relaxed.overruns.is_empty(),
            "a raised limit was ignored: {:?}",
            under_relaxed.overruns
        );
    }

    #[test]
    fn a_canonical_short_docstring_is_silent() {
        let source = "\"\"\"Return the parsed config.\n\nRaises ValueError when the file is not TOML.\n\"\"\"\n";
        let blocks = blocks_of("config.py", source);
        assert!(
            !blocks.is_empty(),
            "the fixture must produce a block at all"
        );

        let report = volume(&blocks, Limits::default());

        assert!(
            report.overruns.is_empty(),
            "short canonical prose is not a finding: {:?}",
            report.overruns
        );
    }

    /// Path, size and limit orders all disagree with the expected order, and two `dup.py` blocks
    /// differ only in text, so every coarser sort key fails.
    ///
    /// No "call twice and compare": `volume` is pure, so that passes even with a wrong sort.
    #[test]
    fn the_output_is_a_function_of_the_input_set() {
        let mut blocks = blocks_of("c.py", &comment_of(160));
        blocks.extend(blocks_of("a.py", &docstring_of(300)));
        blocks.extend(blocks_of("dup.py", &docstring_of(230)));
        blocks.extend(blocks_of("b.py", &comment_of(160)));
        blocks.extend(blocks_of("dup.py", &docstring_of(210)));
        blocks.extend(blocks_of("c.py", &docstring_of(220)));

        let forwards = rendered(&volume(&blocks, Limits::default()).overruns);
        let mut reversed = blocks.clone();
        reversed.reverse();
        let backwards = rendered(&volume(&reversed, Limits::default()).overruns);
        let mut rotated_input = blocks.clone();
        rotated_input.rotate_left(1);
        let rotated = rendered(&volume(&rotated_input, Limits::default()).overruns);

        assert_eq!(
            forwards,
            "a.py:1-2: docstring prose volume (300 words > max 200, 2 lines)\n\
             b.py:1-2: comment prose volume (160 words > max 100, 2 lines)\n\
             c.py:1-2: docstring prose volume (220 words > max 200, 2 lines)\n\
             c.py:1-2: comment prose volume (160 words > max 100, 2 lines)\n\
             dup.py:1-2: docstring prose volume (210 words > max 200, 2 lines)\n\
             dup.py:1-2: docstring prose volume (230 words > max 200, 2 lines)",
            "the output must be ordered by coordinate and then by normalised text, and must carry \
             the unit"
        );
        assert_eq!(forwards.lines().count(), 6, "the probe must not be empty");
        assert_eq!(
            forwards, backwards,
            "reversing the input changed the output"
        );
        assert_eq!(forwards, rotated, "rotating the input changed the output");
    }
}
