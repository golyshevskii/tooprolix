//! Rule codes and the per-block opt-out marker.
//!
//! # The codes
//!
//! | code | rule | shape of the finding |
//! |---|---|---|
//! | `TPX001` | a comment run longer than its word limit | one block |
//! | `TPX002` | a docstring longer than its word limit | one block |
//! | `TPX003` | one explanation repeated across blocks | a cluster of blocks |
//!
//! The codes are frozen into the JSON schema and into every marker users write.
//!
//! # The opt-out marker
//!
//! ```python
//! # !TPX002
//! """A docstring that earns its length."""
//! ```
//!
//! The marker is a comment on the physical line immediately above the block it silences.
//!
//! ```python
//! # !TPX002                          silence one rule
//! # !TPX001,TPX002                   several
//! # !TPX*                            every rule on this block
//! # !TPX002 the table below is the contract   a reason, after the codes
//! ```
//!
//! * The space after `#` is required, so a shebang is never a marker.
//! * The directive must start with `TPX*` or `TPX` plus digits; anything else (`# !important`,
//!   `# !HTTP2`) is an ordinary comment, so English cannot silence a block.
//! * Only a comma separates codes. The list ends at the first space; the rest is a reason.
//! * `TPX*` is a literal, not a glob. Squashed codes (`TPX001TPX002`) are not split.
//! * No `noqa`: `ruff check --fix` deletes `noqa` comments naming codes it does not know
//!   (`tests/ruff_compatibility.rs`).
//!
//! An unknown code in a marker warns and silences nothing; in [`crate::config`] it exits 2. A line
//! that aimed at a marker and missed (e.g. the 0.1.0 `# tooprolix: noqa`) is reported by
//! [`is_near_miss`]. No token meant as a code may widen a marker's scope.

use crate::extract::ProseKind;

/// One shipping rule, and the single owner of its `TPX` code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Rule {
    /// `TPX001` — a comment run longer than [`crate::detect::volume::Limits::comment_max_volume`].
    CommentVolume,
    /// `TPX002` — a docstring longer than [`crate::detect::volume::Limits::docstring_max_volume`].
    DocstringVolume,
    /// `TPX003` — one explanation repeated across two or more blocks.
    DuplicateProse,
}

impl Rule {
    /// Every rule that ships, in code order: the single list of which codes exist.
    pub const ALL: [Self; 3] = [
        Self::CommentVolume,
        Self::DocstringVolume,
        Self::DuplicateProse,
    ];

    /// The `TPX` code, as it appears in output, in `ignore` and in a marker.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::CommentVolume => "TPX001",
            Self::DocstringVolume => "TPX002",
            Self::DuplicateProse => "TPX003",
        }
    }

    /// The rule named by `code`, or `None` if no rule has that code.
    ///
    /// Exact upper-case match: a second spelling would give one config two meanings.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|rule| rule.code() == code)
    }

    /// The volume rule that applies to a block of `kind`.
    ///
    /// The only kind-to-code `match`; [`crate::detect::volume::Limits::max_volume`] owns the
    /// kind-to-limit half.
    #[must_use]
    pub const fn volume_for(kind: ProseKind) -> Self {
        match kind {
            ProseKind::Comment => Self::CommentVolume,
            ProseKind::Docstring => Self::DocstringVolume,
        }
    }
}

/// Every shipping code, comma separated, for diagnostics.
pub(crate) fn shipping_codes() -> String {
    Rule::ALL
        .iter()
        .map(|rule| rule.code())
        .collect::<Vec<_>>()
        .join(", ")
}

/// One row of the catalogue `tooprolix --rules` prints and `--help` embeds.
///
/// The fields are the columns of the table in `docs/rules-and-configuration.md` and the README;
/// a test compares them byte for byte. `status` is a label nothing branches on, so it stays a
/// string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Documented {
    /// The `TPX` code, as it appears in output and in a marker.
    pub code: &'static str,
    /// One line saying what the rule detects.
    pub description: &'static str,
    /// Whether the rule ships today.
    pub status: &'static str,
}

/// Each released rule's public text: the one source for `--help`, `--rules` and the documented
/// tables.
pub const CATALOGUE: [Documented; 3] = [
    Documented {
        code: "TPX001",
        description: "A comment run longer than its word limit",
        status: "Released",
    },
    Documented {
        code: "TPX002",
        description: "A docstring longer than its word limit",
        status: "Released",
    },
    Documented {
        code: "TPX003",
        description: "One explanation repeated across comments and docstrings, reported once with \
                      every place it appears",
        status: "Released",
    },
];

