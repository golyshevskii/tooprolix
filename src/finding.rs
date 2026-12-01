//! The finding as the user and the machine see it: an owned type, and the JSON schema is its shape.
//!
//! The detectors' types borrow their blocks, so they cannot outlive the source and would inline
//! the prose once per cluster member. A finding carries addresses and numbers, never prose.
//!
//! | shape | codes | what it carries |
//! |---|---|---|
//! | [`Detail::Duplicate`] | `TPX003` | every member's address, plus the weakest edge and its score |
//! | [`Detail::Volume`] | `TPX001`, `TPX002` | the measured size and the limit it passed |
//!
//! Findings are never deduplicated across rule codes: one block can be both an overrun and a
//! cluster member.
//!
//! Consumer traps:
//!
//! * A `TPX003` finding's top-level `prose_kind` is the anchor member's (`locations[0]`), not the
//!   cluster's; each entry in `locations` carries its own.
//! * `path` goes through [`std::path::Path::display`], which is lossy for non-UTF-8 names. Known
//!   limit; the fix would belong in this type.
//! * [`Weakest`] is the true minimum over the component, not over a spanning tree.
//! * There is no identical-vs-near provenance flag: different normalised texts can still score 1.0.

use std::fmt;

use serde::{Serialize, Serializer};

use crate::detect::duplicate::Cluster;
use crate::detect::volume::Overrun;
use crate::extract::{ProseBlock, ProseKind, write_address};
use crate::rules::Rule;

/// The version of the JSON document produced by `--format json`.
///
/// A string so that `"1.1"` stays expressible without changing the field's type.
///
/// Bumped to `"2"` rather than adding fields to `"1"`: completeness is visible only in this document
/// (the exit code is 1 either way), so a v1 consumer ignoring unknown keys would silently treat a
/// partial result as whole.
pub const SCHEMA_VERSION: &str = "2";

/// How many *other* addresses a duplicate finding prints before it summarises the rest.
///
/// One cluster can name thousands of files. The count stays exact and the JSON carries every
/// address.
pub const MAX_RENDERED_LOCATIONS: usize = 10;

/// Where one block is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[non_exhaustive]
pub struct Location {
    /// The file, exactly as the walk reached it, so a relative invocation reports relative paths.
    pub path: String,
    /// First physical line of the block, 1-based.
    pub line: usize,
    /// Last physical line of the block, 1-based and inclusive.
    pub end_line: usize,
    /// `comment` or `docstring`.
    #[serde(serialize_with = "serialize_kind")]
    pub prose_kind: ProseKind,
}

impl Location {
    /// The address of `block`, rendered from the path the walk used.
    #[must_use]
    pub fn of(block: &ProseBlock) -> Self {
        Self {
            path: block.path.display().to_string(),
            line: block.line_start,
            end_line: block.line_end,
            prose_kind: block.kind,
        }
    }
}

impl fmt::Display for Location {
    /// `path:line-end_line`, or `path:line` when the block occupies a single line.
    ///
    /// The format is owned by `crate::extract::write_address`, shared with both detectors'
    /// `Display` impls. A strict `path:INT:` parser rejects the range suffix.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_address(formatter, &self.path, self.line, self.end_line)
    }
}

/// Here rather than a derive on [`ProseKind`], so `extract` does not depend on serde.
/// By reference because `serialize_with` requires `fn(&T, S)`.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn serialize_kind<S: Serializer>(kind: &ProseKind, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(kind.as_str())
}

/// The weakest edge of a duplicate cluster: the pair that holds it together least well.
///
/// A connected component asserts a transitivity Jaccard does not have; without this a loose
/// cluster looks like a set of identical paragraphs.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Weakest {
    /// One end of the weakest edge; always one of the finding's own locations.
    pub first: Location,
    /// The other end; always a *different* address from [`Self::first`].
    pub second: Location,
    /// The minimum Jaccard similarity over every edge of the cluster.
    pub similarity: f64,
}

