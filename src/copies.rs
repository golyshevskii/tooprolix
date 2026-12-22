//! Copied files. Every note of a file repeats in its copy, and the copy to merge is the file, so
//! `TPX003` does not report a cluster that only a file and its copies form.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};

use ruff_source_file::UniversalNewlines;

use crate::cli::in_parallel;
use crate::extract::read_source;
use crate::finding::{Detail, Finding};

/// The share of the smaller file's lines, in tenths, that its copy must hold.
///
/// On the labelled holdout clusters the same-named files above it are mostly kept copies.
const SHARED_TENTHS: usize = 7;

/// A digest of the text the run extracted from each file that may be a copy, so a verdict is on
/// that text or on none.
#[derive(Default)]
pub(crate) struct Copies {
    /// One key per run, so no file can choose a text or a line whose hash matches another's.
    hasher: RandomState,
    /// The names more than one file of the run has: only such files can be copies.
    repeated: HashSet<OsString>,
    /// Each file's digest, by the path its findings render.
    digests: HashMap<String, u64>,
}

impl Copies {
    /// Ready for the digest of each file of `files` whose name another of them has.
    pub(crate) fn of(files: &[PathBuf]) -> Self {
        let mut seen = HashSet::new();
        let repeated = files
            .iter()
            .filter_map(|file| file.file_name())
            .filter(|name| !seen.insert(*name))
            .map(OsStr::to_owned)
            .collect();
        Self {
            repeated,
            ..Self::default()
        }
    }

    /// The digest of `file`, read as `text`, if another file of the run has its name.
    pub(crate) fn digest_of(&self, file: &Path, text: &str) -> Option<u64> {
        let name = file.file_name()?;
        self.repeated
            .contains(name)
            .then(|| self.hasher.hash_one(text))
    }

    pub(crate) fn insert(&mut self, file: &Path, digest: u64) {
        self.digests.insert(file.display().to_string(), digest);
    }

    /// For each of `findings`, whether it is a `TPX003` cluster with one member in each copy of
    /// one file. The clusters of one file name are decided together on one worker, which holds
    /// only that name's files: a run holds nothing of a file it does not compare.
    pub(crate) fn explain(&self, findings: &[Finding]) -> Vec<bool> {
        let mut candidates: Vec<(&OsStr, usize, Vec<&str>)> = findings
            .iter()
            .enumerate()
            .filter_map(|(position, finding)| {
                let paths = candidate(finding)?;
                Some((Path::new(paths[0]).file_name()?, position, paths))
            })
            .collect();
        candidates.sort_unstable_by_key(|(name, position, _)| (*name, *position));
        let groups: Vec<_> = candidates
            .chunk_by(|left, right| left.0 == right.0)
            .collect();
        let decided = in_parallel(&groups, |group| {
            let mut seen = Group::default();
            group
                .iter()
                .map(|(_, position, paths)| (*position, self.all_copied(paths, &mut seen)))
                .collect::<Vec<_>>()
        });
        let mut copied = vec![false; findings.len()];
        for (position, verdict) in decided.into_iter().flatten() {
            copied[position] = verdict;
        }
        copied
    }

    /// Whether every two of `paths` are copies. Copying is not transitive, so no file stands in
    /// for the others, and the verdict does not depend on their order.
    fn all_copied<'a>(&self, paths: &[&'a str], seen: &mut Group<'a>) -> bool {
        paths.iter().enumerate().all(|(position, &right)| {
            paths[..position]
                .iter()
                .all(|&left| self.copied(left, right, seen))
        })
    }

    fn copied<'a>(&self, left: &'a str, right: &'a str, seen: &mut Group<'a>) -> bool {
        let (row, distance) = seen.pair(left, right);
        if let Some(&Some(verdict)) = seen.verdicts[row].get(distance) {
            return verdict;
        }
        for path in [left, right] {
            seen.lines
                .entry(path)
                .or_insert_with(|| self.lines_of(path));
        }
        let verdict = match (&seen.lines[left], &seen.lines[right]) {
            (Some(left), Some(right)) => {
                let smaller = left.0.len().min(right.0.len());
                smaller > 0 && left.shared_with(right) * 10 >= smaller * SHARED_TENTHS
            }
            _ => false,
        };
        let row = &mut seen.verdicts[row];
        if row.len() <= distance {
            row.resize(distance + 1, None);
        }
        row[distance] = Some(verdict);
        verdict
    }

    /// The lines of `path` as the run extracted it: none if it is gone or changed since.
    fn lines_of(&self, path: &str) -> Option<Lines> {
        let extracted = *self.digests.get(path)?;
        let text = read_source(Path::new(path)).ok()?;
        (self.hasher.hash_one(text.as_str()) == extracted).then(|| Lines::of(&text, &self.hasher))
    }
}

/// The paths of `finding` if it is a `TPX003` cluster of distinct files that share one name.
fn candidate(finding: &Finding) -> Option<Vec<&str>> {
    let Detail::Duplicate { locations, .. } = &finding.detail else {
        return None;
    };
    let paths: Vec<&str> = locations
        .iter()
        .map(|location| location.path.as_str())
        .collect();
    let names: HashSet<Option<&OsStr>> = paths
        .iter()
        .map(|path| Path::new(path).file_name())
        .collect();
    (!paths.is_empty()
        && paths.iter().collect::<HashSet<_>>().len() == paths.len()
        && names.len() == 1)
        .then_some(paths)
}