impl serde::Serialize for Rule {
    /// A rule is its code in JSON, never its Rust variant name.
    ///
    /// Hand-written so the code is spelled once, in [`Self::code`].
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

/// What one opt-out marker silences for the block below it.
///
/// The empty value silences nothing, which is what a block with no marker gets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Suppression {
    /// `TPX*` was named: every rule is silenced.
    all: bool,
    codes: Vec<Rule>,
    /// Code-shaped tokens that match no rule, kept so the caller can name them.
    unknown: Vec<String>,
}

impl Suppression {
    /// Whether this marker silences `rule`.
    #[must_use]
    pub fn silences(&self, rule: Rule) -> bool {
        self.all || self.codes.contains(&rule)
    }

    /// Codes the marker named that no rule answers to.
    #[must_use]
    pub fn unknown_codes(&self) -> &[String] {
        &self.unknown
    }
}

/// Reads the opt-out marker out of one physical source line, if that line is one.
///
/// Returns `None` for anything that is not a marker, including `#!TPX002` (no space), a bare
/// `# !`, and a directive that does not start with a code. [`is_near_miss`] reports the ones that
/// were aiming at a marker.
///
/// # Examples
///
/// ```
/// use tooprolix::rules::{Rule, parse_marker};
///
/// let marker = parse_marker("    # !TPX002").expect("this is a marker");
/// assert!(marker.silences(Rule::DocstringVolume));
/// assert!(!marker.silences(Rule::DuplicateProse));
///
/// // `TPX*` is the one blanket token, and it is a literal — not a glob.
/// assert!(parse_marker("# !TPX*").expect("blanket marker").silences(Rule::CommentVolume));
///
/// assert_eq!(parse_marker("# an ordinary comment"), None);
/// assert_eq!(parse_marker("#!/usr/bin/env python"), None);
///
/// // A directive that names nothing of code shape is prose, not a marker that silences nothing.
/// assert_eq!(parse_marker("# !important: never cache this response"), None);
/// ```
#[must_use]
pub fn parse_marker(line: &str) -> Option<Suppression> {
    // `#`, whitespace, `!`: without the space a shebang would be a marker. No byte indexing: a
    // slice inside a multibyte char panics (exit 101).
    let directive = comment_body(line)?
        .strip_prefix(char::is_whitespace)?
        .trim_start()
        .strip_prefix('!')?;

    // The code list ends at the first whitespace; the rest is the author's reason.
    let list = code_list(directive)?;

    // The first token must be code shaped, or this is prose (`# !important: ...`). Cost:
    // `# !nonsense` is not reported as a typo; a shape test cannot tell typos from sentences.
    let first = tokens(list).next()?;
    if first != BLANKET && !is_code_shaped(first) {
        return None;
    }

    Some(collect_codes(list))
}

/// The text of `line` after its `#`, or `None` when `line` is not a comment.
///
/// Strips a BOM: `trim_start` keeps U+FEFF, and [`crate::extract`] already treats a BOM'd first
/// line as a comment.
fn comment_body(line: &str) -> Option<&str> {
    line.trim_start_matches('\u{feff}')
        .trim_start()
        .strip_prefix('#')
}

/// The code list at the head of `directive`: everything before the first whitespace.
fn code_list(directive: &str) -> Option<&str> {
    directive.split_whitespace().next()
}

/// The code list split into tokens, empties dropped. **A comma, and nothing else, separates codes.**
fn tokens(list: &str) -> impl Iterator<Item = &str> {
    list.split(',').filter(|token| !token.is_empty())
}

