//! Duplicate prose detection: the same rationale written in several places.
//!
//! A finding is a **cluster**: a connected component of the similarity graph, whose edges are
//! "identical narrative" and "Jaccard `>=` a minimum similarity". One note copied into 2 000
//! files is one finding, not 1 999 000 pairs.
//!
//! Pairs are never stored: edges go straight into one union-find. Identical narratives are joined
//! arithmetically (`exact_groups`); the rest are paired through an inverted index of each block's
//! rarest shingles (`for_each_candidate_pair`) and scored with `jaccard`.
//!
//! Text is compared through [`crate::extract::ProseBlock::narrative`] only, which drops API
//! reference scaffolding, so the word floor is applied to it as well as to the whole block.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::extract::{Coordinates, MIN_BLOCK_WORDS, ProseBlock, write_address};

/// Width of a word shingle, in words.
///
/// From `corpus/measure.py`; [`SIMILARITY_THRESHOLD`] was measured under this width, so change
/// both together.
pub const SHINGLE_K: usize = 3;

/// Jaccard similarity at or above which a candidate pair is an edge of the similarity graph:
/// the default of `duplicate-min-similarity`, and the only value precision was measured at.
///
/// From the hand-audited repository's knee at 0.6 -> 0.75 under [`SHINGLE_K`] and
/// [`crate::extract::normalize`], measured over whole blocks (`corpus/REPORT.md` §2). On the ten
/// corpus repositories narrative clusters fall smoothly from 0.5 to 1.0 with no knee, so volume
/// cannot move it; precision by score band is unmeasured.
pub const SIMILARITY_THRESHOLD: f64 = 0.75;

/// One finding: a connected component of two or more blocks in the similarity graph.
///
/// Jaccard is not transitive, so `A ~ B` and `B ~ C` cluster `A` with `C` even when `A !~ C` (1.9%
/// of corpus components are not cliques). [`Self::weakest`] names the weakest link so a loose
/// cluster looks loose.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Cluster<'a> {
    /// Every block in the component, ordered by coordinate and then narrative. At least two.
    ///
    /// The same coordinate and text twice is one block seen twice, listed once.
    pub members: Vec<&'a ProseBlock>,
    /// The two ends of the component's weakest edge, both members, ordered like
    /// [`Self::members`]. Ties are broken by that order, never by scoring order.
    pub weakest: (&'a ProseBlock, &'a ProseBlock),
    /// The minimum Jaccard similarity over the edges that joined the component, in
    /// `[min_similarity, 1.0]` of [`duplicates`].
    ///
    /// A spanning forest scored in coordinate order: a pair already in one component is not scored,
    /// which keeps the scoring of a dense cluster linear but can overstate the minimum over every pair. `1.0` does
    /// not imply an exact-text group: different texts can share a shingle set.
    pub weakest_score: f64,
}

impl fmt::Display for Cluster<'_> {
    /// A one-line rendering for tests and diagnostics; the user-facing line belongs to the CLI.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (position, member) in self.members.iter().enumerate() {
            if position > 0 {
                write!(formatter, ", ")?;
            }
            write_address(
                formatter,
                &member.path.display(),
                member.line_start,
                member.line_end,
            )?;
        }
        write!(formatter, ": duplicate prose (weakest ")?;
        write_address(
            formatter,
            &self.weakest.0.path.display(),
            self.weakest.0.line_start,
            self.weakest.0.line_end,
        )?;
        write!(formatter, " ~ ")?;
        write_address(
            formatter,
            &self.weakest.1.path.display(),
            self.weakest.1.line_start,
            self.weakest.1.line_end,
        )?;
        write!(formatter, ", similarity {:.3})", self.weakest_score)
    }
}

/// Everything one duplicate scan produced.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Report<'a> {
    /// The findings, sorted by their smallest member's coordinate and then narrative.
    ///
    /// An exact group of `n` blocks is one entry with `n` members; one cluster can name every file
    /// in the repository.
    pub clusters: Vec<Cluster<'a>>,
    /// How many pairs a Jaccard score was computed for. Exact-text groups are not counted.
    pub comparisons: usize,
    /// How many pairs the candidate index produced, exact twins excluded. Pairs already in one
    /// component are not scored, so this bounds [`Self::comparisons`] from above.
    pub candidates: usize,
}

/// One shingle of [`SHINGLE_K`] words, as its rank among the distinct shingles of every text
/// compared: ranks order as the words do.
type Shingle = usize;

/// Word shingles of each text, sorted and without duplicates, as `jaccard`'s merge requires.
///
/// A sorted `Vec` rather than a `HashSet`: scoring needs a full intersection `C(n, 2)` times, and a
/// sorted merge does it in one linear pass (measured in `tests/adversarial_bench.rs`). Shingles are
/// ranks, not hashes, so the result stays exact. The maps keep `RandomState`: the checked
/// repository chooses their keys.
///
/// A text of fewer than [`SHINGLE_K`] words yields an empty set, unlike `corpus/measure.py`. That
/// is reachable: a docstring that is only a parameter table has an empty narrative.
fn shingle_sets<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<Vec<Shingle>> {
    let mut words: HashMap<&str, usize> = HashMap::new();
    let texts: Vec<Vec<usize>> = texts
        .into_iter()
        .map(|text| {
            text.split_whitespace()
                .map(|word| {
                    let next = words.len();
                    *words.entry(word).or_insert(next)
                })
                .collect()
        })
        .collect();
    let word_rank = ranks(words);

    let mut grams: HashMap<[usize; SHINGLE_K], usize> = HashMap::new();
    let sets: Vec<Vec<usize>> = texts
        .iter()
        .map(|text| {
            text.windows(SHINGLE_K)
                .map(|window| {
                    // `from_fn` so the arity is spelled only by `SHINGLE_K`.
                    let gram = std::array::from_fn(|index| word_rank[window[index]]);
                    let next = grams.len();
                    *grams.entry(gram).or_insert(next)
                })
                .collect()
        })
        .collect();
    let gram_rank = ranks(grams);

    sets.into_iter()
        .map(|set| {
            let mut set: Vec<Shingle> = set.into_iter().map(|id| gram_rank[id]).collect();
            // Equal grams are indistinguishable, so unstable is free; `jaccard` relies on the sort.
            set.sort_unstable();
            set.dedup();
            set
        })
        .collect()
}

/// Each key's rank in sorted order, indexed by its id: unlike first-appearance ids, ranks do not
/// depend on the texts' order.
fn ranks<K: Ord>(ids: HashMap<K, usize>) -> Vec<usize> {
    let mut keys: Vec<(K, usize)> = ids.into_iter().collect();
    keys.sort_unstable();
    let mut rank = vec![0; keys.len()];
    for (position, (_, id)) in keys.into_iter().enumerate() {
        rank[id] = position;
    }
    rank
}

/// `|A n B| / |A u B|`, and `0.0` if either side is empty. Both sides must be sorted and
/// duplicate-free, as [`shingle_sets`] returns them.
#[allow(
    clippy::cast_precision_loss,
    reason = "shingle counts are far below 2^53, where f64 stops being exact on integers"
)]
fn jaccard(left: &[Shingle], right: &[Shingle]) -> f64 {
    if left.is_empty() || right.is_empty() {
        return 0.0;
    }
    let mut left_grams = left.iter().peekable();
    let mut right_grams = right.iter().peekable();
    let mut intersection = 0usize;
    // Iterators, not indices: the two cursors cannot drift out of step.
    while let (Some(&&next_left), Some(&&next_right)) = (left_grams.peek(), right_grams.peek()) {
        match next_left.cmp(&next_right) {
            Ordering::Less => {
                left_grams.next();
            }
            Ordering::Greater => {
                right_grams.next();
            }
            Ordering::Equal => {
                intersection += 1;
                left_grams.next();
                right_grams.next();
            }
        }
    }
    // Both sides are duplicate-free, so this is the union size.
    let union = left.len() + right.len() - intersection;
    intersection as f64 / union as f64
}

/// Identity of a block: where it is and what it says. Two blocks are the same block only when
/// both match.
type End<'a> = (Coordinates<'a>, &'a str);

fn end_of(block: &ProseBlock) -> End<'_> {
    (block.coordinates(), block.narrative.as_str())
}

/// The output order of the clusters: the [`End`] of the smallest member.
///
/// Total without comparing floats: clusters partition the blocks, and blocks with equal [`End`]
/// are exact twins in one component, so no two clusters share a smallest member. The text is in
/// the key because two sources can share a path label. Taken over all members, not `members[0]`,
/// so cluster order does not depend on member order.
fn cluster_key<'a>(cluster: &Cluster<'a>) -> Option<End<'a>> {
    cluster.members.iter().map(|member| end_of(member)).min()
}

/// An edge: its score and the positions of its ends, ordered by [`end_of`].
type Edge = (f64, usize, usize);

/// The weaker of two edges: the lower score, ties broken by the ends' [`End`].
///
/// Edges arrive in hash order and an all-exact component scores 1.0 everywhere, so the tie-break
/// decides which pair the output names. `total_cmp` is safe: no `NaN` or `-0.0` is reachable.
fn weaker(left: Edge, right: Edge, blocks: &[&ProseBlock]) -> Edge {
    match left.0.total_cmp(&right.0) {
        Ordering::Less => left,
        Ordering::Greater => right,
        Ordering::Equal => {
            let ends = |edge: Edge| (end_of(blocks[edge.1]), end_of(blocks[edge.2]));
            if ends(left) <= ends(right) {
                left
            } else {
                right
            }
        }
    }
}

/// The connected components of the similarity graph, built edge by edge as a union-find.
///
/// Edges are folded in and dropped, so memory stays three vectors of length `n`.
struct Components {
    /// Union-find parent links, with path halving in [`Self::find`].
    parent: Vec<usize>,
    /// Members per root, for union by size; valid at roots.
    size: Vec<usize>,
    /// The weakest edge in the component, valid at roots; `None` until an edge touches it.
    weakest: Vec<Option<Edge>>,
}

impl Components {
    /// One component per block, with no edges yet.
    fn new(blocks: usize) -> Self {
        Self {
            parent: (0..blocks).collect(),
            size: vec![1; blocks],
            weakest: vec![None; blocks],
        }
    }

    /// The root of `position`'s component, halving the path on the way up.
    fn find(&mut self, mut position: usize) -> usize {
        while self.parent[position] != position {
            self.parent[position] = self.parent[self.parent[position]];
            position = self.parent[position];
        }
        position
    }

    /// Records one edge: merges the ends' components and folds the edge into the running minimum.
    ///
    /// An edge inside one component is ignored: callers do not score such pairs. An edge between
    /// two copies of one [`End`] merges but is never a weakest-link candidate, since it would name
    /// one address against itself.
    fn connect(&mut self, left: usize, right: usize, score: f64, blocks: &[&ProseBlock]) {
        let edge = match end_of(blocks[left]).cmp(&end_of(blocks[right])) {
            Ordering::Less => Some((score, left, right)),
            Ordering::Greater => Some((score, right, left)),
            Ordering::Equal => None,
        };
        let (mut first, mut second) = (self.find(left), self.find(right));
        if first == second {
            return;
        }

        // Union by size keeps `find` near-constant on huge components. Which root survives is
        // invisible: the minimum is folded from both sides.
        if self.size[first] < self.size[second] {
            std::mem::swap(&mut first, &mut second);
        }
        let merged = [self.weakest[first], self.weakest[second], edge]
            .into_iter()
            .flatten()
            .reduce(|carried, candidate| weaker(carried, candidate, blocks));
        self.parent[second] = first;
        self.size[first] += self.size[second];
        self.weakest[first] = merged;
    }

    /// Every component with at least two distinct members, as sorted [`Cluster`]s.
    ///
    /// # Panics
    ///
    /// Never: two distinct members imply an edge between different addresses, which
    /// [`Self::connect`] records, so the weakest edge exists and both ends survive the dedup.
    fn into_clusters<'a>(mut self, blocks: &[&'a ProseBlock]) -> Vec<Cluster<'a>> {
        let mut by_root: HashMap<usize, Vec<usize>> = HashMap::new();
        for position in 0..blocks.len() {
            let root = self.find(position);
            if self.size[root] > 1 {
                by_root.entry(root).or_default().push(position);
            }
        }

        let mut clusters = Vec::with_capacity(by_root.len());
        for (root, positions) in by_root {
            let mut members: Vec<&ProseBlock> =
                positions.iter().map(|&position| blocks[position]).collect();
            members.sort_by(|left, right| {
                end_of(left)
                    .cmp(&end_of(right))
                    // `raw` picks the dedup survivor among equal `End`s, so it does not
                    // depend on arrival order.
                    .then_with(|| left.raw.cmp(&right.raw))
            });
            // One block handed in twice is one address. Keying on coordinate alone would drop
            // a real second block.
            members.dedup_by(|left, right| end_of(left) == end_of(right));
            if members.len() < 2 {
                continue;
            }
            let (score, first, second) = self.weakest[root]
                .expect("a component with two members was formed by an edge, which records itself");
            // Resolve against the deduplicated members, so both ends are members by construction.
            let member_at = |position: usize| {
                let target = end_of(blocks[position]);
                // Linear scan, not binary search, so this does not depend on member order.
                *members
                    .iter()
                    .find(|member| end_of(member) == target)
                    .expect("the weakest edge joins two addresses, and both are members")
            };
            let weakest = (member_at(first), member_at(second));
            clusters.push(Cluster {
                members,
                weakest,
                weakest_score: score,
            });
        }

        // Hash iteration order differs between instances, so sorting makes the output a function
        // of the input.
        clusters.sort_by(|left, right| cluster_key(left).cmp(&cluster_key(right)));
        clusters
    }
}

