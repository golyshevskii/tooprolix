//! Copied files. Every note of a file repeats in its copy, and the copy to merge is the file, so
//! `TPX003` does not report a cluster that only a file and its copies form.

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
/// file brings one cluster per note, and each asks about the same pair.
#[derive(Default)]
pub(crate) struct Copies(HashMap<(String, String), bool>);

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
        *self
            .0
            .entry((left.to_owned(), right.to_owned()))
            .or_insert_with(|| {
                let (left, right) = (lines_of(left), lines_of(right));
                let smaller = left.len().min(right.len());
                smaller > 0 && left.intersection(&right).count() * 10 >= smaller * SHARED_TENTHS
            })
    }
}

/// The distinct non-blank lines of a file, or none if it can no longer be read.
fn lines_of(path: &str) -> HashSet<String> {
    read_source(Path::new(path))
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}