/// Whether `line` was *trying* to be an opt-out marker and failed.
///
/// Only ever `true` for a line [`parse_marker`] rejected. It fires when:
///
/// * the line is `# !…` and its first token starts with `tp` in any case (`# !TP*`,
///   `# !TPX_001`); `starts_with`, not `contains`, because `HTTP2` contains `tp`;
/// * or the body names `TPX` followed by a digit or `*`, in any case (`# TPX002`, `#!TPX002`,
///   a 0.1.0 marker with a code);
/// * or the body is the 0.1.0 blanket `# tooprolix: noqa`.
///
/// `# TPX002 needs fixing` above a block is a false positive; it costs one stderr line and
/// changes no exit code.
///
/// ```
/// use tooprolix::rules::is_near_miss;
///
/// assert!(is_near_miss("# tooprolix: noqa TPX002"));  // the 0.1.0 marker
/// assert!(is_near_miss("# tooprolix: noqa"));         // ... and its code-less blanket form
/// assert!(is_near_miss("# TPX002"));                  // the `!` forgotten
/// assert!(is_near_miss("#!TPX002"));                  // the space forgotten
/// assert!(is_near_miss("# !TP*"));                    // aimed at our namespace, missed
/// assert!(!is_near_miss("# !TPX002"));                // ... this one works
/// assert!(!is_near_miss("#!/usr/bin/env python"));
/// assert!(!is_near_miss("# an ordinary comment"));
/// assert!(!is_near_miss("# !important: never cache this response"));  // prose, and left alone
/// assert!(!is_near_miss("# !HTTP2 is mandatory"));    // somebody else's namespace
/// ```
#[must_use]
pub fn is_near_miss(line: &str) -> bool {
    if is_marker(line) {
        return false;
    }
    let Some(body) = comment_body(line) else {
        return false;
    };

    // First token aims at our namespace but is not a code: `# !TP*`, `# !TPX_001`.
    if body
        .strip_prefix(char::is_whitespace)
        .map(str::trim_start)
        .and_then(|rest| rest.strip_prefix('!'))
        .and_then(code_list)
        .and_then(|list| tokens(list).next())
        .is_some_and(aims_at_our_namespace)
    {
        return true;
    }

    // A code named outside a directive: `# TPX002`, `#!TPX002`, a 0.1.0 marker. `get`, not a
    // slice: the byte after a match may not be a char boundary. A word character before the
    // match makes it part of another word: `httpx2` names no code.
    let lowered = body.to_ascii_lowercase();
    let bytes = lowered.as_bytes();
    let names_a_code = lowered.match_indices("tpx").any(|(at, _)| {
        let starts_a_word = at
            .checked_sub(1)
            .is_none_or(|before| !(bytes[before].is_ascii_alphanumeric() || bytes[before] == b'_'));
        starts_a_word
            && bytes
                .get(at + NAMESPACE.len())
                .is_some_and(|byte| byte.is_ascii_digit() || *byte == b'*')
    });

    // The 0.1.0 blanket names no code, so only this clause sees it; unreported, it stops
    // suppressing and its words count as prose.
    names_a_code || is_legacy_marker(body)
}

/// Whether `line` is an opt-out marker at all, without asking what it silences.
///
/// [`crate::extract`] uses it to drop marker lines from measured prose, so both share one grammar.
///
/// ```
/// use tooprolix::rules::is_marker;
///
/// assert!(is_marker("    # !TPX001"));
/// assert!(!is_marker("# tooprolix: noqa TPX001"));
/// assert!(!is_marker("# tooprolix is a linter"));
/// ```
#[must_use]
pub fn is_marker(line: &str) -> bool {
    parse_marker(line).is_some()
}

/// The one token that means "every rule on this block".
///
/// A literal compared with `==`, not a glob: `TPX0*` and `TP*` silence nothing.
const BLANKET: &str = "TPX*";

/// Reads a marker's code list: `TPX001,TPX003` or `TPX*`.
///
/// A marker silences every rule if and only if it names [`BLANKET`]; otherwise exactly the codes
/// it named, possibly none. Failing to parse never reaches the blanket state.
///
/// `list` is already cut at the first whitespace, so every token was written as a code: an
/// unrecognised one (`TPX0*` in `# !TPX002,TPX0*`) is recorded and warns, while the same token
/// after a space is reason prose.
fn collect_codes(list: &str) -> Suppression {
    let mut suppression = Suppression::default();

    for token in tokens(list) {
        if token == BLANKET {
            suppression.all = true;
        } else if let Some(rule) = Rule::from_code(token) {
            suppression.codes.push(rule);
        } else {
            // Inside the comma list, so meant as a code; `crate::cli` names it.
            suppression.unknown.push(token.to_owned());
        }
    }

    suppression
}

/// `TPX` then digits: a code in our namespace only.
///
/// The general `[A-Z]+[0-9]+` would accept `HTTP2` or `SHA256` and let prose silence a block.
/// The prefix is case-insensitive so `tpx001` is still reported as an unknown code. `str::get`,
/// not a slice, so a multibyte char at byte 3 cannot panic.
fn is_code_shaped(token: &str) -> bool {
    token
        .get(..NAMESPACE.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(NAMESPACE))
        && token.len() > NAMESPACE.len()
        && token.as_bytes()[NAMESPACE.len()..]
            .iter()
            .all(u8::is_ascii_digit)
}

/// Our code namespace.
const NAMESPACE: &str = "TPX";

