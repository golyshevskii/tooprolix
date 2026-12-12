//! Copied files. Every note of a file repeats in its copy, and the copy to merge is the file, so
//! `TPX003` does not report a cluster that only a file and its copies form.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::Path;

use crate::extract::read_source;
use crate::finding::{Detail, Finding};

/// The share of the smaller file's lines, in tenths, that its copy must hold.
///
/// On the labelled holdout clusters the same-named files above it are mostly kept copies.
const SHARED_TENTHS: usize = 7;

/// The verdict on each pair of files compared so far, by the paths a finding renders: a copied
/// file brings one cluster per note, and each asks about the same pair. Each file is read once,
/// however many pairs it is in.
#[derive(Default)]
pub(crate) struct Copies {
    verdicts: HashMap<(String, String), bool>,
    lines: HashMap<String, Lines>,
}

impl Copies {
    /// Whether `finding` is a `TPX003` cluster with one member in each copy of one file.
    pub(crate) fn explain(&mut self, finding: &Finding) -> bool {
        let Detail::Duplicate { locations, .. } = &finding.detail else {
            return false;
        };
        let paths: HashSet<&str> = locations
            .iter()
            .map(|location| location.path.as_str())
            .collect();
        let names: HashSet<Option<&OsStr>> = paths
            .iter()
            .map(|path| Path::new(path).file_name())
            .collect();
        if paths.len() < locations.len() || names.len() > 1 {
            return false;
        }
        let Some((first, rest)) = locations.split_first() else {
            return false;
        };
        rest.iter()
            .all(|location| self.copied(&first.path, &location.path))
    }

    fn copied(&mut self, left: &str, right: &str) -> bool {
        let pair = (left.to_owned(), right.to_owned());
        if let Some(&verdict) = self.verdicts.get(&pair) {
            return verdict;
        }
        for path in [left, right] {
            if !self.lines.contains_key(path) {
                self.lines.insert(path.to_owned(), lines_of(path));
            }
        }
        let (left, right) = (&self.lines[left], &self.lines[right]);
        let smaller = left.spans.len().min(right.spans.len());
        let verdict = smaller > 0 && left.shared_with(right) * 10 >= smaller * SHARED_TENTHS;
        self.verdicts.insert(pair, verdict);
        verdict
    }
}

/// The distinct non-blank lines of a file, trimmed and sorted, as spans of its text: one buffer
/// per file instead of one string per line.
struct Lines {
    text: String,
    spans: Vec<(usize, usize)>,
}

impl Lines {
    fn of(text: String) -> Self {
        let mut spans = Vec::new();
        let mut offset = 0;
        for line in text.split_inclusive('\n') {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                let start = offset + line.len() - line.trim_start().len();
                spans.push((start, start + trimmed.len()));
            }
            offset += line.len();
        }
        spans.sort_unstable_by(|left, right| text[left.0..left.1].cmp(&text[right.0..right.1]));
        spans.dedup_by(|left, right| text[left.0..left.1] == text[right.0..right.1]);
        Self { text, spans }
    }

    fn line(&self, index: usize) -> &str {
        let (start, end) = self.spans[index];
        &self.text[start..end]
    }

    /// How many lines the two files share: a merge of two sorted, distinct lists.
    fn shared_with(&self, other: &Self) -> usize {
        let (mut left, mut right, mut shared) = (0, 0, 0);
        while left < self.spans.len() && right < other.spans.len() {
            match self.line(left).cmp(other.line(right)) {
                Ordering::Less => left += 1,
                Ordering::Greater => right += 1,
                Ordering::Equal => (left, right, shared) = (left + 1, right + 1, shared + 1),
            }
        }
        shared
    }
}

/// The lines of a file, or none if it can no longer be read.
fn lines_of(path: &str) -> Lines {
    Lines::of(read_source(Path::new(path)).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::Lines;

    #[test]
    fn shared_lines_are_distinct_trimmed_and_non_blank() {
        let left = Lines::of("a\n  b\nb\n\n\tc\r\n".to_owned());
        let right = Lines::of("c\nb\nd\n".to_owned());

        assert_eq!((left.spans.len(), right.spans.len()), (3, 3));
        assert_eq!(left.shared_with(&right), 2);
        assert_eq!(right.shared_with(&left), 2);
    }
}