/// The half of a finding that depends on which rule produced it.
///
/// Untagged and flattened: the rule code already says which shape it is.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum Detail {
    /// One block that is longer than its kind is allowed to be.
    // Variant-level `non_exhaustive` so destructuring breaks no consumer when a field arrives.
    #[non_exhaustive]
    Volume {
        /// The measured size, in normalised words.
        words: usize,
        /// The limit it passed, in normalised words.
        max_volume: usize,
    },
    /// Two or more blocks that say the same thing.
    #[non_exhaustive]
    Duplicate {
        /// Every member of the cluster, in order, including the one the finding is addressed to.
        locations: Vec<Location>,
        /// The cluster's weakest edge.
        weakest: Weakest,
    },
}

/// One finding, owned, ordered and serialisable.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Finding {
    /// Which rule fired.
    pub code: Rule,
    /// Where the finding is addressed: for a cluster, its smallest member.
    #[serde(flatten)]
    pub at: Location,
    /// The one-line human rendering, so a JSON consumer does not have to rebuild the sentence.
    pub message: String,
    /// The rule-specific half.
    #[serde(flatten)]
    pub detail: Detail,
}

impl Finding {
    /// The total order every ordered output uses: address, then rule code, then the rendering.
    ///
    /// Total: findings tied on all three are byte-identical in both formats. A volume message
    /// renders its whole detail; two clusters never share an anchor (components are disjoint), which
    /// is what makes folding at [`MAX_RENDERED_LOCATIONS`] safe. No `f64` enters the key.
    #[must_use]
    pub fn sort_key(&self) -> (&Location, Rule, &str) {
        (&self.at, self.code, &self.message)
    }

    /// Builds the finding for one volume [`Overrun`].
    #[must_use]
    pub fn from_overrun(overrun: &Overrun<'_>) -> Self {
        let at = Location::of(overrun.block);
        let code = Rule::volume_for(overrun.block.kind);
        // "N words long, over the M-word limit": "N words over M" reads as N in excess of M.
        // Naming the marker and its placement stops "split it in three" being the cheapest fix.
        let message = if overrun.max_volume == 0 {
            format!(
                "{at}: {} {}s are not allowed here \u{2014} delete this one, or mark it with \
                 `# !{}` on the line above it",
                code.code(),
                overrun.block.kind.as_str(),
                code.code(),
            )
        } else {
            format!(
                "{at}: {} {} is {} words long, over the {}-word limit \u{2014} shorten it, or \
                 mark it with `# !{}` on the line above it",
                code.code(),
                overrun.block.kind.as_str(),
                overrun.words,
                overrun.max_volume,
                code.code(),
            )
        };

        Self {
            code,
            at,
            message,
            detail: Detail::Volume {
                words: overrun.words,
                max_volume: overrun.max_volume,
            },
        }
    }

    /// Builds the finding for one duplicate [`Cluster`], addressed to its first member.
    ///
    /// # Panics
    ///
    /// If `cluster` has no members, which `duplicates` never produces.
    #[must_use]
    pub fn from_cluster(cluster: &Cluster<'_>) -> Self {
        let locations: Vec<Location> = cluster.members.iter().map(|m| Location::of(m)).collect();
        let at = locations
            .first()
            .expect("a cluster has at least two members")
            .clone();

        let weakest = Weakest {
            first: Location::of(cluster.weakest.0),
            second: Location::of(cluster.weakest.1),
            similarity: cluster.weakest_score,
        };
        // Both ends, not only the score: the score says a cluster is loose, the ends say where.
        let message = format!(
            "{at}: {} same explanation in {} places: {} (weakest {} ~ {}, similarity {:.3})",
            Rule::DuplicateProse.code(),
            locations.len(),
            render_others(&locations[1..]),
            weakest.first,
            weakest.second,
            weakest.similarity,
        );

        Self {
            code: Rule::DuplicateProse,
            at,
            message,
            detail: Detail::Duplicate { locations, weakest },
        }
    }
}