/// The lines and verdicts the clusters of one file name share.
#[derive(Default)]
struct Group<'a> {
    lines: HashMap<&'a str, Option<Lines>>,
    /// Each file's number, in the order the clusters name them.
    numbers: HashMap<&'a str, usize>,
    /// By [`Self::pair`], a byte each: a name may have thousands of copies, so millions of pairs.
    verdicts: Vec<Vec<Option<bool>>>,
}

impl<'a> Group<'a> {
    /// The row of the later of two different files and how far back the other one is. A cluster's
    /// new files are neighbours, so many small clusters leave the rows short.
    fn pair(&mut self, left: &'a str, right: &'a str) -> (usize, usize) {
        let [left, right] = [left, right].map(|path| {
            let next = self.numbers.len();
            *self.numbers.entry(path).or_insert(next)
        });
        self.verdicts.resize(self.numbers.len(), Vec::new());
        (left.max(right), left.abs_diff(right) - 1)
    }
}

/// A file's distinct non-blank lines, trimmed, as sorted hashes. Two different lines share a hash
/// with odds of 2^-64 per pair.
struct Lines(Box<[u64]>);

impl Lines {
    fn of(text: &str, keyed: &RandomState) -> Self {
        let mut hashes: Vec<u64> = text
            .universal_newlines()
            .map(|line| line.as_str().trim())
            .filter(|line| !line.is_empty())
            .map(|line| keyed.hash_one(line))
            .collect();
        hashes.sort_unstable();
        hashes.dedup();
        Self(hashes.into_boxed_slice())
    }

    /// How many lines the two files share: a merge of two sorted, distinct lists.
    fn shared_with(&self, other: &Self) -> usize {
        let (mut left, mut right, mut shared) = (0, 0, 0);
        while left < self.0.len() && right < other.0.len() {
            match self.0[left].cmp(&other.0[right]) {
                Ordering::Less => left += 1,
                Ordering::Greater => right += 1,
                Ordering::Equal => (left, right, shared) = (left + 1, right + 1, shared + 1),
            }
        }
        shared
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::hash::RandomState;
    use std::path::PathBuf;

    use super::{Copies, Group, Lines};

    #[test]
    fn shared_lines_are_distinct_trimmed_and_non_blank() {
        let keyed = RandomState::new();
        let left = Lines::of("a\n  b\nb\n\n\tc\r\nd\re\r", &keyed);
        let right = Lines::of("c\nb\nf\n", &keyed);

        assert_eq!((left.0.len(), right.0.len()), (5, 3));
        assert_eq!(left.shared_with(&right), 2);
        assert_eq!(right.shared_with(&left), 2);
    }

    /// The verdict is on the text the run extracted: a file that became a copy since is none.
    #[test]
    fn a_file_changed_since_extraction_is_no_copy() {
        let root = std::env::temp_dir().join(format!("tooprolix-copies-{}", std::process::id()));
        let files = ["a/cfg.py", "b/cfg.py", "c/other.py"].map(|file| root.join(file));
        let text = "x = 1\ny = 2\n# The parser keeps comments.\n";
        for file in &files[..2] {
            fs::create_dir_all(file.parent().expect("a file has a parent"))
                .expect("a scratch directory is creatable");
            fs::write(file, text).expect("a scratch file is writable");
        }
        let paths: Vec<String> = files[..2]
            .iter()
            .map(|file| file.display().to_string())
            .collect();
        let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
        let verdict = |extracted: [&str; 2]| {
            let mut copies = Copies::of(&files);
            for (file, extracted) in files.iter().zip(extracted) {
                let digest = copies
                    .digest_of(file, extracted)
                    .expect("another file has this name");
                copies.insert(file, digest);
            }
            copies.all_copied(&paths, &mut Group::default())
        };

        let unchanged = verdict([text, text]);
        let changed = verdict([text, "z = 3\n# Another file then.\n"]);
        let _ = fs::remove_dir_all(&root);

        assert!(Copies::of(&files).digest_of(&files[2], text).is_none());
        assert!(unchanged);
        assert!(!changed);
    }

    /// 4 000 copies of one file are 8 million pairs, and took 1.4 GB at 174 bytes a pair. The second
    /// half of the files are copies in twos only: a table of every pair would be mostly empty.
    #[test]
    fn a_remembered_pair_takes_a_few_bytes() {
        let paths: Vec<String> = (0..400).map(|index| format!("{index}/cfg.py")).collect();
        let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
        let copies = Copies::default();
        let mut seen = Group::default();
        for path in &paths {
            seen.lines
                .insert(path, Some(Lines::of("x = 1\n", &copies.hasher)));
        }
        let taken = |seen: &Group<'_>| seen.verdicts.iter().map(Vec::capacity).sum::<usize>();

        let (together, in_twos) = paths.split_at(200);
        assert!(copies.all_copied(together, &mut seen));
        let dense = taken(&seen);
        for two in in_twos.chunks(2) {
            assert!(copies.all_copied(two, &mut seen));
        }

        assert_eq!(size_of::<Option<bool>>(), 1);
        assert!(dense <= 2 * (200 * 199 / 2), "{dense}");
        assert!(taken(&seen) - dense <= 100 * 8, "{}", taken(&seen));
    }

    #[test]
    fn an_unregistered_file_is_no_copy() {
        let copies = Copies::of(&[PathBuf::from("a/cfg.py"), PathBuf::from("b/cfg.py")]);

        assert!(!copies.all_copied(&["a/cfg.py", "b/cfg.py"], &mut Group::default()));
    }
}