/// Whether `token` was aiming at our namespace: `TP*` reaches for `TPX*`, `HTTP2` does not.
///
/// `starts_with`, never `contains`; two characters so `TP*` and `tp` count too.
fn aims_at_our_namespace(token: &str) -> bool {
    token
        .as_bytes()
        .get(..2)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"tp"))
}

/// Whether `body`, the text after a `#`, is the 0.1.0 marker `tooprolix : noqa …`.
///
/// Parsed as a grammar, not a word search, so prose mentioning both words is not reported.
fn is_legacy_marker(body: &str) -> bool {
    let Some(rest) = body.trim_start().strip_prefix("tooprolix") else {
        return false;
    };
    let Some(rest) = rest.trim_start().strip_prefix(':') else {
        return false;
    };
    rest.trim_start()
        .get(.."noqa".len())
        .is_some_and(|keyword| keyword.eq_ignore_ascii_case("noqa"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The codes are a published contract: text output, JSON schema and user markers.
    #[test]
    fn each_rule_owns_exactly_one_code_and_the_codes_are_the_shipped_ones() {
        assert_eq!(Rule::CommentVolume.code(), "TPX001");
        assert_eq!(Rule::DocstringVolume.code(), "TPX002");
        assert_eq!(Rule::DuplicateProse.code(), "TPX003");
        assert_eq!(Rule::ALL.len(), 3, "the registry is three rules, not four");

        for rule in Rule::ALL {
            assert_eq!(Rule::from_code(rule.code()), Some(rule));
        }
        assert_eq!(
            Rule::from_code("TPX004"),
            None,
            "TPX004 must not resolve to a rule"
        );
        assert_eq!(Rule::from_code("TPX999"), None);
        assert_eq!(Rule::from_code("tpx001"), None, "codes are upper case");
    }

    #[test]
    fn the_catalogue_documents_exactly_the_released_rules() {
        assert_eq!(CATALOGUE.len(), Rule::ALL.len());
        for (rule, documented) in Rule::ALL.into_iter().zip(CATALOGUE) {
            assert_eq!(
                rule.code(),
                documented.code,
                "the catalogue and the rule registry disagree about the codes, in order"
            );
            assert_eq!(documented.status, "Released");
        }

        // Check each description against the detector that runs under its code, so swapped
        // TPX001/TPX002 descriptions fail.
        for (kind, own, other) in [
            (ProseKind::Comment, "comment", "docstring"),
            (ProseKind::Docstring, "docstring", "comment"),
        ] {
            let code = Rule::volume_for(kind).code();
            let documented = CATALOGUE
                .iter()
                .find(|entry| entry.code == code)
                .unwrap_or_else(|| panic!("{code} runs but is not documented"));
            let description = documented.description.to_lowercase();
            assert!(
                description.contains(own) && !description.contains(other),
                "{code} detects {kind:?} blocks, but its description is about the other kind: {:?}",
                documented.description
            );
        }
    }

    #[test]
    fn the_volume_code_follows_the_kind_of_the_block() {
        assert_eq!(Rule::volume_for(ProseKind::Comment), Rule::CommentVolume);
        assert_eq!(
            Rule::volume_for(ProseKind::Docstring),
            Rule::DocstringVolume
        );
    }

    #[test]
    fn a_marker_names_the_rules_it_silences() {
        for line in [
            "# !TPX002",
            "    # !TPX002",
            "#  !TPX002",
            "#\t!TPX002",
            "# ! TPX002",
            "# !TPX002 because the table is the contract",
            "# !TPX002,TPX004",
        ] {
            let marker = parse_marker(line).unwrap_or_else(|| panic!("not parsed: {line}"));
            assert!(
                marker.silences(Rule::DocstringVolume),
                "did not silence its own code: {line}"
            );
            assert!(
                !marker.silences(Rule::DuplicateProse),
                "silenced a rule it never named: {line}"
            );
        }
    }

    /// If an unknown code fell back to blanket, `# !TPX999` would be the most dangerous typo.
    #[test]
    fn the_blanket_token_silences_everything_and_a_mistyped_marker_silences_nothing() {
        let blanket = parse_marker("# !TPX*").expect("blanket marker");
        let mistyped = parse_marker("# !TPX999").expect("marker");

        for rule in Rule::ALL {
            assert!(blanket.silences(rule), "blanket marker missed {rule:?}");
            assert!(
                !mistyped.silences(rule),
                "an unknown code silenced {rule:?} — a typo must fail closed"
            );
        }
        assert_eq!(mistyped.unknown_codes(), ["TPX999"]);
        assert!(blanket.unknown_codes().is_empty());
    }

    /// The working spelling is asserted too, or a parser rejecting everything would pass.
    #[test]
    fn the_space_after_the_hash_is_part_of_the_grammar() {
        assert!(
            parse_marker("# !TPX002").is_some(),
            "the documented spelling stopped parsing"
        );

        for line in [
            "#!TPX002",
            "#!TPX*",
            "#!/usr/bin/env python",
            "#!/usr/bin/env python3",
        ] {
            assert_eq!(
                parse_marker(line),
                None,
                "a `#!` line was read as a marker: {line:?}"
            );
        }
    }

    /// ruff splits `F401F841`; here a squashed list is no marker, so it never silences codes the
    /// author did not write separately.
    #[test]
    fn squashed_codes_are_not_silently_recovered() {
        assert_eq!(parse_marker("# !TPX001TPX002"), None);
        assert!(is_near_miss("# !TPX001TPX002"));
    }

    #[test]
    fn a_line_that_is_not_a_marker_is_not_read_as_one() {
        for line in [
            "# an ordinary comment",
            "# tooprolix is a linter",
            // The 0.1.0 marker: no alias period; `is_near_miss` reports it.
            "# tooprolix: noqa TPX001",
            "# tooprolix: noqa",
            // The `!` forgotten.
            "# TPX001",
            "# noqa: TPX001",
            "# ruff: noqa",
            "x = 1  # !TPX001",
            // A marker that names nothing is not the blanket form and not a marker.
            "# !",
            "# !   ",
            "",
        ] {
            assert_eq!(parse_marker(line), None, "read as a marker: {line:?}");
        }
    }

    /// **No marker may ever widen its own scope by being mistyped.**
    ///
    /// Each line must either not be a marker or be one naming only unknown codes.
    #[test]
    fn a_marker_that_names_something_unrecognised_never_widens_to_a_blanket() {
        for line in [
            "# !tpx001",
            "# !TPX",
            "# !TPX999",
            "# !TPX004",
            "# !TPX001TPX002",
            "# !this one is on purpose",
            "# !001",
            "# !important: never cache this response",
            // Not a glob engine: every star form except the literal blanket token is a typo.
            "# !TPX0*",
            "# !TPX00*",
            "# !TP*",
            "# !T*",
            "# !*",
            "# !tpx*",
            "# !TPX**",
            "# !*TPX001",
        ] {
            let Some(marker) = parse_marker(line) else {
                continue; // Not a marker: it silences nothing by construction.
            };

            for rule in Rule::ALL {
                assert!(
                    !marker.silences(rule),
                    "{line:?} silenced {rule:?} \u{2014} a mistyped marker must fail closed"
                );
            }
            assert!(
                !marker.unknown_codes().is_empty(),
                "{line:?} was read as a marker, silenced nothing and said nothing about why"
            );
        }

        // Real markers must stay markers, or a parser rejecting everything passes.
        assert!(parse_marker("# !TPX999").is_some());
        assert!(parse_marker("# !TPX004").is_some());
    }

    /// With the test above: the blanket set is exactly the markers carrying `TPX*`.
    #[test]
    fn only_the_literal_blanket_token_is_a_blanket() {
        for line in [
            "# !TPX*",
            "    # !TPX*",
            "# ! TPX*",
            "# !TPX*   ",
            "# !TPX* this whole block is deliberate",
            "# !TPX*  # and a second comment",
            "# !TPX*,TPX001",
        ] {
            let marker = parse_marker(line).unwrap_or_else(|| panic!("not parsed: {line}"));

            for rule in Rule::ALL {
                assert!(marker.silences(rule), "{line:?} missed {rule:?}");
            }
            assert!(marker.unknown_codes().is_empty(), "{line:?} warned");
        }
    }

    /// A reason word shaped like a code is still prose.
    #[test]
    fn an_explanation_after_a_recognised_code_is_not_reported_as_a_typo() {
        for line in [
            "# !TPX001 because the table is the contract",
            // Each reason starts with a code-shaped word.
            "# !TPX001 TPX002 is handled by the schema",
            "# !TPX001 E501 lives in ruff, not here",
            "# !TPX001 HTTP2 framing is described below",
            "# !TPX001 TPX0* was considered and rejected",
        ] {
            let marker = parse_marker(line).unwrap_or_else(|| panic!("not parsed: {line}"));

            assert!(marker.silences(Rule::CommentVolume), "{line:?}");
            assert!(
                !marker.silences(Rule::DocstringVolume) && !marker.silences(Rule::DuplicateProse),
                "a word in the reason silenced a rule the marker never named: {line:?}"
            );
            assert!(
                marker.unknown_codes().is_empty(),
                "an explanation was reported as a mistyped code: {line:?} -> {:?}",
                marker.unknown_codes()
            );
        }
    }

    /// **The code list ends at the first space. Everything after it is the author's reason.**
    ///
    /// When whitespace also separated codes:
    ///
    /// ```text
    /// # !TPX002 blanket would be overkill here  → TPX001 reported  (correct)
    /// # !TPX002 TPX* would be overkill here     → nothing, and no warning
    /// # !TPX002 TPX001 was fixed above          → nothing, and no warning
    /// ```
    ///
    /// Inside a comma list an unrecognised token warns; after a space nothing warns.
    #[test]
    fn the_code_list_ends_at_the_first_space_and_the_rest_is_the_reason() {
        // A comma list is still a list.
        let list = parse_marker("# !TPX001,TPX002").expect("marker");
        assert!(list.silences(Rule::CommentVolume) && list.silences(Rule::DocstringVolume));
        assert!(list.unknown_codes().is_empty());

        // ... and a space is no longer a separator, so only the first code is named.
        let spaced = parse_marker("# !TPX001 TPX002").expect("marker");
        assert!(spaced.silences(Rule::CommentVolume));
        assert!(
            !spaced.silences(Rule::DocstringVolume),
            "a space separated two codes: the second was silenced without being written in the list"
        );

        // The blanket literal in the reason must not widen the marker.
        let reasoned_blanket = parse_marker("# !TPX002 TPX* would be overkill here").expect("m");
        assert!(reasoned_blanket.silences(Rule::DocstringVolume));
        for rule in [Rule::CommentVolume, Rule::DuplicateProse] {
            assert!(
                !reasoned_blanket.silences(rule),
                "the blanket token was reached from the reason position: {rule:?}"
            );
        }
        assert!(reasoned_blanket.unknown_codes().is_empty());

        // A real code in the reason position is prose too.
        let reasoned_code = parse_marker("# !TPX002 TPX001 was fixed above").expect("marker");
        assert!(reasoned_code.silences(Rule::DocstringVolume));
        assert!(
            !reasoned_code.silences(Rule::CommentVolume),
            "a word in the reason silenced a second rule"
        );

        // ... but inside the comma list, an unrecognised token is a code attempt and must warn.
        let starred = parse_marker("# !TPX002,TPX0*").expect("marker");
        assert!(starred.silences(Rule::DocstringVolume));
        assert!(
            !starred.silences(Rule::CommentVolume) && !starred.silences(Rule::DuplicateProse),
            "a starred form set the blanket"
        );
        assert_eq!(
            starred.unknown_codes(),
            ["TPX0*"],
            "a starred form inside a comma list said nothing — EPIC.md Decisions #9 requires every \
             starred form to warn and suppress nothing"
        );

        // The blanket itself is untouched, in first position where it belongs.
        let blanket = parse_marker("# !TPX* the whole block is deliberate").expect("marker");
        for rule in Rule::ALL {
            assert!(blanket.silences(rule));
        }
        assert!(blanket.unknown_codes().is_empty());
    }

    /// A directive whose text is not a code must be **rejected**, in any script, without panicking.
    ///
    /// Byte slicing panicked only on a 3-byte lead (CJK, Devanagari); 2- and 4-byte leads land on
    /// a char boundary. The cases cover all three widths, right after `!` and inside a token.
    #[test]
    fn a_non_ascii_directive_is_rejected_rather_than_panicking() {
        for line in [
            // 2-byte lead: never panicked, kept so the set covers every width.
            "# !привет",
            "# !ы",
            // 3-byte lead — the width that panicked.
            "# !忽略这个块",
            "# !日本",
            "# !日",
            "# !नमस्ते",
            // 4-byte lead.
            "# !🙂 this block is deliberate",
            "# !🙂",
            // Inside an ASCII-led token, where `is_code_shaped` indexes.
            "# !AB日",
            "# !TPX日",
            "# !TPX00日",
            "# !TPXы",
            "# !TPX🙂",
            "# !TPX*日",
            // 0.1.0 spellings.
            "# tooprolix: 忽略这个块",
            "#tooprolix:日",
            "# tooprolix: ы",
        ] {
            assert_eq!(
                parse_marker(line),
                None,
                "{line:?} is not a directive and must not be read as one"
            );
        }
    }

    /// A marker whose **reason** is not ASCII is still a marker.
    ///
    /// The pair to the test above, which a parser rejecting all non-ASCII lines would pass.
    #[test]
    fn a_marker_with_a_non_ascii_tail_is_still_a_marker() {
        let blanket = parse_marker("# !TPX* 這個區塊是故意的").expect("marker");
        let coded = parse_marker("# !TPX002 這是合約").expect("marker");
        let cyrillic = parse_marker("# !TPX002 таблица ниже — контракт").expect("marker");
        let emoji = parse_marker("# !TPX002 🙂 deliberate").expect("marker");

        for rule in Rule::ALL {
            assert!(
                blanket.silences(rule),
                "a non-ASCII reason unmade the blanket token: {rule:?}"
            );
        }
        for marker in [&coded, &cyrillic, &emoji] {
            assert!(marker.silences(Rule::DocstringVolume));
            assert!(
                !marker.silences(Rule::DuplicateProse),
                "a non-ASCII explanation after a code was read as a second code"
            );
            assert!(marker.unknown_codes().is_empty());
        }
        assert!(blanket.unknown_codes().is_empty());
    }

    /// A marker must own its line: a trailing `# !TPX001` after code is not one.
    #[test]
    fn the_marker_must_own_its_line() {
        assert_eq!(parse_marker("value = 1  # !TPX001"), None);
    }

    /// **A marker has to NAME something, or ordinary English silences a block.**
    ///
    /// `# !important: …` once parsed as a marker, `extract` dropped it, and the finding vanished
    /// with no warning. Cost: `# !nonsense` is no longer reported as a typo.
    #[test]
    fn a_marker_must_name_a_code_shaped_token_or_it_is_not_a_marker() {
        for line in [
            // Ordinary English that happens to open with `!`.
            "# !important: never cache this response",
            "# !!! do not reorder these two calls",
            "# !this one is on purpose",
            "# !001",
            // Named nothing at all: an empty directive, and one that is only separators.
            "# !",
            "# !   ",
            "# !,,,",
            "# !, ,\t,",
            // Missed the shape: they silence nothing; `is_near_miss` is tested separately.
            // `# !tpx001` stays a marker with an unknown code.
            "# !TPX",
            "# !TPX001TPX002",
            "# !TPX0*",
        ] {
            assert_eq!(
                parse_marker(line),
                None,
                "a directive that names no code was read as a marker: {line:?}"
            );
        }

        // The pair, or the assertions above pass on a parser that rejects everything.
        for line in ["# !TPX001", "# !TPX*", "# !TPX999", "# ! TPX001,TPX002"] {
            assert!(parse_marker(line).is_some(), "stopped parsing: {line:?}");
        }
    }

    /// **Only OUR namespace can make a line a marker.** Anything else is prose, and stays prose.
    ///
    /// `[A-Z]+[0-9]+` accepted `HTTP2`, `SHA256` and other technical prose. Each line must be
    /// neither a marker nor a near-miss.
    #[test]
    fn only_our_own_namespace_can_make_a_line_a_marker() {
        for line in [
            "# !HTTP2 is mandatory",
            "# !UTF8 everywhere, no exceptions",
            "# !SHA256 only",
            "# !RFC2119 language throughout",
            "# !ISO8601 timestamps",
            "# !TLS13 required",
            "# !A1",
            "# !important: never cache this response",
            "# !nonsense",
        ] {
            assert_eq!(
                parse_marker(line),
                None,
                "prose in somebody else's namespace was read as a marker: {line:?}"
            );
            assert!(
                !is_near_miss(line),
                "prose in somebody else's namespace was reported as a near-miss: {line:?}"
            );
        }
    }

    /// A directive that aims at our namespace and misses is **reported**, never silent.
    ///
    /// `starts_with`, not `contains`: `HTTP2` contains `tp`, `TP*` begins with it.
    #[test]
    fn a_directive_aimed_at_our_namespace_that_misses_is_reported() {
        for line in [
            "# !TP*",
            "# !TPX",
            "# !TPX_001",
            "# !TPXOO1",
            "# !TPX0*",
            "# !TPX00*",
            "# !tpx*",
            "# !TPX**",
            "# !TPX001TPX002",
            "# !tp",
        ] {
            assert!(
                is_near_miss(line),
                "a directive aimed at our namespace went unreported: {line:?}"
            );
            assert_eq!(
                parse_marker(line),
                None,
                "a token that is not a code was read as a marker: {line:?}"
            );
        }
    }

    /// The legacy clause matches the 0.1.0 **grammar**, not two words in the same sentence.
    #[test]
    fn only_the_actual_0_1_0_spelling_counts_as_a_legacy_marker() {
        for line in [
            "# tooprolix: noqa",
            "#tooprolix:noqa",
            "# tooprolix : NOQA",
            "# tooprolix:  noqa  # deliberate",
        ] {
            assert!(is_near_miss(line), "went unreported: {line:?}");
        }

        for line in [
            "# tooprolix deliberately avoids noqa semantics",
            "# tooprolix no longer uses a noqa keyword",
            "# unlike noqa, tooprolix marks the block above",
            "# tooprolix is a linter",
            "# noqa: F401",
        ] {
            assert!(
                !is_near_miss(line),
                "prose about the tool was reported as a legacy marker: {line:?}"
            );
        }
    }

    /// A UTF-8 BOM must not decide whether a marker is a marker.
    ///
    /// `trim_start` keeps U+FEFF, while `extract` already treats the BOM'd line as a comment.
    #[test]
    fn a_byte_order_mark_does_not_unmake_a_marker() {
        let marker = parse_marker("\u{feff}# !TPX002").expect("a BOM'd marker is a marker");
        assert!(marker.silences(Rule::DocstringVolume));
        assert!(!marker.silences(Rule::DuplicateProse));

        assert!(parse_marker("\u{feff}# !TPX*").is_some_and(|m| m.silences(Rule::CommentVolume)));
        assert!(
            is_near_miss("\u{feff}# tooprolix: noqa TPX002"),
            "a BOM hid a near-miss as well"
        );
        // A BOM does not turn a shebang into a marker either.
        assert_eq!(parse_marker("\u{feff}#!/usr/bin/env python"), None);
    }

    /// A comment that was aiming at a marker is reported, and one that was not is not.
    ///
    /// Both directions are asserted: a predicate that always says `true` would pass one.
    #[test]
    fn a_comment_that_was_aiming_at_a_marker_is_reported() {
        for line in [
            // Every 0.1.0 spelling.
            "# tooprolix: noqa TPX002",
            // The 0.1.0 blanket carries no code, so only the legacy clause sees it.
            "# tooprolix: noqa",
            "#tooprolix:noqa",
            "# tooprolix : NOQA",
            "# toprolix: noqa TPX002",
            "# tooprolix noqa TPX002",
            "# tooprolix: noqua TPX002",
            "# noqa TPX002",
            // The `!` or the space forgotten, including the star form.
            "# TPX002",
            "# TPX*",
            "#!TPX002",
            "#!tpx002",
            "#!TPX*",
            // Missed the code shape: only the near-miss clause can report these.
            "# !TPX001TPX002",
            "# !TPX0*",
            "# !tpx*",
            "# !*TPX001",
            // Punctuation is a word boundary, so these still name a code.
            "# see (TPX002)",
            "# TPX001,TPX002 apply here",
            // The scan goes on past an embedded `tpx` to a code later on the line.
            "# httpx2,TPX002",
            // A byte order mark is a legitimate first byte and must not hide any of it.
            "\u{feff}# tooprolix: noqa TPX002",
            "\u{feff}# TPX002",
        ] {
            assert!(is_near_miss(line), "went unreported: {line:?}");
        }

        for line in [
            // Working markers are not near-misses; `# !TPX999` already warns via `unknown_codes`.
            "# !TPX002",
            "# !TPX*",
            "# !TPX999",
            // The wrong case is still a marker with an unknown code.
            "# !tpx001",
            "\u{feff}# !TPX002",
            // Prose that merely begins with `!`.
            "# !important: never cache this response",
            "# !!! do not reorder these two calls",
            "  # !nonsense",
            "# !",
            "# ! ",
            // A star outside our namespace is not aiming at a code.
            "# !*",
            "# !HTTP2 is mandatory",
            // The shebang.
            "#!/usr/bin/env python",
            "#!/usr/bin/env python3",
            "#!/bin/sh",
            // Ordinary comments, other tools' pragmas, and prose that merely mentions the tool.
            "# an ordinary comment",
            "# tooprolix is a linter",
            // `tpx` inside a longer word is not our namespace.
            "# We wrap httpx2.Client here for retries.",
            "# pip install httpx2",
            "# HTTPX2_TIMEOUT and my_tpx1 are unrelated",
            "#9TPX002",
            "# type: ignore",
            "# noqa: F401",
            "# ruff: noqa",
            "value = 1",
            "",
        ] {
            assert!(!is_near_miss(line), "falsely reported: {line:?}");
        }
    }
}