/// Every group of blocks that says the same thing, sorted.
///
/// Blocks too small to compare are dropped first. Two blocks join when their narratives are
/// identical or, unless one is a lone summary line, their Jaccard similarity is at least
/// `min_similarity`; the CLI passes `duplicate-min-similarity`, [`SIMILARITY_THRESHOLD`] by default.
/// Any value works: above 1.0 or NaN only exact copies join, below 0.5 the run is slower, and
/// blocks that share no shingle never join.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// use tooprolix::detect::duplicate::{SIMILARITY_THRESHOLD, duplicates};
/// use tooprolix::extract::extract;
///
/// // One line per Python source: rustdoc would hide a line starting with `# `.
/// let left = "import os\n# The retry budget here is small, and that matters:\n# the upstream throttles us.\n";
/// let right = "import os\n#   The retry budget here is small,\n#   and that matters: the\n#   upstream throttles us.\n";
///
/// let mut blocks = extract(Path::new("client.py"), left)?;
/// blocks.extend(extract(Path::new("server.py"), right)?);
///
/// let report = duplicates(&blocks, SIMILARITY_THRESHOLD);
/// assert_eq!(report.clusters.len(), 1);
/// let members = &report.clusters[0].members;
/// assert_eq!(members.len(), 2);
/// assert_eq!(members[0].path, Path::new("client.py"));
/// # Ok::<(), tooprolix::Error>(())
/// ```
#[must_use]
pub fn duplicates(blocks: &[ProseBlock], min_similarity: f64) -> Report<'_> {
    let mut blocks: Vec<&ProseBlock> = blocks.iter().filter(|block| is_compared(block)).collect();
    // Joined pairs are skipped below, so scoring order picks the edges scored: fix it here.
    blocks.sort_by(|left, right| {
        end_of(left)
            .cmp(&end_of(right))
            .then_with(|| left.raw.cmp(&right.raw))
            .then_with(|| left.public_reference.cmp(&right.public_reference))
            .then_with(|| left.code.cmp(&right.code))
    });
    // A set without shingles joins nothing, which leaves a lone summary its exact twins.
    let sets = shingle_sets(blocks.iter().map(|block| {
        if block.lone_summary {
            ""
        } else {
            block.narrative.as_str()
        }
    }));

    let mut components = Components::new(blocks.len());
    let group_of = exact_groups(&blocks, &mut components);

    let (mut comparisons, mut candidates) = (0, 0);
    for_each_candidate_pair(&sets, &group_of, min_similarity, |left, right| {
        candidates += 1;
        // A joined pair cannot change membership; scoring it made a dense cluster quadratic.
        if components.find(left) == components.find(right) {
            return;
        }
        comparisons += 1;
        let score = jaccard(&sets[left], &sets[right]);
        if score >= min_similarity {
            components.connect(left, right, score, &blocks);
        }
    });

    let mut clusters = components.into_clusters(&blocks);
    clusters.retain(|cluster| !is_reference_only(&cluster.members));

    Report {
        clusters,
        comparisons,
        candidates,
    }
}

/// Whether every copy is the reference of its own public object, so none can be deleted. Two
/// objects of the same code are one object copied, and that copy can.
fn is_reference_only(members: &[&ProseBlock]) -> bool {
    let mut seen = HashSet::new();
    members
        .iter()
        .all(|member| member.public_reference && member.code.is_none_or(|code| seen.insert(code)))
}

/// Whether `TPX003` compares this block: the block passes the size floor, and so do the words left
/// without its scaffolding. A parameter table must not lift `"""Send.` over the floor, and an
/// operator the narrative keeps is not a word.
///
/// Known residual: identical templated summaries of [`MIN_BLOCK_WORDS`]+ words still match at
/// 1.000 (`corpus/annotations.md` §1.5); no threshold can fix that.
fn is_compared(block: &ProseBlock) -> bool {
    block.is_comparable()
        && block
            .narrative
            .split_whitespace()
            .filter(|word| word.contains(char::is_alphanumeric))
            .count()
            >= MIN_BLOCK_WORDS
}

/// Connects every group of identical narratives and returns each block's group (its smallest
/// member by [`end_of`]), or `None` without an exact twin.
///
/// Connected as a star of `n - 1` edges at 1.0 with no Jaccard: the omitted edges are also 1.0,
/// so they cannot lower the minimum. The most-duplicated blocks fill the biggest index buckets, so
/// any candidate shortcut would drop them first. Centring on the smallest member keeps the edge
/// set, and so [`Cluster::weakest`], independent of input order.
fn exact_groups(blocks: &[&ProseBlock], components: &mut Components) -> Vec<Option<usize>> {
    // At most one entry per block.
    let mut by_text: HashMap<&str, Vec<usize>> = HashMap::with_capacity(blocks.len());
    for (position, block) in blocks.iter().enumerate() {
        by_text
            .entry(block.narrative.as_str())
            .or_default()
            .push(position);
    }

    let mut group_of: Vec<Option<usize>> = vec![None; blocks.len()];
    for members in by_text.values().filter(|members| members.len() > 1) {
        // Equal narratives differ only in coordinate, so the smallest is order-independent.
        let Some(&representative) = members
            .iter()
            .min_by_key(|&&member| blocks[member].coordinates())
        else {
            continue;
        };
        for &member in members {
            group_of[member] = Some(representative);
            if member != representative {
                components.connect(representative, member, 1.0, blocks);
            }
        }
    }
    group_of
}

/// How many of a set's rarest shingles to index so that no pair at or above `min_similarity` is
/// missed.
///
/// `J >= t` implies an overlap of at least `ceil(t * len)` on each side, and two sets with that
/// overlap share a shingle within these prefixes when both are ordered the same way (the prefix
/// filter of all-pairs similarity joins).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "set sizes are far below 2^53, and t * len is at most len"
)]
fn prefix_len(len: usize, min_similarity: f64) -> usize {
    let mut overlap = (min_similarity * len as f64).ceil() as usize;
    // The product can round up past a whole number (0.55 * 100); `jaccard` divides, so step back
    // while the overlap below still scores `t` on its own.
    while overlap > 0 && (overlap - 1) as f64 / len as f64 >= min_similarity {
        overlap -= 1;
    }
    // Above 1.0 no pair qualifies, so an empty prefix is exact.
    (len + 1).saturating_sub(overlap)
}