impl fmt::Display for Finding {
    /// The user-facing line `README.md` documents; the detectors' `Display` impls are diagnostics.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

/// The addresses after the first, folded at [`MAX_RENDERED_LOCATIONS`].
fn render_others(others: &[Location]) -> String {
    let shown: Vec<String> = others
        .iter()
        .take(MAX_RENDERED_LOCATIONS)
        .map(ToString::to_string)
        .collect();
    let hidden = others.len().saturating_sub(shown.len());

    if hidden == 0 {
        shown.join(", ")
    } else {
        format!("{} \u{2026} and {hidden} more", shown.join(", "))
    }
}

/// One file the run tried to read and could not, with the reason it could not.
///
/// Unlike [`Report::excluded`], a skip makes the run incomplete. `reason` is the rendered error,
/// since the byte range or `errno` text is what tells the user what to do.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[non_exhaustive]
pub struct Skipped {
    /// The file, exactly as the walk reached it.
    pub path: String,
    /// Why it could not be read, rendered.
    pub reason: String,
}

/// The whole `--format json` document: a version, what was measured, and the findings.
///
/// `complete` is present on every document: the exit code no longer tells a partial run from bad
/// prose, and a field present only when `false` would make its absence read as "fully measured".
///
/// `TPX003` over an incomplete set is a different graph: a missing file may have bridged two
/// components. Do not diff findings of a `complete: false` document against a complete one.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Report {
    /// [`SCHEMA_VERSION`].
    pub schema_version: &'static str,
    /// Whether every file in scope was read: derived from `skipped`, unaffected by `excluded`.
    pub complete: bool,
    /// Every file the run tried to read and could not, sorted by path.
    pub skipped: Vec<Skipped>,
    /// Every path `exclude` removed from the walk, sorted, as the walk observed it.
    ///
    /// A boundary, not a refusal, so it leaves `complete` alone. The text output never mentions
    /// these; this field is the only place they show. A pruned directory appears as one path.
    pub excluded: Vec<String>,
    /// Every finding, in the order stdout prints them.
    pub findings: Vec<Finding>,
}

impl Report {
    /// Wraps a run in the versioned envelope, sorting the two path lists as it goes.
    ///
    /// Sorted here because the walk (`crate::cli::python_files`) is unordered.
    #[must_use]
    pub fn new(findings: Vec<Finding>, skipped: Vec<Skipped>, excluded: Vec<String>) -> Self {
        let mut skipped = skipped;
        let mut excluded = excluded;
        skipped.sort();
        excluded.sort();
        Self {
            schema_version: SCHEMA_VERSION,
            // Derived, not a parameter, so the flag cannot contradict the list.
            complete: skipped.is_empty(),
            skipped,
            excluded,
            findings,
        }
    }