/// Calls `visit` once per pair of blocks that could reach `min_similarity`.
///
/// Exact: the pairs skipped provably score below the threshold. Indexing every shingle visited
/// every pair sharing a common phrase, which grew quadratically on real input. Pairs are
/// streamed, not collected: a `HashSet` of pairs is quadratic memory.
fn for_each_candidate_pair(
    sets: &[Vec<Shingle>],
    group_of: &[Option<usize>],
    min_similarity: f64,
    mut visit: impl FnMut(usize, usize),
) {
    let mut frequency = vec![0; sets.iter().flatten().max().map_or(0, |&gram| gram + 1)];
    for &gram in sets.iter().flatten() {
        frequency[gram] += 1;
    }
    // The gram breaks frequency ties, so the order is total and input-independent.
    let prefixes: Vec<Vec<Shingle>> = sets
        .iter()
        .map(|set| {
            // Collected from a slice so the prefix does not keep the full set's capacity.
            let mut ranked: Vec<(usize, Shingle)> =
                set.iter().map(|&gram| (frequency[gram], gram)).collect();
            ranked.sort_unstable();
            ranked.truncate(prefix_len(set.len(), min_similarity));
            ranked.iter().map(|&(_, gram)| gram).collect()
        })
        .collect();

    let mut index: Vec<Vec<usize>> = vec![Vec::new(); frequency.len()];
    // Vocabulary-sized: free it before the index grows.
    drop(frequency);
    for (position, prefix) in prefixes.iter().enumerate() {
        for &gram in prefix {
            index[gram].push(position);
        }
    }

    // `seen` is a dense marker, not a `HashSet`: hashing tens of millions of bucket entries was
    // the whole cost. Both buffers are reused across left blocks.
    let mut seen = vec![false; sets.len()];
    let mut partners: Vec<usize> = Vec::new();
    for left in 0..sets.len() {
        partners.clear();
        for &gram in &prefixes[left] {
            // One of `left`'s own grams, so its bucket contains `left`.
            let bucket = &index[gram];
            // Buckets are filled in ascending position order, so the tail after `left` holds
            // each pair once.
            for &right in &bucket[bucket.partition_point(|&position| position <= left)..] {
                debug_assert!(
                    left < right,
                    "buckets must be in ascending position order: {left} >= {right}"
                );
                if !seen[right] {
                    seen[right] = true;
                    partners.push(right);
                }
            }
        }
        for &right in &partners {
            seen[right] = false;
            // Exact twins were already connected arithmetically.
            if group_of[left].is_some() && group_of[left] == group_of[right] {
                continue;
            }
            visit(left, right);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::fmt::Write as _;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use super::{
        Components, Report, SIMILARITY_THRESHOLD, Shingle, duplicates, exact_groups,
        for_each_candidate_pair, jaccard, shingle_sets,
    };
    use crate::extract::{ProseBlock, ProseKind, compared_form, extract, narrative, normalize};

    /// A block built directly, for coordinates the parser cannot produce.
    fn block(
        path: &str,
        line_start: usize,
        line_end: usize,
        kind: ProseKind,
        text: &str,
    ) -> ProseBlock {
        ProseBlock {
            kind,
            path: PathBuf::from(path),
            line_start,
            line_end,
            normalized: normalize(text),
            narrative: narrative(text),
            lone_summary: compared_form(kind, text).1,
            public_reference: false,
            code: None,
            raw: text.to_owned(),
        }
    }

    /// Holds for direct public-API callers too, not only `extract` output.
    #[test]
    fn exact_one_line_twins_are_not_grouped() {
        let text = "one line with enough words to satisfy the measured word floor";
        let blocks = [
            block("left.py", 1, 1, ProseKind::Comment, text),
            block("right.py", 1, 1, ProseKind::Comment, text),
        ];

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert!(report.clusters.is_empty(), "got {:?}", report.clusters);
        assert_eq!(report.comparisons, 0, "exact twins are grouped, not scored");
    }

    #[test]
    fn near_one_line_twins_are_not_shingled() {
        // Arrange — six shared of eight total shingles: exactly the 0.75 threshold.
        let blocks = [
            block(
                "left.py",
                1,
                1,
                ProseKind::Comment,
                "the retry budget here is small because upstream throttles",
            ),
            block(
                "right.py",
                1,
                1,
                ProseKind::Comment,
                "the retry budget here is small because upstream waits",
            ),
        ];

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert!(report.clusters.is_empty(), "got {:?}", report.clusters);
        assert_eq!(report.comparisons, 0, "one-line blocks allocated shingles");
    }

    #[test]
    fn duplicate_internals_are_sized_from_eligible_borrowed_candidates() {
        // Arrange — excluded twins surround the eligible pair, so positions from the original
        // slice would index the wrong blocks.
        let text = "the retry budget here is deliberately small because upstream throttles us";
        let blocks = [
            block("excluded-a.py", 1, 1, ProseKind::Comment, text),
            block("eligible-a.py", 1, 2, ProseKind::Comment, text),
            block("eligible-b.py", 1, 2, ProseKind::Comment, text),
            block("excluded-b.py", 1, 1, ProseKind::Comment, text),
        ];
        let candidates: Vec<&ProseBlock> = blocks
            .iter()
            .filter(|block| block.is_large_enough())
            .collect();

        let mut components = Components::new(candidates.len());
        let group_of = exact_groups(&candidates, &mut components);
        let clusters = components.into_clusters(&candidates);

        assert_eq!(group_of, vec![Some(0), Some(0)]);
        assert_eq!(clusters.len(), 1);
        assert_eq!(
            clusters[0]
                .members
                .iter()
                .map(|block| block.path.as_path())
                .collect::<Vec<_>>(),
            vec![Path::new("eligible-a.py"), Path::new("eligible-b.py")]
        );
    }

    /// One rationale as a docstring; `CLIENT_PY` paraphrases it as a comment run.
    const RETRY_PY: &str = r#""""
Retries are capped at three attempts on purpose.

The upstream service rate limits us per minute, so a fourth attempt is refused anyway
and only makes the outage longer for every caller queued behind this one. Raising the
cap here without also raising the quota on their side would simply move the failure one
layer down.
"""
"#;

    const CLIENT_PY: &str = r"import os
# Retries are capped at three attempts on purpose.
# The upstream service rate limits us per minute, so a fourth attempt is rejected anyway
# and only makes the outage longer for every caller queued behind this one. Raising the
# cap here without also raising the quota on their side would just move the failure one
# layer down.
";

    /// `requests/src/requests/api.py:120-166` verbatim: three docstrings that are a reST field list
    /// under a summary differing in the verb. Raw string so `\*\*kwargs` keeps its bytes.
    const REQUESTS_API_PY: &str = r#"def post(url, data=None, json=None, **kwargs):
    r"""Sends a POST request.

    :param url: URL for the new :class:`Request` object.
    :param data: (optional) Dictionary, list of tuples, bytes, or file-like
        object to send in the body of the :class:`Request`.
    :param json: (optional) A JSON serializable Python object to send in the body of the :class:`Request`.
    :param \*\*kwargs: Optional arguments that ``request`` takes.
    :return: :class:`Response <Response>` object
    :rtype: requests.Response
    """

    return request("post", url, data=data, json=json, **kwargs)


def put(url, data=None, **kwargs):
    r"""Sends a PUT request.

    :param url: URL for the new :class:`Request` object.
    :param data: (optional) Dictionary, list of tuples, bytes, or file-like
        object to send in the body of the :class:`Request`.
    :param json: (optional) A JSON serializable Python object to send in the body of the :class:`Request`.
    :param \*\*kwargs: Optional arguments that ``request`` takes.
    :return: :class:`Response <Response>` object
    :rtype: requests.Response
    """

    return request("put", url, data=data, **kwargs)


def patch(url, data=None, **kwargs):
    r"""Sends a PATCH request.

    :param url: URL for the new :class:`Request` object.
    :param data: (optional) Dictionary, list of tuples, bytes, or file-like
        object to send in the body of the :class:`Request`.
    :param json: (optional) A JSON serializable Python object to send in the body of the :class:`Request`.
    :param \*\*kwargs: Optional arguments that ``request`` takes.
    :return: :class:`Response <Response>` object
    :rtype: requests.Response
    """

    return request("patch", url, data=data, **kwargs)
"#;

    /// `OpenHands/enterprise/server/routes/org_profiles.py:101-105` verbatim: half of a genuine
    /// finding at 0.885.
    const ORG_PROFILES_PY: &str = r"include_secrets: bool = True
# Set when the caller has no new key (UI key field left blank), so an
# existing profile's stored key survives instead of the snapshotted one.
preserve_existing_api_key: bool = False
";

    /// The other half (`settings_router.py:486-490`), one word apart.
    const SETTINGS_ROUTER_PY: &str = r"include_secrets: bool = True
# Set when the caller has no new key (UI key field left blank), so an
# existing profile's stored key survives instead of the snapshotted active one.
preserve_existing_api_key: bool = False
";

    fn extracted(files: &[(&str, &str)]) -> Vec<ProseBlock> {
        files
            .iter()
            .flat_map(|(path, source)| {
                extract(Path::new(path), source).expect("the fixture is valid Python")
            })
            .collect()
    }

    /// [`extracted`] as if no docstring were public reference: these fixtures pin how blocks
    /// cluster, and carry their prose in whatever object is shortest to write.
    fn corpus(files: &[(&str, &str)]) -> Vec<ProseBlock> {
        let mut blocks = extracted(files);
        for block in &mut blocks {
            block.public_reference = false;
        }
        blocks
    }

    #[test]
    fn a_tool_directive_does_not_lift_a_one_line_note_over_the_line_floor() {
        let source = "import os\n\
                      # Retain the established Agent API spelling for every external caller.\n\
                      # pylint: disable-next=invalid-name\n\
                      def listApps(self):\n    return 1\n";
        let blocks = corpus(&[("left.py", source), ("right.py", source)]);

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert!(report.clusters.is_empty(), "got {}", render(&report));
    }

    /// Each pair differs only in its tool directive, which `TPX003` does not read; without the
    /// directive no pair clears the floor or reads as prose.
    #[test]
    fn a_tool_directive_leaves_nothing_behind_for_the_floor_or_the_code_check() {
        for (case, prose) in [
            (
                "a blank line before the directive",
                "# Retain the established Agent API spelling for every external caller.\n\n",
            ),
            (
                "operators under the word floor",
                "# reject size > 0\n# or count < 0\n",
            ),
            (
                "commented-out code",
                "# timeout = settings.get(\"timeout\", 30)\n# retries = settings.get(\"retries\", 3)\n",
            ),
        ] {
            let left = format!("import os\n{prose}# pylint: disable-next=unused-import\nx = 1\n");
            let right =
                format!("import os\n{prose}# pylint: disable-next=wrong-import-order\nx = 1\n");
            let blocks = corpus(&[("left.py", &left), ("right.py", &right)]);

            let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

            assert!(
                report.clusters.is_empty(),
                "{case}: got {}",
                render(&report)
            );
        }
    }

    /// One cluster per line, in output order.
    fn render(report: &Report<'_>) -> String {
        let mut rendered = String::new();
        for cluster in &report.clusters {
            writeln!(rendered, "{cluster}").expect("writing into a String cannot fail");
        }
        rendered
    }

    /// `families` near-duplicate families of `FAMILY_SIZE` members plus `filler` unique blocks.
    ///
    /// Built directly to test pairing, not the parser. Paths do not ascend with arrival order, so
    /// the permutation test is not vacuous.
    fn synthetic_corpus(families: usize, filler: usize) -> Vec<ProseBlock> {
        const FAMILY_SIZE: usize = 4;
        /// 20 shared words + 1 distinct tail: intra-family pairs score 18/20, near but not exact.
        const FAMILY_WORDS: usize = 20;
        const FILLER_WORDS: usize = 14;
        /// Large enough that filler blocks almost never share a 3-gram.
        const VOCABULARY: u64 = 4096;

        let mut texts: Vec<String> = Vec::with_capacity(families * FAMILY_SIZE + filler);
        for family in 0..families {
            let mut base = String::new();
            for word in 0..FAMILY_WORDS {
                write!(base, "fam{family}word{word} ").expect("writing into a String cannot fail");
            }
            for member in 0..FAMILY_SIZE {
                texts.push(format!("{base}tail{family}x{member}"));
            }
        }
        // An LCG, not `rand`: no dependency, same corpus on every machine.
        let mut state: u64 = 0x2545_f491_4f6c_dd1d;
        for _ in 0..filler {
            let mut words = String::new();
            for _ in 0..FILLER_WORDS {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                write!(words, "w{} ", (state >> 33) % VOCABULARY)
                    .expect("writing into a String cannot fail");
            }
            texts.push(words);
        }

        texts
            .into_iter()
            .enumerate()
            .map(|(position, text)| ProseBlock {
                kind: ProseKind::Comment,
                path: PathBuf::from(format!("pkg/mod{}.py", position % 37)),
                line_start: position * 3 + 1,
                line_end: position * 3 + 2,
                normalized: normalize(&text),
                narrative: narrative(&text),
                lone_summary: false,
                public_reference: false,
                code: None,
                raw: text,
            })
            .collect()
    }

    #[test]
    fn a_rationale_written_twice_in_two_files_is_one_cluster() {
        let blocks = corpus(&[("client.py", CLIENT_PY), ("retry.py", RETRY_PY)]);
        assert_eq!(blocks.len(), 2, "the fixture must yield one block each");

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert_eq!(report.clusters.len(), 1, "got {:?}", report.clusters);
        let cluster = &report.clusters[0];
        assert_eq!(cluster.members.len(), 2, "got {:?}", cluster.members);
        assert_eq!(cluster.members[0].path, Path::new("client.py"));
        assert_eq!(cluster.members[1].path, Path::new("retry.py"));
        assert_eq!(cluster.members[0].kind, ProseKind::Comment);
        assert_eq!(cluster.members[1].kind, ProseKind::Docstring);
        // Pinned: 0.800 is what `corpus/measure.py` gives on this fixture.
        assert!(
            (cluster.weakest_score - 0.8).abs() < 1e-9,
            "expected J=0.800, got {}",
            cluster.weakest_score
        );
    }

    /// Comparing `raw` instead of the normalised text must turn this red.
    #[test]
    fn the_same_sentence_wrapped_differently_is_one_cluster() {
        let flat = "import os\n# The retry budget here is deliberately small, and that matters because the \
                    upstream\n\
                    # service rate limits us on every fourth call.\n";
        let wrapped = "import os\n#   The retry budget here is deliberately\n\
                       #        small, and that matters\n\
                       #   because the upstream service rate\n\
                       #\tlimits us on every fourth call.\n";
        let blocks = corpus(&[("flat.py", flat), ("wrapped.py", wrapped)]);
        assert_eq!(blocks.len(), 2, "got {blocks:?}");
        assert_ne!(blocks[0].raw, blocks[1].raw, "the raw texts must differ");

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert_eq!(report.clusters.len(), 1, "got {:?}", report.clusters);
        assert_eq!(report.clusters[0].members.len(), 2);
        assert!(
            (report.clusters[0].weakest_score - 1.0).abs() < 1e-9,
            "normalisation makes these identical; got {}",
            report.clusters[0].weakest_score
        );
    }

    /// The size floor lives in [`crate::extract`]; this goes through the detector to prove it is
    /// not bypassed. One real duplicate keeps an empty-report detector from passing.
    #[test]
    fn two_copies_of_a_short_docstring_are_not_a_finding() {
        let left = "class Client:\n    \"\"\"Initialize the class.\"\"\"\n\n\
                    # The retry budget here is deliberately small, and that matters because\n\
                    # the upstream service rate limits us on every fourth call.\n";
        let right = "class Server:\n    \"\"\"Initialize the class.\"\"\"\n\n\
                     # The retry budget here is deliberately small, and that matters because\n\
                     # the upstream service rate limits us on every fourth call.\n";
        let blocks = corpus(&[("left.py", left), ("right.py", right)]);

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert_eq!(
            report.clusters.len(),
            1,
            "only the long prose may be reported; got {:?}",
            report.clusters
        );
        for cluster in &report.clusters {
            for member in &cluster.members {
                assert!(
                    !member.normalized.contains("initialize the class"),
                    "the short docstring reached the detector: {member:?}"
                );
            }
        }
    }

    /// Without this, flagging everything that shares a word would pass.
    #[test]
    fn two_blocks_sharing_one_term_are_not_a_cluster() {
        let left = "import os\n# The retry budget is small because the upstream service rate limits us on\n\
                    # every fourth call, and a queue would only hide the problem.\n";
        let right = "import os\n# The retry budget is set by the operator, and every deployment reads it\n\
                     # from the environment before the first request is ever sent.\n";
        let blocks = corpus(&[("left.py", left), ("right.py", right)]);
        assert_eq!(blocks.len(), 2, "got {blocks:?}");

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert!(
            report.clusters.is_empty(),
            "shared words are not a duplicate; got {:?}",
            report.clusters
        );
        assert_eq!(
            report.comparisons, 0,
            "one shared phrase cannot reach the threshold, so the prefix filter never scores it"
        );
    }

    /// `requests/src/requests/api.py:123-166` verbatim: the docstrings share only a reST field
    /// list, and each callable needs its own table, so there is nothing to merge. Their narratives
    /// share no shingle.
    ///
    /// They scored 0.898, above genuine findings at 0.885 and 0.750, so no threshold separates them.
    #[test]
    fn a_shared_parameter_table_is_not_duplicate_prose() {
        let blocks = corpus(&[("api.py", REQUESTS_API_PY)]);
        assert_eq!(blocks.len(), 3, "the fixture must yield one block each");

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert!(
            report.clusters.is_empty(),
            "a repeated reference table is not duplicated prose; got {:?}",
            report.clusters
        );
    }

    /// The guard against overreach: a genuine copied rationale (0.885) with no scaffolding, so
    /// only a `narrative` that eats prose can silence it.
    #[test]
    fn a_rationale_copied_between_two_files_is_still_a_finding() {
        let blocks = corpus(&[
            ("org_profiles.py", ORG_PROFILES_PY),
            ("settings_router.py", SETTINGS_ROUTER_PY),
        ]);
        assert_eq!(blocks.len(), 2, "the fixture must yield one block each");

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert_eq!(report.clusters.len(), 1, "got {:?}", report.clusters);
        assert_eq!(report.clusters[0].members.len(), 2);
        assert!(
            report.clusters[0].weakest_score >= SIMILARITY_THRESHOLD,
            "got {}",
            report.clusters[0].weakest_score
        );
    }

    /// With scaffolding discarded nothing is left to duplicate. One real duplicate keeps an
    /// empty-report detector from passing.
    #[test]
    fn a_block_that_is_only_a_parameter_table_is_not_compared_at_all() {
        let table = "def send(payload, timeout):\n    \"\"\"\n    Args:\n        payload: the body to send, already encoded by the caller.\n        timeout: how long to wait for the server, in seconds.\n    \"\"\"\n\n\n\
                     # The retry budget here is deliberately small, and that matters because\n\
                     # the upstream service rate limits us on every fourth call.\n";
        let blocks = corpus(&[("left.py", table), ("right.py", table)]);
        assert_eq!(
            blocks.len(),
            4,
            "two docstrings and two comment runs: {blocks:?}"
        );

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert_eq!(
            report.clusters.len(),
            1,
            "only the prose may be reported; got {:?}",
            report.clusters
        );
        for member in &report.clusters[0].members {
            assert_eq!(member.kind, ProseKind::Comment, "got {member:?}");
        }
    }

    /// Discarding the `Args:` tables leaves each with the one word `send`; the exact path had no
    /// floor and matched them at 1.000. `is_compared` adds it.
    #[test]
    fn two_unrelated_callables_sharing_a_one_word_summary_are_not_a_finding() {
        let source = "def send_email(to, subject, body, retries):\n    \"\"\"Send.\n\n\
                      \x20   Args:\n\
                      \x20       to: the recipient address, already validated by the caller.\n\
                      \x20       subject: the subject line, trimmed to the provider's limit.\n\
                      \x20       body: the rendered message body.\n\
                      \x20       retries: how many times to retry a soft bounce.\n\
                      \x20   \"\"\"\n\n\n\
                      def send_packet(iface, payload, ttl, checksum):\n    \"\"\"Send.\n\n\
                      \x20   Args:\n\
                      \x20       iface: the interface to write the frame to.\n\
                      \x20       payload: the bytes to put on the wire.\n\
                      \x20       ttl: hop limit, decremented by every router on the path.\n\
                      \x20       checksum: the precomputed checksum, or None to compute one.\n\
                      \x20   \"\"\"\n";
        let blocks = corpus(&[("send.py", source)]);
        assert_eq!(blocks.len(), 2, "the fixture must yield one block each");

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert!(
            report.clusters.is_empty(),
            "one shared word is not one shared explanation; got {:?}",
            report.clusters
        );
    }

    /// The floor counts the words compared: the table lifted a seven-word summary over it.
    #[test]
    fn a_summary_under_the_word_floor_is_not_compared_whatever_its_table_holds() {
        let source = |summary: &str, table: &str| {
            format!(
                "def load(name):\n    \"\"\"{summary}\n\n    Args:\n        {table}\n    \"\"\"\n"
            )
        };
        let table = "name: the profile to load, or None for the default one.";
        let seven = source("Read the current version from the file.", table);
        let eight = source("Read the current release version from the file.", table);

        for (text, clusters) in [(&seven, 0), (&eight, 1)] {
            let blocks = corpus(&[("left.py", text), ("right.py", text)]);
            assert_eq!(blocks.len(), 2, "got {blocks:?}");

            let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

            assert_eq!(report.clusters.len(), clusters, "{text}");
        }
    }

    /// `help()` shows a public docstring with its own object, so no copy of it can go. A copy that is
    /// anything else can, and is reported with the public ones.
    #[test]
    fn copies_that_are_all_public_reference_are_not_reported() {
        const WHY: &str = "\"\"\"The cache keeps the old value for a minute,\n    so callers may see both of them.\"\"\"";
        let public = format!("def load():\n    {WHY}\n");
        for (copy, clusters) in [
            (format!("def fetch():\n    {WHY}\n"), 0),
            (format!("async def load():\n    {WHY}\n"), 0),
            (format!("class Cache:\n    {WHY}\n"), 0),
            (format!("class Cache:\n  def load(self):\n    {WHY}\n"), 0),
            (format!("if FAST:\n  def load():\n    {WHY}\n"), 0),
            (format!("{WHY}\n"), 0),
            (format!("def _load():\n    {WHY}\n"), 1),
            (format!("class Cache:\n  def __init__(self):\n    {WHY}\n"), 1),
            (format!("class _Cache:\n  def load(self):\n    {WHY}\n"), 1),
            (format!("def outer():\n  def load():\n    {WHY}\n"), 1),
            (format!("def outer():\n  class Cache:\n    {WHY}\n"), 1),
            (format!("def test_load():\n    {WHY}\n"), 1),
            (format!("class TestCache:\n  def load(self):\n    {WHY}\n"), 1),
            ("x = 1\n# The cache keeps the old value for a minute,\n# so callers may see both of them.\n".to_owned(), 1),
        ] {
            let blocks = extracted(&[("left.py", &public), ("right.py", &copy)]);
            assert_eq!(blocks.len(), 2, "got {blocks:?}");

            let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

            assert_eq!(report.clusters.len(), clusters, "{copy}");
        }
    }

    /// A class holds the code of its methods, so a change in one makes it another class.
    #[test]
    fn a_copied_class_is_compared_with_its_documented_methods() {
        let class = |name: &str, limit: usize| {
            let doc = |text: &str, pad: &str| format!("{pad}\"\"\"{text}\n{pad}{text}\"\"\"\n");
            format!(
                "class {name}:\n{}    size = 1\n    def load(self):\n{}        value = read()\n        \
                 return value\n    def store(self):\n{}        check({limit})\n        write()\n",
                doc("The cache keeps the old value for a minute.", "    "),
                doc(
                    "Loading waits for the writer that holds the lock.",
                    "        "
                ),
                doc(
                    "Storing drops the oldest entry once it is full.",
                    "        "
                ),
            )
        };
        for (limit, clusters) in [(5, 3), (6, 1)] {
            let blocks = extracted(&[
                ("a.py", &class("Cache", 5)),
                ("b.py", &class("Store", limit)),
            ]);

            let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

            assert_eq!(report.clusters.len(), clusters, "{limit}");
        }
    }

    /// Hashing a body once per enclosing class took 16 s on a 4 MiB file of 800 nested classes.
    #[test]
    fn nested_classes_do_not_hash_their_code_once_per_level() {
        const DEPTH: usize = 600;
        let mut source = String::new();
        for level in 0..DEPTH {
            let (outer, inner) = ("\t".repeat(level), "\t".repeat(level + 1));
            write!(
                source,
                "{outer}class C:\n{inner}\"\"\"The cache keeps the old value for a minute,\n\
                 so callers may see both of them.\"\"\"\n{inner}x = 0\n"
            )
            .expect("writing into a String cannot fail");
        }
        writeln!(
            source,
            "{}{}x = 0",
            "\t".repeat(DEPTH),
            "x=0;".repeat(50_000)
        )
        .expect("writing into a String cannot fail");

        let started = Instant::now();
        let blocks = extracted(&[("a.py", &source)]);

        assert_eq!(
            blocks.iter().filter(|block| block.code.is_some()).count(),
            DEPTH
        );
        let took = started.elapsed();
        assert!(took < Duration::from_secs(3), "{took:?}");
    }

    /// Two sources under one path, as a library caller can pass them: whichever arrives first, the
    /// private copy counts.
    #[test]
    fn a_private_copy_at_a_public_address_counts_in_either_order() {
        let source = |name: &str| {
            format!(
                "def {name}():\n    \"\"\"The cache keeps the old value for a minute,\n    \
                 so callers may see both of them.\"\"\"\n"
            )
        };
        let (public, private, other) = (source("load"), source("_load"), source("fetch"));
        for files in [
            [
                ("a.py", public.as_str()),
                ("a.py", &private),
                ("b.py", &other),
            ],
            [("a.py", &private), ("a.py", &public), ("b.py", &other)],
        ] {
            let blocks = extracted(&files);

            let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

            assert_eq!(report.clusters.len(), 1, "{files:?}");
        }
    }

    /// A function copied whole is one function to keep, however public its docstring is.
    #[test]
    fn public_reference_over_copied_code_is_reported() {
        const WHY: &str = "\"\"\"The cache keeps the old value for a minute,\n    so callers may see both of them.\"\"\"";
        let source =
            |head: &str, body: &str| format!("{head}\n    {WHY}\n    value = read()\n{body}");
        let load = source("def load():", "    return value\n");
        for (copy, clusters) in [
            (source("def fetch():", "    return value\n"), 1),
            (
                source("def load():", "    # Same code.\n\n    return  value\n"),
                1,
            ),
            (source("def load():", "    return values\n"), 0),
            (source("def load():", "    return value\n    done()\n"), 0),
            (source("class Cache:", "    return_value = 1\n"), 0),
        ] {
            let blocks = extracted(&[("left.py", &load), ("right.py", &copy)]);

            let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

            assert_eq!(report.clusters.len(), clusters, "{copy}");
        }

        // A checkout with other line endings is a copy; a module's code is not compared.
        let module = "\"\"\"The cache keeps the old value for a minute,\nso callers may see both of them.\"\"\"\n\
                      value = read()\npublish(value)\n";
        let text = source("def load():", "    text = '''a\nb'''\n");
        for (left, right, clusters) in [
            (module.to_owned(), module.to_owned(), 0),
            (text.clone(), text.replace('\n', "\r\n"), 1),
        ] {
            let blocks = extracted(&[("left.py", &left), ("right.py", &right)]);

            let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

            assert_eq!(report.clusters.len(), clusters, "{right:?}");
        }

        // One statement is a call every wrapper of the same thing makes.
        let wrapper = format!("def load():\n    {WHY}\n    return read()\n");
        let blocks = extracted(&[("left.py", &wrapper), ("right.py", &wrapper)]);
        assert!(
            duplicates(&blocks, SIMILARITY_THRESHOLD)
                .clusters
                .is_empty()
        );
    }

    #[test]
    fn a_module_docstring_is_public_reference_unless_the_file_is_private_or_a_test() {
        let text = "\"\"\"The cache keeps the old value for a minute,\nso callers may see both of them.\"\"\"\n";
        for (path, clusters) in [
            ("pkg/api.py", 0),
            ("pkg/__init__.py", 0),
            ("pkg/_cache.py", 1),
            ("pkg/test_cache.py", 1),
        ] {
            let blocks = extracted(&[("left.py", text), (path, text)]);

            let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

            assert_eq!(report.clusters.len(), clusters, "{path}");
        }
    }

    /// A heading between two rulings is one line of prose, below the two-line floor.
    #[test]
    fn a_ruling_is_not_a_line_of_prose() {
        let title = "# Everything the retry loop needs to know about the upstream limits\n";
        for (note, clusters) in [
            (format!("# ------------\n{title}# ------------\n"), 0),
            (format!("#### ====\n{title}#\n"), 0),
            (
                format!("# ------------\n{title}# and about the quota.\n# ------------\n"),
                1,
            ),
            (format!("{title}# > 0\n"), 1),
        ] {
            let source = format!("x = 1\n{note}");
            let blocks = corpus(&[("left.py", &source), ("right.py", &source)]);
            assert_eq!(blocks.len(), 2, "got {blocks:?}");

            let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

            assert_eq!(report.clusters.len(), clusters, "{note}");
        }
    }

    /// Nobody can merge what a generator writes. Prose about generated things is not such a notice.
    #[test]
    fn a_file_that_says_it_is_generated_is_not_compared() {
        let note = "x = 1\n# The cache keeps the old value for a minute,\n# so callers may see both of them.\n";
        for (header, clusters) in [
            (
                "# Generated by the protocol buffer compiler.  DO NOT EDIT!\n",
                0,
            ),
            (
                "# generated by datamodel-codegen:\n#   filename: api.json\n",
                0,
            ),
            ("# -*- coding: utf-8 -*-\n\n# @generated\n", 0),
            (
                "\"\"\"Checks.\n\nGenerated from contract.json.\n\"\"\"\n",
                0,
            ),
            (
                "\"\"\"Auto-generated event classes. Do not edit manually.\"\"\"\n",
                0,
            ),
            ("\"\"\"This file automatically generated by lcm.\"\"\"\n", 0),
            ("r\"\"\"Generated by protoc.\"\"\"\n", 0),
            ("\u{feff}# generated by datamodel-codegen:\r\n", 0),
            (
                "\"\"\"Links that are\ngenerated by the server and read back.\n\"\"\"\n",
                1,
            ),
            (
                "\"\"\"Generated tasks: the samples class of the recipe.\"\"\"\n",
                1,
            ),
            (
                "\"\"\"Do not edit: a change here moves every benchmark.\"\"\"\n",
                1,
            ),
            ("import os\n# Generated by hand.\ny = 2\n", 1),
        ] {
            let source = format!("{header}{note}");
            let blocks = extracted(&[("left.py", &source), ("right.py", &source)]);

            let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

            assert_eq!(report.clusters.len(), clusters, "{header}");
            let notes = blocks
                .iter()
                .filter(|block| block.raw.contains("# so callers"));
            assert_eq!(notes.count(), 2, "volume still counts it: {header}");
        }
    }

    /// A lone summary line is a template filled in per callable, so one changed word is a
    /// different claim; a byte-identical one still has an owner to cite.
    #[test]
    fn a_lone_summary_line_joins_only_an_exact_twin() {
        let source = |verb: &str, rest: &str| {
            format!(
                "def change(flag):\n    \"\"\"{verb} a feature flag for one organization, admin only.\n\n\
                 {rest}    Args:\n        flag: the flag to change, by its public name.\n    \"\"\"\n"
            )
        };
        let why = "    The cache keeps the old value for a minute, so callers may see both.\n\n";
        for (rest, right, clusters) in [("", "Disable", 0), ("", "Enable", 1), (why, "Disable", 1)]
        {
            let (left, right) = (source("Enable", rest), source(right, rest));
            let blocks = corpus(&[("left.py", &left), ("right.py", &right)]);
            assert_eq!(blocks.len(), 2, "got {blocks:?}");

            // 0.5: one of the nine words is the whole difference, and it is the first.
            let report = duplicates(&blocks, 0.5);

            assert_eq!(report.clusters.len(), clusters, "{left}\n{right}");
        }
    }

    /// The string prefix opens the literal; it is not a line of the summary, nor a word of it.
    #[test]
    fn a_string_prefix_is_not_part_of_a_lone_summary() {
        let source = |prefix: &str, verb: &str| {
            format!(
                "def change(flag):\n    {prefix}\"\"\"\n    {verb} a feature flag for one organization, admin \
                 only.\n\n    Args:\n        flag: the flag to change, by its public name.\n    \"\"\"\n"
            )
        };
        let plain = corpus(&[("plain.py", &source("", "Enable"))]);
        for prefix in ["r", "u", "R"] {
            let (left, right) = (source(prefix, "Enable"), source(prefix, "Disable"));
            let blocks = corpus(&[("left.py", &left), ("right.py", &right)]);

            let report = duplicates(&blocks, 0.5);

            assert_eq!(report.clusters.len(), 0, "{left}\n{right}");
            assert_eq!(blocks[0].narrative, plain[0].narrative, "{left}");
        }
    }

    /// An operator is compared but is not a word: it cannot be the eighth word of the floor.
    #[test]
    fn an_operator_does_not_lift_a_summary_over_the_word_floor() {
        for (summary, clusters) in [
            ("Reject when size > 0 to prevent overflow.", 0),
            ("Reject when the size > 0 to prevent overflow.", 1),
        ] {
            let source = format!(
                "def check(size):\n    \"\"\"{summary}\n\n    Args:\n        size: the value to check \
                 before it is stored.\n    \"\"\"\n"
            );
            let blocks = corpus(&[("left.py", &source), ("right.py", &source)]);

            let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

            assert_eq!(report.clusters.len(), clusters, "{summary}");
        }
    }

    /// The normaliser used to erase `>`, scoring opposite claims at 1.000 (`corpus/annotations.md`
    /// §3).
    ///
    /// Pins only that the score is below 1.0, not that nothing is reported: the pair scores 0.769,
    /// the same as genuine findings, so suppressing it is a threshold question. The fix moves it
    /// from the unthresholded exact path to the near path.
    #[test]
    fn two_statements_differing_only_by_a_comparison_operator_are_not_an_exact_match() {
        // Arrange — two lines each, so both clear MIN_BLOCK_LINES; identical but for the operator.
        let greater = "import os\n# Ensure that a byte stream with size > 0 will not set both a Content-Length\n\
                       # and a Transfer-Encoding header on the outgoing request.\n";
        let less = "import os\n# Ensure that a byte stream with size < 0 will not set both a Content-Length\n\
                    # and a Transfer-Encoding header on the outgoing request.\n";
        let blocks = corpus(&[("greater.py", greater), ("less.py", less)]);
        assert_eq!(blocks.len(), 2, "the fixture must yield one block each");
        // `narrative` keeps the operator; `normalized` is the counting form and still erases it.
        assert_ne!(
            blocks[0].narrative, blocks[1].narrative,
            "the operator must survive into the compared form, or nothing below can distinguish them"
        );
        assert_eq!(
            blocks[0].normalized, blocks[1].normalized,
            "the counting form must be untouched by this fix — the volume limits were measured in it"
        );

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        for cluster in &report.clusters {
            assert!(
                cluster.weakest_score < 1.0,
                "`> 0` and `< 0` are opposite claims and must never score as the same text; got {cluster:?}"
            );
        }
    }

    /// `members.len() == 5` stops "one finding" from being met by dropping blocks. Two copies are
    /// wrapped differently, so `comparisons == 0` fails if groups are keyed on `raw`.
    #[test]
    fn a_group_of_identical_blocks_is_one_cluster_counted_without_comparing_them() {
        let flat = "import os\n# The retry budget here is deliberately small, and that matters because\n\
                    # the upstream service rate limits us on every fourth call.\n";
        let wrapped = "import os\n#   The retry budget here is deliberately\n\
                       #   small, and that matters because the\n\
                       #\tupstream service rate limits us on every fourth call.\n";
        let blocks = corpus(&[
            ("a.py", flat),
            ("b.py", flat),
            ("c.py", flat),
            ("d.py", wrapped),
            ("e.py", wrapped),
        ]);
        assert_eq!(blocks.len(), 5, "got {blocks:?}");
        assert!(
            blocks
                .iter()
                .all(|block| block.normalized == blocks[0].normalized),
            "all five must normalise to one text: {blocks:?}"
        );

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert_eq!(report.clusters.len(), 1, "got {:?}", report.clusters);
        assert_eq!(
            report.clusters[0].members.len(),
            5,
            "one finding, but all five addresses; got {:?}",
            report.clusters[0].members
        );
        assert!(
            (report.clusters[0].weakest_score - 1.0).abs() < f64::EPSILON,
            "every edge of an exact group scores 1.0 by definition"
        );
        assert_eq!(
            report.comparisons, 0,
            "an exact group needs no Jaccard computation at all"
        );
    }

    /// One address handed in repeatedly (a symlink, a walker yielding a path twice) is not
    /// duplicated prose. A genuine twin still yields a cluster of exactly two addresses.
    #[test]
    fn a_block_handed_in_twice_is_one_address_and_not_a_finding_by_itself() {
        let source = "import os\n# The retry budget here is deliberately small, and that matters because\n\
                      # the upstream service rate limits us on every fourth call.\n";
        let alone = corpus(&[("a.py", source), ("a.py", source), ("a.py", source)]);
        let with_a_real_twin = corpus(&[
            ("a.py", source),
            ("a.py", source),
            ("a.py", source),
            ("b.py", source),
        ]);
        assert_eq!((alone.len(), with_a_real_twin.len()), (3, 4));

        let alone_report = duplicates(&alone, SIMILARITY_THRESHOLD);
        let twinned_report = duplicates(&with_a_real_twin, SIMILARITY_THRESHOLD);

        assert!(
            alone_report.clusters.is_empty(),
            "one address handed in three times is not duplicated prose; got {:?}",
            alone_report.clusters
        );
        assert_eq!(twinned_report.clusters.len(), 1);
        assert_eq!(
            twinned_report.clusters[0]
                .members
                .iter()
                .map(|member| member.path.as_path())
                .collect::<Vec<_>>(),
            vec![Path::new("a.py"), Path::new("b.py")],
            "the repeated block is one member, not three"
        );
    }

    /// The edge between two copies of one address must not leak back as `weakest a.py ~ a.py`.
    #[test]
    fn the_weakest_link_is_never_a_block_against_itself() {
        let source = "import os\n# The retry budget here is deliberately small, and that matters because\n\
                      # the upstream service rate limits us on every fourth call.\n";
        let blocks = corpus(&[("a.py", source), ("a.py", source), ("b.py", source)]);

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert_eq!(
            render(&report),
            "a.py:2-3, b.py:2-3: duplicate prose (weakest a.py:2-3 ~ b.py:2-3, similarity 1.000)\n"
        );
    }

    /// The blocks agree on path and line but differ in `raw`, which `Display` hides: `weakest`
    /// must point at members, and the dedup survivor must not depend on arrival order.
    #[test]
    fn the_report_holds_the_same_blocks_whatever_order_they_arrive_in() {
        // Arrange — same coordinate and normalised text, different `raw`; plus a twin elsewhere.
        let loud = "Retry budget is SMALL, and that matters here for us!";
        let quiet = "retry budget is small and that matters here for us";
        let forward = vec![
            block("a.py", 1, 2, ProseKind::Comment, loud),
            block("a.py", 1, 2, ProseKind::Comment, quiet),
            block("b.py", 1, 2, ProseKind::Comment, quiet),
        ];
        let reversed: Vec<ProseBlock> = forward.iter().rev().cloned().collect();
        assert_eq!(forward[0].normalized, forward[1].normalized);
        assert_ne!(forward[0].raw, forward[1].raw);

        let forward_report = duplicates(&forward, SIMILARITY_THRESHOLD);
        let reversed_report = duplicates(&reversed, SIMILARITY_THRESHOLD);

        for report in [&forward_report, &reversed_report] {
            let cluster = &report.clusters[0];
            for end in [cluster.weakest.0, cluster.weakest.1] {
                assert!(
                    cluster
                        .members
                        .iter()
                        .any(|member| std::ptr::eq(*member, end)),
                    "the weakest link names a block that is not a member: {end:?}"
                );
            }
        }
        let raws = |report: &Report<'_>| {
            let cluster = &report.clusters[0];
            (
                cluster
                    .members
                    .iter()
                    .map(|member| member.raw.clone())
                    .collect::<Vec<_>>(),
                cluster.weakest.0.raw.clone(),
                cluster.weakest.1.raw.clone(),
            )
        };
        assert_eq!(raws(&forward_report), raws(&reversed_report));
    }

    /// Two blocks can share a coordinate; the text breaks the tie. `raw` sorts the opposite way
    /// (`Zebra` < `apple` in bytes), so the `raw` tie-break cannot stand in for the text.
    #[test]
    fn members_are_ordered_by_what_they_say_when_the_coordinate_ties() {
        // Arrange — two blocks on a.py:1-2 with different texts, plus a partner that clusters them.
        let tail = "rationale about the retry budget and the upstream rate limit here";
        let forward = vec![
            block("a.py", 1, 2, ProseKind::Comment, &format!("Zebra {tail}")),
            block("a.py", 1, 2, ProseKind::Comment, &format!("apple {tail}")),
            block("b.py", 1, 2, ProseKind::Comment, &format!("cherry {tail}")),
        ];
        let reversed: Vec<ProseBlock> = forward.iter().rev().cloned().collect();

        let forward_report = duplicates(&forward, SIMILARITY_THRESHOLD);
        let reversed_report = duplicates(&reversed, SIMILARITY_THRESHOLD);

        for report in [&forward_report, &reversed_report] {
            assert_eq!(report.clusters.len(), 1, "got {:?}", report.clusters);
            let texts: Vec<&str> = report.clusters[0]
                .members
                .iter()
                .map(|member| member.normalized.split(' ').next().unwrap_or_default())
                .collect();
            assert_eq!(texts, vec!["apple", "zebra", "cherry"]);
        }
    }

    /// Eight clusters share the smallest coordinate; a coordinates-only key leaves their order to
    /// a `HashMap`. Eight, because with two a broken key passes half the time.
    #[test]
    fn clusters_are_ordered_by_what_their_smallest_member_says_when_the_coordinate_ties() {
        let mut blocks = Vec::new();
        for family in 0..8 {
            let mut text = String::new();
            for word in 0..12 {
                write!(text, "t{family}word{word} ").expect("writing into a String cannot fail");
            }
            blocks.push(block("a.py", 1, 2, ProseKind::Comment, &text));
            blocks.push(block(
                &format!("z{family}.py"),
                1,
                2,
                ProseKind::Comment,
                &text,
            ));
        }

        let rendered = render(&duplicates(&blocks, SIMILARITY_THRESHOLD));

        let partners: Vec<&str> = rendered
            .lines()
            .filter_map(|line| line.split(", ").nth(1))
            .filter_map(|rest| rest.split(':').next())
            .collect();
        assert_eq!(
            partners,
            vec![
                "z0.py", "z1.py", "z2.py", "z3.py", "z4.py", "z5.py", "z6.py", "z7.py",
            ]
        );
    }

    /// One cluster, so only member order can move the bytes; blocks arrive in descending order.
    #[test]
    fn members_are_ordered_by_where_they_are_not_by_when_they_arrived() {
        let source = "import os\n# The retry budget here is deliberately small, and that matters because\n\
                      # the upstream service rate limits us on every fourth call.\n";
        let blocks = corpus(&[("c.py", source), ("b.py", source), ("a.py", source)]);

        let rendered = render(&duplicates(&blocks, SIMILARITY_THRESHOLD));

        assert_eq!(
            rendered,
            "a.py:2-3, b.py:2-3, c.py:2-3: duplicate prose \
             (weakest a.py:2-3 ~ b.py:2-3, similarity 1.000)\n"
        );
    }

    /// Two `HashMap`s in one process iterate in different orders, so hash order leaking is caught.
    #[test]
    fn two_runs_over_the_same_corpus_give_byte_identical_output() {
        let blocks = synthetic_corpus(12, 40);

        let first = render(&duplicates(&blocks, SIMILARITY_THRESHOLD));
        let second = render(&duplicates(&blocks, SIMILARITY_THRESHOLD));

        assert_eq!(
            first.lines().count(),
            12,
            "AC2 of the issue: determinism is only proved on a NON-empty finding set"
        );
        assert_eq!(first, second);
    }

    /// Catches arrival-order leaks the two-run test cannot: member order, star centre, first-seen
    /// minimum.
    #[test]
    fn permuting_the_input_gives_byte_identical_output() {
        let blocks = synthetic_corpus(12, 40);
        let reversed: Vec<ProseBlock> = blocks.iter().rev().cloned().collect();

        let forward = render(&duplicates(&blocks, SIMILARITY_THRESHOLD));
        let backward = render(&duplicates(&reversed, SIMILARITY_THRESHOLD));

        assert!(
            forward.lines().count() >= 10,
            "at least 10 findings, or the comparison is decoration; got {}",
            forward.lines().count()
        );
        assert_eq!(forward, backward);
    }

    /// `synthetic_corpus` has no exact groups. An arrival-order star centre keeps every score but
    /// changes which all-1.0 pair is named weakest.
    #[test]
    fn permuting_an_exact_group_gives_byte_identical_output() {
        let source = "import os\n# The retry budget here is deliberately small, and that matters because\n\
                      # the upstream service rate limits us on every fourth call.\n";
        let forward_blocks = corpus(&[
            ("a.py", source),
            ("b.py", source),
            ("c.py", source),
            ("d.py", source),
        ]);
        let reversed: Vec<ProseBlock> = forward_blocks.iter().rev().cloned().collect();

        let forward = render(&duplicates(&forward_blocks, SIMILARITY_THRESHOLD));
        let backward = render(&duplicates(&reversed, SIMILARITY_THRESHOLD));

        assert_eq!(
            forward.lines().count(),
            1,
            "one cluster, or this proves nothing"
        );
        assert_eq!(forward, backward);
    }

    /// Asserts how comparisons grow, not their share of `n(n-1)/2`, which falls with `n` by
    /// construction. Doubling `n` should roughly double them; full enumeration quadruples them.
    #[test]
    fn bench_smoke_comparisons_grow_no_faster_than_the_corpus() {
        // Arrange — n and 2n, families doubled with the filler.
        let small = synthetic_corpus(250, 4_000);
        let large = synthetic_corpus(500, 8_000);
        assert_eq!((small.len(), large.len()), (5_000, 10_000));

        let small_started = std::time::Instant::now();
        let small_report = duplicates(&small, SIMILARITY_THRESHOLD);
        let small_elapsed = small_started.elapsed();
        let large_started = std::time::Instant::now();
        let large_report = duplicates(&large, SIMILARITY_THRESHOLD);
        let large_elapsed = large_started.elapsed();

        for (n, report, elapsed) in [
            (small.len(), &small_report, small_elapsed),
            (large.len(), &large_report, large_elapsed),
        ] {
            #[allow(
                clippy::cast_precision_loss,
                reason = "an observation printed for humans, not a value anything branches on"
            )]
            let share = 100.0 * report.comparisons as f64 / (n * (n - 1) / 2) as f64;
            println!(
                "n={n}: comparisons={} ({share:.2}% of n(n-1)/2), clusters={}, {elapsed:?}",
                report.comparisons,
                report.clusters.len(),
            );
        }
        // Every family whole, and all C(4, 2) = 6 pairs per family generated: a cluster survives a
        // lost edge, so only the comparison count catches a dropping index.
        for (families, report) in [(250, &small_report), (500, &large_report)] {
            assert_eq!(
                report.clusters.len(),
                families,
                "one cluster per planted family, and no two families merged"
            );
            assert!(
                report
                    .clusters
                    .iter()
                    .all(|cluster| cluster.members.len() == 4),
                "every planted family is whole"
            );
            assert!(
                report.candidates >= families * 6,
                "the index dropped candidate pairs: {} < {}",
                report.candidates,
                families * 6
            );
        }

        #[allow(
            clippy::cast_precision_loss,
            reason = "comparison counts here are ~10^3, exact in f64"
        )]
        let growth = large_report.candidates as f64 / small_report.candidates as f64;
        assert!(
            growth <= 2.5,
            "doubling n multiplied the candidates by {growth:.2} \
             ({} -> {}); full enumeration is 4.0",
            small_report.candidates,
            large_report.candidates
        );
    }

    #[test]
    fn the_similarity_threshold_is_the_measured_constant() {
        assert!((SIMILARITY_THRESHOLD - 0.75).abs() < f64::EPSILON);
    }

    /// Pins `>=`: 14.2% of corpus near-findings sit exactly on 3/4. Seven shingles each, six
    /// shared, eight in the union, so 6/8 is exact in floating point.
    #[test]
    fn a_pair_exactly_on_the_threshold_is_a_cluster() {
        let left = "import os\n# the retry budget here is small\n# because upstream throttles\n";
        let right = "import os\n# the retry budget here is small\n# because upstream waits\n";
        let blocks = corpus(&[("left.py", left), ("right.py", right)]);
        assert_eq!(blocks.len(), 2, "got {blocks:?}");

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        // Assert — the score first, so a fixture drifting off the boundary fails loudly.
        assert_eq!(report.comparisons, 1, "the pair must have been scored");
        assert_eq!(report.clusters.len(), 1, "got {:?}", report.clusters);
        let score = report.clusters[0].weakest_score;
        assert!(
            (score - 0.75).abs() < 1e-12,
            "the fixture must sit exactly on the threshold, not near it; got {score}"
        );
    }

    /// `min_similarity` is the edge test: 6/8 joins at 0.75 and not at 0.8, and exact copies
    /// join at any minimum.
    #[test]
    fn a_higher_minimum_drops_the_near_edge_but_keeps_exact_copies() {
        let left = "import os\n# the retry budget here is small\n# because upstream throttles\n";
        let right = "import os\n# the retry budget here is small\n# because upstream waits\n";
        let blocks = corpus(&[("copy.py", left), ("left.py", left), ("right.py", right)]);

        let sizes = |minimum: f64| -> Vec<usize> {
            duplicates(&blocks, minimum)
                .clusters
                .iter()
                .map(|cluster| cluster.members.len())
                .collect()
        };

        assert_eq!(sizes(0.75), [3]);
        assert_eq!(sizes(0.8), [2]);
        assert_eq!(sizes(1.0), [2]);
    }

    /// `0.55 * 100` is `55.00000000000001`, so a bare `ceil` asks for 56 shared shingles and
    /// cuts the long block's prefix to the 45 shingles the short block lacks.
    #[test]
    fn a_pair_on_a_minimum_that_rounds_up_in_floating_point_is_still_found() {
        let words: Vec<String> = (0..102).map(|index| format!("word{index}")).collect();
        let long = format!(
            "import os\n# {}\n# {}\n",
            words[..51].join(" "),
            words[51..].join(" ")
        );
        let short = format!(
            "import os\n# {}\n# {}\n",
            words[..28].join(" "),
            words[28..57].join(" ")
        );
        let blocks = corpus(&[("long.py", &long), ("short.py", &short)]);

        let report = duplicates(&blocks, 0.55);

        assert_eq!(report.clusters.len(), 1, "got {:?}", report.clusters);
        let score = report.clusters[0].weakest_score;
        assert!(
            (score - 0.55).abs() < 1e-12,
            "the fixture must score 55/100, got {score}"
        );
    }

    /// The library takes any `f64`: above 1.0 or NaN no near pair qualifies, and nothing overflows.
    #[test]
    fn a_minimum_above_one_or_nan_finds_no_near_pair_and_does_not_panic() {
        let left = "import os\n# the retry budget here is small\n# because upstream throttles\n";
        let right = "import os\n# the retry budget here is small\n# because upstream waits\n";
        let blocks = corpus(&[("left.py", left), ("right.py", right)]);

        for minimum in [2.0, f64::NAN] {
            let report = duplicates(&blocks, minimum);

            assert!(
                report.clusters.is_empty(),
                "{minimum}: got {:?}",
                report.clusters
            );
        }
    }

    /// Member identity is coordinate and text; keying on coordinate alone drops a real address.
    #[test]
    fn blocks_sharing_a_coordinate_but_not_a_text_are_distinct_members() {
        // Arrange — one path label, two different sources, so two blocks land on `a.py` lines 2-3.
        let base = "import os\n# the retry budget here is deliberately small\n# because upstream service rate limits";
        let blocks = corpus(&[
            ("a.py", &format!("{base} us often enough\n")),
            ("a.py", &format!("{base} us\n")),
            ("b.py", &format!("{base}\n")),
        ]);
        assert_eq!(blocks.len(), 3, "got {blocks:?}");
        assert_eq!(
            (blocks[0].line_start, blocks[0].line_end),
            (blocks[1].line_start, blocks[1].line_end),
            "the two a.py blocks must share a coordinate, or this proves nothing"
        );
        assert_ne!(blocks[0].normalized, blocks[1].normalized);

        // Act — twice: equal keys are where hash order leaks.
        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);
        let first = render(&report);
        let second = render(&duplicates(&blocks, SIMILARITY_THRESHOLD));

        assert_eq!(report.clusters.len(), 1, "got {:?}", report.clusters);
        assert_eq!(
            report.clusters[0].members.len(),
            3,
            "three distinct blocks, three addresses:\n{first}"
        );
        assert_eq!(first, second);
        // Pairs score 0.769/0.846/0.909; the 0.769 pair closes the triangle and is never scored.
        assert!(
            first.contains("0.846"),
            "the weaker joining edge is 0.846:\n{first}"
        );
    }

    /// The exact and near paths meet in one union-find. The candidate exclusion must require both
    /// ends in one group; checking only the lower end would drop `c.py`.
    #[test]
    fn an_exact_group_member_is_still_compared_with_a_non_twin() {
        // Arrange — a.py and b.py are exact twins after normalisation; c.py is a near duplicate.
        let twin = "import os\n# the retry budget here is deliberately small, and that matters because\n\
                    # the upstream service rate limits us on every fourth call.\n";
        let rewrapped = "import os\n#   the retry budget here is deliberately small, and that matters because\n\
                         #\tthe upstream service rate limits us on every fourth call.\n";
        let near = "import os\n# the retry budget here is deliberately small, and that matters because\n\
                    # the upstream service rate limits us on every fourth request.\n";
        let blocks = corpus(&[("a.py", twin), ("b.py", rewrapped), ("c.py", near)]);
        assert_eq!(blocks.len(), 3, "got {blocks:?}");
        assert_eq!(
            blocks[0].normalized, blocks[1].normalized,
            "a.py and b.py must be an exact group"
        );
        assert_ne!(blocks[0].normalized, blocks[2].normalized);

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert_eq!(
            report.clusters.len(),
            1,
            "the exact group and its near duplicate are one finding; got {:?}",
            report.clusters
        );
        assert_eq!(
            report.clusters[0]
                .members
                .iter()
                .map(|member| member.path.as_path())
                .collect::<Vec<_>>(),
            vec![Path::new("a.py"), Path::new("b.py"), Path::new("c.py")],
            "all three addresses, or the near block was dropped"
        );
        assert_eq!(
            report.candidates, 2,
            "exactly the two mixed pairs are candidates; the twin pair is arithmetic"
        );
        assert_eq!(
            report.comparisons, 1,
            "the first mixed pair joins c.py to the group, so the second is not scored"
        );
    }

    /// A dense near-duplicate family needs `n - 1` scores to connect; scoring every pair is the
    /// quadratic the adversarial benchmark measured.
    #[test]
    fn a_dense_near_duplicate_family_is_connected_with_n_minus_one_scores() {
        let files: Vec<(String, String)> = (0..6)
            .map(|team| {
                (
                    format!("f{team}.py"),
                    format!(
                        "import os\n# the retry budget here is deliberately small, and that matters because\n\
                         # the upstream service rate limits us on every fourth call, says team {team}\n"
                    ),
                )
            })
            .collect();
        let borrowed: Vec<(&str, &str)> = files
            .iter()
            .map(|(path, source)| (path.as_str(), source.as_str()))
            .collect();
        let blocks = corpus(&borrowed);

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert_eq!(report.clusters.len(), 1, "got {:?}", report.clusters);
        assert_eq!(report.clusters[0].members.len(), 6);
        assert_eq!(
            report.comparisons, 5,
            "one score per join, none inside a component"
        );
    }

    /// Unequal set sizes catch a union computed from one side's length twice.
    #[test]
    fn jaccard_is_intersection_over_union_for_unequal_sets() {
        // Arrange — sixteen words and their own twelve-word prefix.
        let words: Vec<String> = (0..16).map(|index| format!("word{index}")).collect();
        let long = normalize(&words.join(" "));
        let short = normalize(&words[..12].join(" "));
        let sets = shingle_sets([long.as_str(), short.as_str()]);
        let (long_set, short_set) = (&sets[0], &sets[1]);
        assert_eq!(
            (long_set.len(), short_set.len()),
            (14, 10),
            "14 and 10 shingles"
        );
        assert_eq!(
            short_set
                .iter()
                .filter(|gram| long_set.binary_search(gram).is_ok())
                .count(),
            10,
            "the prefix's shingles are a subset"
        );

        let score = jaccard(long_set, short_set);

        // Assert — 10/14, and therefore BELOW the threshold: a false 1.0 would be a false finding.
        assert!((score - 10.0 / 14.0).abs() < 1e-12, "got {score}");
        assert!(score < SIMILARITY_THRESHOLD);
    }

    /// `shingles` returns grams sorted and duplicate-free, as `jaccard`'s merge requires.
    ///
    /// The only test that fails if `dedup` is removed; repeated grams would inflate the union.
    #[test]
    fn shingles_are_sorted_and_duplicate_free() {
        // Arrange — grams emitted out of sorted order, and one repeated phrase for the dedup.
        let text = normalize("zebra yak xray whale zebra yak xray");
        let grams = &shingle_sets([text.as_str()])[0];

        assert!(
            grams.windows(2).all(|pair| pair[0] < pair[1]),
            "shingles must come back strictly ascending — sorted AND deduplicated; got {grams:?}"
        );
        // Pins the count: the repeat existed and dedup removed it.
        let distinct: std::collections::HashSet<Shingle> = grams.iter().copied().collect();
        assert_eq!(
            grams.len(),
            distinct.len(),
            "the repeated phrase must be carried once"
        );
        assert!(
            grams.len() < 5,
            "the fixture must actually contain a repeat, or the dedup half proves nothing; got {}",
            grams.len()
        );
    }

    /// Shingles are numbered by rank, not by first appearance, and across all texts at once: the
    /// prefix filter breaks frequency ties by shingle order, which decides the edges scored.
    #[test]
    fn shingles_sort_as_their_words_do() {
        // In word order: "apple zebra yak" 0, "yak xray whale" 1, "zebra yak xray" 2.
        let sets = shingle_sets(["zebra yak xray whale", "apple zebra yak xray"]);

        assert_eq!(sets, vec![vec![1, 2], vec![0, 2]]);
    }

    /// Tested directly: the candidate index never emits a pair with an empty side, yet empty sets
    /// are reachable (empty narrative). Returning 1.0 would make them duplicates of everything.
    #[test]
    fn jaccard_is_zero_when_either_side_has_no_shingles() {
        // Arrange — under SHINGLE_K = 3 a two-word text has no shingle at all.
        let text = normalize("the retry budget here is deliberately small");
        let sets = shingle_sets(["two words", text.as_str()]);
        let (empty, full) = (&sets[0], &sets[1]);
        assert!(
            empty.is_empty(),
            "a text shorter than SHINGLE_K has no shingles"
        );
        assert!(!full.is_empty());

        // Act & Assert — all three directions, including empty against empty.
        assert!(jaccard(empty, full).abs() < f64::EPSILON);
        assert!(jaccard(full, empty).abs() < f64::EPSILON);
        assert!(jaccard(empty, empty).abs() < f64::EPSILON);
    }

    /// Each ordering fixture varies one coordinate component, with texts sorting the opposite way,
    /// so dropping that component flips the order deterministically. Inline literals instead of
    /// snapshots keep the expected order beside its fixture.
    #[test]
    fn findings_are_ordered_by_line_start() {
        // Arrange — "apple" starts later than "zebra", so text order and line order disagree.
        let late = "zebra rationale about the retry budget and the upstream rate limit here";
        let early = "apple rationale about the queue depth and the downstream batch size here";
        let blocks = vec![
            block("a.py", 5, 6, ProseKind::Comment, late),
            block("z.py", 1, 2, ProseKind::Comment, late),
            block("a.py", 1, 9, ProseKind::Comment, early),
            block("b.py", 1, 2, ProseKind::Comment, early),
        ];

        let rendered = render(&duplicates(&blocks, SIMILARITY_THRESHOLD));

        // Assert — a.py:1 before a.py:5, whatever the texts sort like.
        assert_eq!(
            rendered,
            "a.py:1-9, b.py:1-2: duplicate prose (weakest a.py:1-9 ~ b.py:1-2, similarity 1.000)\n\
             a.py:5-6, z.py:1-2: duplicate prose (weakest a.py:5-6 ~ z.py:1-2, similarity 1.000)\n"
        );
    }

    #[test]
    fn findings_are_ordered_by_line_end_when_the_start_ties() {
        // Arrange — only the end separates them; texts sort the opposite way.
        let longer_span = "zebra rationale about the retry budget and the upstream rate limit here";
        let shorter_span =
            "apple rationale about the queue depth and the downstream batch size here";
        let blocks = vec![
            block("a.py", 1, 2, ProseKind::Comment, longer_span),
            block("z.py", 1, 2, ProseKind::Comment, longer_span),
            block("a.py", 1, 3, ProseKind::Comment, shorter_span),
            block("b.py", 1, 2, ProseKind::Comment, shorter_span),
        ];

        let rendered = render(&duplicates(&blocks, SIMILARITY_THRESHOLD));

        // Assert — the block ending on line 2 comes first.
        assert_eq!(
            rendered,
            "a.py:1-2, z.py:1-2: duplicate prose (weakest a.py:1-2 ~ z.py:1-2, similarity 1.000)\n\
             a.py:1-3, b.py:1-2: duplicate prose (weakest a.py:1-3 ~ b.py:1-2, similarity 1.000)\n"
        );
    }

    #[test]
    fn findings_are_ordered_by_kind_when_the_span_ties() {
        // Arrange — same path, same span, different kind; texts again sort the opposite way.
        let doc_text = "zebra rationale about the retry budget and the upstream rate limit here";
        let comment_text =
            "apple rationale about the queue depth and the downstream batch size here";
        let blocks = vec![
            block("a.py", 1, 2, ProseKind::Docstring, doc_text),
            block("z.py", 1, 2, ProseKind::Docstring, doc_text),
            block("a.py", 1, 2, ProseKind::Comment, comment_text),
            block("b.py", 1, 2, ProseKind::Comment, comment_text),
        ];

        let rendered = render(&duplicates(&blocks, SIMILARITY_THRESHOLD));

        // Assert — `Docstring` precedes `Comment` in the enum, so its cluster comes first.
        assert_eq!(
            rendered,
            "a.py:1-2, z.py:1-2: duplicate prose (weakest a.py:1-2 ~ z.py:1-2, similarity 1.000)\n\
             a.py:1-2, b.py:1-2: duplicate prose (weakest a.py:1-2 ~ b.py:1-2, similarity 1.000)\n"
        );
    }

    /// A pair-shaped report put one component's pairs first, so its first page repeated two
    /// rationales. 25 families of five (four identical, one variant); the first 20 clusters must
    /// cover 40 texts. Hermetic: `corpus/checkouts/` is absent in CI.
    #[test]
    fn the_first_twenty_findings_cover_twenty_different_rationales() {
        let families = 25;
        let blocks = family_corpus(families);

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert_eq!(
            report.clusters.len(),
            families,
            "one cluster per family, or the fixture is not the shape under test"
        );
        // Pinned exactly, not as the AC's `>= 18`: dropping every near variant still leaves 20
        // texts, above the floor.
        assert!(
            report
                .clusters
                .iter()
                .all(|cluster| cluster.members.len() == 5),
            "every family is one cluster of five, exact copies and near variant together"
        );
        let texts: HashSet<&str> = report
            .clusters
            .iter()
            .take(20)
            .flat_map(|cluster| {
                cluster
                    .members
                    .iter()
                    .map(|member| member.normalized.as_str())
            })
            .collect();
        assert_eq!(
            texts.len(),
            40,
            "the first 20 findings must cover 2 texts each, and the AC's floor is 18"
        );
    }

    /// No exact group: one token differs, so every pair takes the near path and is a candidate.
    #[test]
    fn a_near_identical_header_in_a_thousand_files_is_one_finding() {
        let files = 1_000;
        let blocks = near_header_corpus(files);

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        // Exactly one, stronger than the AC's `<= 2`.
        assert_eq!(
            report.clusters.len(),
            1,
            "got {} findings",
            report.clusters.len()
        );
        assert_eq!(
            report.clusters[0].members.len(),
            files,
            "one finding is only right if it names every file"
        );
        assert_eq!(
            report.candidates,
            files * (files - 1) / 2,
            "every pair here is an edge, so the candidate filter must keep all of them; fewer \
             means it dropped pairs at or above the threshold"
        );
        assert_eq!(
            report.comparisons,
            files - 1,
            "a pair already joined is not scored, so one family costs one score per member"
        );
    }

    /// A licence header that differs in its year and module number: 21 shingles each, 3 unique to
    /// the module, 3 shared by one year, 15 by all. Only same-year pairs can reach the threshold
    /// (18/24 = 0.75 against 15/27 = 0.556).
    #[test]
    fn a_shared_boilerplate_phrase_does_not_make_every_pair_a_candidate() {
        let (years, per_year) = (6, 20);
        let mut blocks = Vec::new();
        for year in 0..years {
            for file in 0..per_year {
                let module = year * per_year + file;
                blocks.push(block(
                    &format!("pkg/m{module}.py"),
                    1,
                    2,
                    ProseKind::Comment,
                    &format!(
                        "example corp inc copyright y{year} and contributors all rights reserved \
                         licensed under the apache license version two module number \
                         m{module} of the package"
                    ),
                ));
            }
        }

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert_eq!(report.clusters.len(), years, "one finding per year");
        assert!(
            report
                .clusters
                .iter()
                .all(|cluster| cluster.members.len() == per_year),
            "every year is whole: {:?}",
            report.clusters
        );
        assert_eq!(
            report.candidates,
            years * per_year * (per_year - 1) / 2,
            "only same-year pairs can reach the threshold; cross-year pairs must not be candidates"
        );
    }

    /// Membership must match scoring every pair. `weakest_score` need not: each run scores the
    /// edges that join its own spanning forest.
    #[test]
    fn the_candidate_filter_finds_exactly_what_scoring_every_pair_finds() {
        for seed in 1..=8_u64 {
            let blocks = near_threshold_corpus(seed, 300);

            let filtered = duplicates(&blocks, SIMILARITY_THRESHOLD).clusters;

            let reference = every_pair(&blocks);
            assert!(
                reference.len() >= 20,
                "seed {seed}: too few clusters to prove anything: {}",
                reference.len()
            );
            assert!(
                reference.iter().any(|cluster| cluster.weakest_score < 0.8),
                "seed {seed}: no cluster near the threshold, so the boundary is untested"
            );
            let members = |clusters: &[super::Cluster<'_>]| -> Vec<Vec<*const ProseBlock>> {
                clusters
                    .iter()
                    .map(|cluster| {
                        cluster
                            .members
                            .iter()
                            .map(|&member| std::ptr::from_ref(member))
                            .collect()
                    })
                    .collect()
            };
            assert_eq!(members(&filtered), members(&reference), "seed {seed}");
        }
    }

    /// The filter's own guarantee, which membership cannot show: a lost edge inside a clique
    /// leaves the cluster whole.
    #[test]
    fn the_candidate_filter_keeps_every_pair_at_or_above_the_threshold() {
        // Every configurable step: 0.55 * 20 rounds above 11 in floating point.
        for minimum in [0.5, 0.55, 0.6, 0.65, 0.7, 0.75, 0.8, 0.85, 0.9, 0.95, 1.0] {
            let mut edges = 0;
            for seed in 1..=8_u64 {
                let blocks = near_threshold_corpus(seed, 300);
                let eligible: Vec<&ProseBlock> = blocks
                    .iter()
                    .filter(|block| block.is_large_enough())
                    .collect();
                let sets = shingle_sets(eligible.iter().map(|block| block.narrative.as_str()));
                let group_of = exact_groups(&eligible, &mut Components::new(eligible.len()));
                let mut visited = HashSet::new();
                for_each_candidate_pair(&sets, &group_of, minimum, |left, right| {
                    visited.insert((left, right));
                });

                for left in 0..sets.len() {
                    for right in left + 1..sets.len() {
                        let twins = group_of[left].is_some() && group_of[left] == group_of[right];
                        if !twins && jaccard(&sets[left], &sets[right]) >= minimum {
                            edges += 1;
                            assert!(
                                visited.contains(&(left, right)),
                                "{minimum} seed {seed}: the filter dropped edge ({left}, {right})"
                            );
                        }
                    }
                }
            }
            // No two distinct narratives in this corpus share a whole shingle set.
            assert!(
                minimum >= 1.0 || edges >= 20,
                "{minimum}: too few edges to prove anything: {edges}"
            );
        }
    }

    fn every_pair(blocks: &[ProseBlock]) -> Vec<super::Cluster<'_>> {
        let candidates: Vec<&ProseBlock> = blocks
            .iter()
            .filter(|block| block.is_large_enough())
            .collect();
        let sets = shingle_sets(candidates.iter().map(|block| block.narrative.as_str()));
        let mut components = Components::new(candidates.len());
        let group_of = exact_groups(&candidates, &mut components);
        for left in 0..sets.len() {
            for right in left + 1..sets.len() {
                if group_of[left].is_some() && group_of[left] == group_of[right] {
                    continue;
                }
                let score = jaccard(&sets[left], &sets[right]);
                if score >= SIMILARITY_THRESHOLD {
                    components.connect(left, right, score, &candidates);
                }
            }
        }
        components.into_clusters(&candidates)
    }

    /// `n` blocks over a 40-word vocabulary: random bases and mutated copies of varying length,
    /// so many pairs land on either side of the threshold. Exact copies exercise the exact path.
    fn near_threshold_corpus(seed: u64, n: usize) -> Vec<ProseBlock> {
        let mut state = seed;
        let mut next = |bound: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            usize::try_from((state >> 33) % bound).expect("the bound fits in usize")
        };
        let mut texts: Vec<Vec<usize>> = Vec::with_capacity(n);
        for _ in 0..n {
            let words = if texts.is_empty() || next(4) == 0 {
                (0..8 + next(25)).map(|_| next(40)).collect()
            } else {
                let mut words = texts[next(texts.len() as u64)].clone();
                for _ in 0..next(4) {
                    match next(3) {
                        0 => words.push(next(40)),
                        1 if words.len() > 8 => {
                            words.remove(next(words.len() as u64));
                        }
                        _ => {
                            let at = next(words.len() as u64);
                            words[at] = next(40);
                        }
                    }
                }
                words
            };
            texts.push(words);
        }
        texts
            .iter()
            .enumerate()
            .map(|(position, words)| {
                let text: Vec<String> = words.iter().map(|word| format!("v{word}")).collect();
                block(
                    &format!("pkg/m{}.py", position % 23),
                    position * 3 + 1,
                    position * 3 + 2,
                    ProseKind::Comment,
                    &text.join(" "),
                )
            })
            .collect()
    }

    /// The rendered size is asserted too: one finding is worthless if its line is quadratic.
    #[test]
    fn an_identical_header_in_two_thousand_files_is_one_finding() {
        let files = 2_000;
        let blocks = exact_header_corpus(files);

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert_eq!(report.clusters.len(), 1, "got {}", report.clusters.len());
        assert_eq!(report.clusters[0].members.len(), files);
        assert_eq!(
            report.comparisons, 0,
            "identical text is connected arithmetically"
        );
        assert!(
            render(&report).len() < 100_000,
            "one licence header must not render as megabytes; got {} bytes",
            render(&report).len()
        );
    }

    /// `families` families whose blocks are adjacent in path order: four identical copies and one
    /// last-word variant (J = 0.895), exercising both paths.
    fn family_corpus(families: usize) -> Vec<ProseBlock> {
        const COPIES: usize = 4;
        const WORDS: usize = 20;

        let mut blocks = Vec::with_capacity(families * (COPIES + 1));
        for family in 0..families {
            let mut base = String::new();
            for word in 0..WORDS - 1 {
                write!(base, "fam{family}word{word} ").expect("writing into a String cannot fail");
            }
            let identical = format!("{base}fam{family}word{}", WORDS - 1);
            let variant = format!("{base}fam{family}variant");
            for copy in 0..COPIES {
                blocks.push(block(
                    &format!("pkg/fam{family:02}/cache{copy}.py"),
                    1,
                    3,
                    ProseKind::Comment,
                    &identical,
                ));
            }
            blocks.push(block(
                &format!("pkg/fam{family:02}/variant.py"),
                1,
                3,
                ProseKind::Comment,
                &variant,
            ));
        }
        blocks
    }

    /// `n` files carrying one licence header that differs in a single token.
    fn near_header_corpus(n: usize) -> Vec<ProseBlock> {
        (0..n)
            .map(|file| {
                block(
                    &format!("pkg/m{file}.py"),
                    1,
                    3,
                    ProseKind::Comment,
                    &format!(
                        "Copyright 2026 Example Corporation licensed under the Apache License \
                         Version two you may not use the module m{file} in this distribution \
                         except in compliance with that license and you must include a copy of it \
                         with every redistribution"
                    ),
                )
            })
            .collect()
    }

    /// `n` files carrying a byte-identical licence header.
    fn exact_header_corpus(n: usize) -> Vec<ProseBlock> {
        (0..n)
            .map(|file| {
                block(
                    &format!("pkg/m{file}.py"),
                    1,
                    3,
                    ProseKind::Comment,
                    "Copyright 2026 Example Corporation licensed under the Apache License Version \
                     two you may not use the files in this distribution except in compliance with \
                     that license and you must include a copy of it with every redistribution",
                )
            })
            .collect()
    }

    /// The representative is the star centre, and with all edges at 1.0 it decides which pair is
    /// named weakest. Twins arrive in descending path order, so an arrival-order centre fails.
    #[test]
    fn an_exact_group_labels_only_twins_and_centres_on_the_smallest_member() {
        // Arrange — two exact twins handed in as b.py then a.py, plus one unrelated block.
        let twin = "import os\n# the retry budget here is deliberately small, and that matters because\n\
                    # the upstream service rate limits us on every fourth call.\n";
        let lone = "import os\n# the queue depth is bounded on purpose, and that matters because\n\
                    # an unbounded queue turns a slow consumer into a memory leak.\n";
        let blocks = corpus(&[("b.py", twin), ("a.py", twin), ("c.py", lone)]);
        assert_eq!(blocks.len(), 3, "got {blocks:?}");
        let candidates: Vec<&ProseBlock> = blocks.iter().collect();

        let mut components = Components::new(candidates.len());
        let group_of = exact_groups(&candidates, &mut components);

        assert_eq!(
            group_of,
            vec![Some(1), Some(1), None],
            "twins carry the member with the SMALLEST coordinate — a.py, at position 1 — and a \
             block with no twin carries None"
        );
        assert_eq!(
            components.into_clusters(&candidates).len(),
            1,
            "the twins are connected and the lone block is not"
        );
    }

    /// `a ~ b` and `b ~ c` but `a !~ c`. Scores are pinned exactly, so a maximum (0.833) or mean
    /// (0.797) fails.
    #[test]
    fn a_cluster_that_is_not_a_clique_names_its_weakest_link() {
        // Arrange — 24 words, 22 shingles each; edits at words 0-1 and 21-23 share no shingle:
        //   left ~ middle = 20/24 = 0.833   middle ~ right = 19/25 = 0.760
        //   left ~ right  = 17/27 = 0.630, below the threshold.
        let words: Vec<String> = (0..24).map(|index| format!("word{index}")).collect();
        let mut left = words.clone();
        left[0] = "alpha".to_owned();
        left[1] = "beta".to_owned();
        let mut right = words.clone();
        right[21] = "gamma".to_owned();
        right[22] = "delta".to_owned();
        right[23] = "epsilon".to_owned();
        let blocks = vec![
            block("a.py", 1, 2, ProseKind::Comment, &left.join(" ")),
            block("b.py", 1, 2, ProseKind::Comment, &words.join(" ")),
            block("c.py", 1, 2, ProseKind::Comment, &right.join(" ")),
        ];

        let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

        assert_eq!(report.clusters.len(), 1, "got {:?}", report.clusters);
        let cluster = &report.clusters[0];
        assert_eq!(cluster.members.len(), 3, "the middle block joins both ends");
        assert!(
            (cluster.weakest_score - 19.0 / 25.0).abs() < 1e-12,
            "the weaker of the two edges is 0.760, not 0.833; got {}",
            cluster.weakest_score
        );
        assert_eq!(
            (
                cluster.weakest.0.path.as_path(),
                cluster.weakest.1.path.as_path()
            ),
            (Path::new("b.py"), Path::new("c.py")),
            "the weakest link is named end to end, not merely scored"
        );
    }

    /// The weak edge arrives last, inside an already-merged component. `duplicates` never scores
    /// such a pair, so `connect` must not let one move the weakest link either.
    #[test]
    fn an_edge_inside_one_component_does_not_move_the_weakest_link() {
        // Arrange — a triangle: strong a-b, strong a-c, weak b-c, in that order.
        let text = "the retry budget here is deliberately small and that matters a great deal";
        let blocks = [
            block("a.py", 1, 2, ProseKind::Comment, text),
            block("b.py", 1, 2, ProseKind::Comment, text),
            block("c.py", 1, 2, ProseKind::Comment, text),
        ];
        let candidates: Vec<&ProseBlock> = blocks.iter().collect();
        let mut components = Components::new(candidates.len());

        components.connect(0, 1, 0.90, &candidates);
        components.connect(0, 2, 0.88, &candidates);
        components.connect(1, 2, 0.76, &candidates);
        let clusters = components.into_clusters(&candidates);

        assert_eq!(clusters.len(), 1, "all three are one component");
        assert!(
            (clusters[0].weakest_score - 0.88).abs() < 1e-12,
            "0.88 is the weaker of the two joining edges; got {}",
            clusters[0].weakest_score
        );
        assert_eq!(
            (
                clusters[0].weakest.0.path.as_path(),
                clusters[0].weakest.1.path.as_path()
            ),
            (Path::new("a.py"), Path::new("c.py")),
            "and it names that edge's own ends"
        );
    }

    /// A module header (comments before the first statement after the module docstring: licence,
    /// authorship, provenance) is per-file boilerplate, not an explanation. The same text after a
    /// statement still clusters.
    #[test]
    fn a_module_header_is_not_compared_but_the_same_comment_after_code_is() {
        let header = "# Copyright 2025 Example Corp. Licensed under the Apache License,\n\
                      # Version 2.0; you may not use this file except in compliance.\n";
        let headers = corpus(&[
            ("a.py", &format!("{header}\nimport os\n")),
            (
                "b.py",
                &format!("#!/usr/bin/env python3\n{header}import sys\n"),
            ),
            ("c.py", header),
            ("d.py", &format!("\"\"\"Module.\"\"\"\n{header}import os\n")),
            (
                "e.py",
                &format!("\"\"\"Other module.\"\"\"\n\n{header}\nx = 1\n"),
            ),
        ]);
        assert!(
            duplicates(&headers, SIMILARITY_THRESHOLD)
                .clusters
                .is_empty(),
            "a header before the first statement or after only the module docstring, or in a file \
             with none, is not compared"
        );

        let after_code = corpus(&[
            ("a.py", &format!("import os\n{header}")),
            ("b.py", &format!("\"\"\"Module.\"\"\"\nx = 1\n{header}")),
        ]);
        assert_eq!(
            duplicates(&after_code, SIMILARITY_THRESHOLD).clusters.len(),
            1,
            "after an import or a statement the same text is an explanation"
        );
        let comments: Vec<&ProseBlock> = headers
            .iter()
            .filter(|block| block.kind == ProseKind::Comment)
            .collect();
        assert_eq!(comments.len(), 5, "every header is still extracted");
        assert!(
            comments
                .iter()
                .all(|block| block.size_words() > 0 && block.narrative.is_empty()),
            "volume still measures each header, TPX003 compares none: {comments:?}"
        );
    }

    /// Commented-out code is not an explanation: two disabled copies of one call do not cluster,
    /// indented or not. Prose that names a call is still prose.
    #[test]
    fn commented_out_code_is_not_compared_but_prose_naming_a_call_is() {
        let code = "# planner = BuiltInPlanner(\n\
                    #     thinking_config=ThinkingConfig(include_thoughts=True),\n\
                    # )\n";
        // Parses only once the shared indentation is removed.
        let indented = "#     response = session.post(url, json=payload, timeout=timeout)\n\
                        #     response.raise_for_status()\n";
        let disabled = corpus(&[
            ("a.py", &format!("import os\n{code}")),
            ("b.py", &format!("import sys\n{code}")),
            ("c.py", &format!("import os\n{indented}")),
            ("d.py", &format!("import sys\n{indented}")),
        ]);
        assert!(
            duplicates(&disabled, SIMILARITY_THRESHOLD)
                .clusters
                .is_empty(),
            "commented-out code is not compared: {:?}",
            duplicates(&disabled, SIMILARITY_THRESHOLD).clusters
        );
        assert_eq!(disabled.len(), 4, "every disabled run is still extracted");
        assert!(
            disabled
                .iter()
                .all(|block| block.size_words() > 0 && block.narrative.is_empty()),
            "volume still measures commented-out code: {disabled:?}"
        );

        let prose = "# Retries stop at three, see retry_budget(), because the upstream\n\
                     # gateway throttles every caller once the quota is spent.\n";
        // Every line is a bare name, so it parses; without `=` or a bracket it is still a list.
        let terms = "# retries\n# timeouts\n# backoff\n# jitter\n# circuit_breaker\n# bulkhead\n\
                     # fallback\n# hedging\n";
        let explained = corpus(&[
            ("a.py", &format!("import os\n{prose}")),
            ("b.py", &format!("import sys\n{prose}")),
            ("c.py", &format!("import os\n{terms}")),
            ("d.py", &format!("import sys\n{terms}")),
        ]);
        assert_eq!(
            duplicates(&explained, SIMILARITY_THRESHOLD).clusters.len(),
            2,
            "prose naming a call, and a list of names, are compared"
        );
    }

    /// Only the `#` marker goes: the space after it is indentation, and a `\` join between two
    /// comments is a blank line, so both disabled suites still parse.
    #[test]
    fn commented_out_code_keeps_its_indentation_across_markers_and_joins() {
        let suite = "#if the_primary_queue_is_ready:\n# send_the_pending_delivery_batch()\n";
        let joined =
            "#     deliver_message_to_primary_queue()\n\\\n#     record_delivery_in_audit_log()\n";
        let disabled = corpus(&[
            ("a.py", &format!("import os\n{suite}")),
            ("b.py", &format!("import sys\n{suite}")),
            ("c.py", &format!("import os\n{joined}")),
            ("d.py", &format!("import sys\n{joined}")),
        ]);

        assert_eq!(disabled.len(), 4, "every disabled run is extracted whole");
        assert!(
            duplicates(&disabled, SIMILARITY_THRESHOLD)
                .clusters
                .is_empty(),
            "commented-out code is not compared: {:?}",
            duplicates(&disabled, SIMILARITY_THRESHOLD).clusters
        );
    }

    /// Punctuation inside a nested `#` comment or a string literal is not code.
    #[test]
    fn prose_behind_a_doubled_marker_or_in_quotes_is_compared() {
        let doubled = "## Retry only after the first (temporary) failure.\n\
                       ## Preserve the original deadline across every retry.\n";
        let quoted = "# \"Retry only after the first (temporary) failure, and\"\n\
                      # \"preserve the original deadline across every retry.\"\n";
        let explained = corpus(&[
            ("a.py", &format!("import os\n{doubled}")),
            ("b.py", &format!("import sys\n{doubled}")),
            ("c.py", &format!("import os\n{quoted}")),
            ("d.py", &format!("import sys\n{quoted}")),
        ]);

        assert_eq!(
            duplicates(&explained, SIMILARITY_THRESHOLD).clusters.len(),
            2,
            "both prose runs are compared"
        );
    }
}