    /// The document, pretty-printed with a trailing newline.
    ///
    /// # Panics
    ///
    /// It cannot: no field has a fallible `Serialize` or a non-string map key, and `serde_json`
    /// writes a non-finite `f64` as `null`.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut rendered = serde_json::to_string_pretty(self).expect(
            "no field of this schema has a fallible Serialize impl or a non-string map key",
        );
        rendered.push('\n');
        rendered
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::duplicate::duplicates;
    use crate::detect::volume::{Limits, volume};
    use crate::extract::extract;
    use std::path::Path;

    fn blocks_of(path: &str, source: &str) -> Vec<crate::extract::ProseBlock> {
        extract(Path::new(path), source).expect("the fixture is valid Python")
    }

    #[test]
    fn an_address_renders_a_range_and_omits_it_for_a_single_line() {
        let spanning = Location {
            path: "api.py".to_owned(),
            line: 1,
            end_line: 26,
            prose_kind: ProseKind::Docstring,
        };
        let single = Location {
            path: "api.py".to_owned(),
            line: 7,
            end_line: 7,
            prose_kind: ProseKind::Comment,
        };

        assert_eq!(spanning.to_string(), "api.py:1-26");
        assert_eq!(single.to_string(), "api.py:7");
    }

    #[test]
    fn one_block_has_one_address_in_every_renderer() {
        // Arrange — multi-line blocks, so a dropped range is visible.
        let long = format!("\"\"\"Overview.\n{}\"\"\"\n", "word ".repeat(231));
        let long_blocks = blocks_of("api.py", &long);
        let overruns = volume(&long_blocks, Limits::default());
        let overrun = &overruns.overruns[0];

        let paragraph = "# The retry budget here is deliberately small, and that matters because\n\
                         # the upstream service rate limits us on every fourth call.\n";
        let mut members = blocks_of("client.py", paragraph);
        members.extend(blocks_of("worker.py", paragraph));
        let clusters = duplicates(&members);
        let cluster = &clusters.clusters[0];

        let overrun_address = Location::of(overrun.block).to_string();
        let cluster_address = Location::of(cluster.members[0]).to_string();

        assert_eq!(overrun_address, "api.py:1-2");
        assert_eq!(cluster_address, "client.py:1-2");
        assert!(
            overrun
                .to_string()
                .starts_with(&format!("{overrun_address}:")),
            "the volume diagnostic writes its own address: {overrun}"
        );
        assert!(
            cluster
                .to_string()
                .starts_with(&format!("{cluster_address},")),
            "the duplicate diagnostic writes its own address: {cluster}"
        );
        assert!(
            cluster
                .to_string()
                .contains(&format!("weakest {cluster_address} ~ ")),
            "the weakest edge writes its own address: {cluster}"
        );
    }

    #[test]
    fn a_volume_finding_names_the_unit_and_the_way_out() {
        let source = format!("\"\"\"Overview.\n{}\"\"\"\n", "word ".repeat(231));
        let blocks = blocks_of("api.py", &source);

        let report = volume(&blocks, Limits::default());
        let finding = Finding::from_overrun(&report.overruns[0]);

        assert_eq!(
            finding.to_string(),
            "api.py:1-2: TPX002 docstring is 232 words long, over the 200-word limit \u{2014} \
             shorten it, or mark it with `# !TPX002` on the line above it"
        );
        assert_eq!(finding.code, Rule::DocstringVolume);
        assert_eq!(finding.at.prose_kind, ProseKind::Docstring);
        assert_eq!(finding.at.end_line, 2);
    }

    #[test]
    fn a_zero_limit_finding_says_the_kind_is_not_allowed() {
        let blocks = blocks_of("api.py", "\"\"\"Overview.\"\"\"\nx = 1  # why\n");
        let banned = Limits {
            comment_max_volume: 0,
            docstring_max_volume: 0,
        };

        let messages: Vec<String> = volume(&blocks, banned)
            .overruns
            .iter()
            .map(|overrun| Finding::from_overrun(overrun).to_string())
            .collect();

        assert_eq!(
            messages,
            vec![
                "api.py:1: TPX002 docstrings are not allowed here \u{2014} delete this one, or \
                 mark it with `# !TPX002` on the line above it",
                "api.py:2: TPX001 comments are not allowed here \u{2014} delete this one, or \
                 mark it with `# !TPX001` on the line above it",
            ]
        );
    }

    #[test]
    fn a_duplicate_finding_names_every_address_and_the_weakest_edge() {
        let left = "# The retry budget here is deliberately small, and that matters because\n\
                    # the upstream service rate limits us on every fourth call.\n";
        let reworded = "# The retry budget here is deliberately small, and that matters because\n\
                        # the upstream service rate limits us on every fourth request.\n";
        let mut blocks = blocks_of("client.py", left);
        blocks.extend(blocks_of("worker.py", reworded));

        let report = duplicates(&blocks);
        let finding = Finding::from_cluster(&report.clusters[0]);

        assert_eq!(
            finding.to_string(),
            "client.py:1-2: TPX003 same explanation in 2 places: worker.py:1-2 \
             (weakest client.py:1-2 ~ worker.py:1-2, similarity 0.900)"
        );
        assert_eq!(finding.code, Rule::DuplicateProse);
    }

    /// `a.py` and `b.py` are identical, so the weakest edge is not the first two members.
    #[test]
    fn the_text_output_names_the_two_ends_of_the_weakest_edge() {
        let original = "# The retry budget here is deliberately small, and that matters because\n\
                        # the upstream service rate limits us on every fourth call.\n";
        let reworded = "# The retry budget here is deliberately small, and that matters because\n\
                        # the upstream service rate limits us on every fourth request.\n";
        let mut blocks = blocks_of("a.py", original);
        blocks.extend(blocks_of("b.py", original));
        blocks.extend(blocks_of("c.py", reworded));

        let report = duplicates(&blocks);
        let finding = Finding::from_cluster(&report.clusters[0]);
        let rendered = finding.to_string();

        assert_eq!(
            rendered,
            "a.py:1-2: TPX003 same explanation in 3 places: b.py:1-2, c.py:1-2 \
             (weakest a.py:1-2 ~ c.py:1-2, similarity 0.900)"
        );
        assert!(
            rendered.contains("c.py:1-2,"),
            "the loose member is missing from the address list: {rendered}"
        );
    }

    #[test]
    fn a_very_large_cluster_folds_its_addresses_but_not_its_count() {
        let paragraph = "# One rationale, copied verbatim into every module of the project,\n\
                         # which is what a licence header or a policy note looks like.\n";
        let mut blocks = Vec::new();
        for index in 0..40 {
            blocks.extend(blocks_of(&format!("pkg/m{index:03}.py"), paragraph));
        }

        let report = duplicates(&blocks);
        let finding = Finding::from_cluster(&report.clusters[0]);

        assert!(
            finding
                .to_string()
                .contains("same explanation in 40 places"),
            "{finding}"
        );
        assert!(
            finding.to_string().contains("\u{2026} and 29 more"),
            "40 addresses were printed in full: {finding}"
        );
        assert_eq!(
            finding.to_string().matches(".py:").count(),
            MAX_RENDERED_LOCATIONS + 3,
            "the fold printed a different number of addresses than it claims: the anchor, \
             {MAX_RENDERED_LOCATIONS} others, and the two ends of the weakest edge — which are \
             never folded away, because they are the pair the reader is being sent to"
        );

        let json = Report::new(vec![finding], Vec::new(), Vec::new()).to_json();
        assert_eq!(json.matches("\"path\"").count(), 40 + 2 + 1);
    }

    #[test]
    fn the_json_document_carries_its_version_and_both_finding_shapes() {
        let long = format!("\"\"\"Overview.\n{}\"\"\"\n", "word ".repeat(231));
        let long_blocks = blocks_of("api.py", &long);
        let overruns = volume(&long_blocks, Limits::default());

        let left = "# The retry budget here is deliberately small, and that matters because\n\
                    # the upstream service rate limits us on every fourth call.\n";
        let mut blocks = blocks_of("client.py", left);
        blocks.extend(blocks_of("worker.py", left));
        let clusters = duplicates(&blocks);

        let report = Report::new(
            vec![
                Finding::from_overrun(&overruns.overruns[0]),
                Finding::from_cluster(&clusters.clusters[0]),
            ],
            Vec::new(),
            Vec::new(),
        );
        let json = report.to_json();
        let parsed: serde_json::Value =
            serde_json::from_str(&json).expect("the renderer emits valid JSON");

        assert_eq!(parsed["schema_version"], "2");
        let volume_finding = &parsed["findings"][0];
        assert_eq!(volume_finding["code"], "TPX002");
        assert_eq!(volume_finding["path"], "api.py");
        assert_eq!(volume_finding["line"], 1);
        assert_eq!(volume_finding["end_line"], 2);
        assert_eq!(volume_finding["prose_kind"], "docstring");
        assert_eq!(volume_finding["words"], 232);
        assert_eq!(volume_finding["max_volume"], 200);
        assert!(
            volume_finding.get("locations").is_none(),
            "a volume finding carries a dead cluster field"
        );

        let duplicate_finding = &parsed["findings"][1];
        assert_eq!(duplicate_finding["code"], "TPX003");
        assert_eq!(
            duplicate_finding["locations"].as_array().map(Vec::len),
            Some(2)
        );
        assert_eq!(duplicate_finding["weakest"]["similarity"], 1.0);
        assert_eq!(duplicate_finding["weakest"]["first"]["path"], "client.py");
        assert!(
            duplicate_finding.get("words").is_none(),
            "a duplicate finding carries a dead volume field"
        );
    }

    #[test]
    fn the_envelope_derives_completeness_from_the_failures_it_carries() {
        // Arrange — reverse-ordered input, and an `excluded` entry that must not touch `complete`.
        let refusal = |path: &str| Skipped {
            path: path.to_owned(),
            reason: "could not parse Python source".to_owned(),
        };

        let whole = Report::new(Vec::new(), Vec::new(), vec!["z".to_owned(), "a".to_owned()]);
        let partial = Report::new(
            Vec::new(),
            vec![refusal("z.py"), refusal("a.py")],
            Vec::new(),
        );

        assert!(
            whole.complete,
            "`exclude` is a deliberate boundary and marked the measurement failed"
        );
        assert_eq!(whole.excluded, vec!["a".to_owned(), "z".to_owned()]);

        assert!(!partial.complete);
        assert_eq!(
            partial
                .skipped
                .iter()
                .map(|entry| entry.path.as_str())
                .collect::<Vec<_>>(),
            vec!["a.py", "z.py"],
            "the refusal list is in arrival order, so two runs can disagree byte-for-byte"
        );

        // Every key is present on a clean run too, or absence would read as "fully measured".
        let parsed: serde_json::Value = serde_json::from_str(&whole.to_json()).expect("valid JSON");
        for key in [
            "schema_version",
            "complete",
            "skipped",
            "excluded",
            "findings",
        ] {
            assert!(parsed.get(key).is_some(), "`{key}` is missing: {parsed}");
        }
    }

    #[test]
    fn two_findings_at_one_address_are_ordered_by_their_rule_code() {
        let at = Location {
            path: "a.py".to_owned(),
            line: 1,
            end_line: 4,
            prose_kind: ProseKind::Comment,
        };
        let volume_finding = Finding {
            code: Rule::CommentVolume,
            at: at.clone(),
            message: String::new(),
            detail: Detail::Volume {
                words: 1,
                max_volume: 0,
            },
        };
        let duplicate_finding = Finding {
            code: Rule::DuplicateProse,
            at,
            message: String::new(),
            detail: Detail::Duplicate {
                locations: Vec::new(),
                weakest: Weakest {
                    first: volume_finding.at.clone(),
                    second: volume_finding.at.clone(),
                    similarity: 1.0,
                },
            },
        };

        assert!(volume_finding.sort_key() < duplicate_finding.sort_key());
    }

    /// Unreachable from the CLI, but a library caller can build two such findings.
    #[test]
    fn the_ordering_key_is_total_for_two_findings_at_one_address_under_one_code() {
        let at = Location {
            path: "a.py".to_owned(),
            line: 1,
            end_line: 4,
            prose_kind: ProseKind::Comment,
        };
        let smaller = Finding {
            code: Rule::CommentVolume,
            at: at.clone(),
            message: "a.py:1-4: TPX001 comment is 151 words long, over the 150-word limit"
                .to_owned(),
            detail: Detail::Volume {
                words: 151,
                max_volume: 150,
            },
        };
        let larger = Finding {
            code: Rule::CommentVolume,
            at,
            message: "a.py:1-4: TPX001 comment is 900 words long, over the 150-word limit"
                .to_owned(),
            detail: Detail::Volume {
                words: 900,
                max_volume: 150,
            },
        };

        assert_ne!(
            smaller.sort_key(),
            larger.sort_key(),
            "two findings that render differently compared equal, so their order is arrival order"
        );
        assert!(smaller.sort_key() < larger.sort_key());
    }
}
