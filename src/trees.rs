//! Self-contained trees, read from a file's path below its repository root: their copies of an
//! explanation are meant to stand alone. `TPX003` does not compare a migration, and does not report
//! a cluster whose every member sits in an example directory, or in two or more bundles.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use crate::finding::{Detail, Finding};

const EXAMPLES: [&str; 14] = [
    "examples",
    "example",
    "samples",
    "sample",
    "cookbook",
    "cookbooks",
    "demo",
    "demos",
    "tutorial",
    "tutorials",
    "notebooks",
    "recipes",
    "quickstart",
    "quickstarts",
];

/// Where one file sits.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Place {
    /// Below a `migrations` or `alembic` directory.
    pub(crate) migration: bool,
    /// Below an example directory such as `examples`, `samples` or `cookbook`, in any case.
    example: bool,
    /// The outermost `skills/<name>` or `plugins/<name>` directory above the file.
    bundle: Option<PathBuf>,
}

impl Place {
    /// The place of a file at `relative`, its path below the repository `root`.
    pub(crate) fn of(root: &Path, relative: &Path) -> Self {
        let directories: Vec<&OsStr> = relative
            .parent()
            .map(Path::components)
            .into_iter()
            .flatten()
            .filter_map(|component| match component {
                Component::Normal(name) => Some(name),
                _ => None,
            })
            .collect();
        let bundle = directories
            .windows(2)
            .position(|pair| pair[0] == "skills" || pair[0] == "plugins")
            .map(|start| root.join(directories[..start + 2].iter().collect::<PathBuf>()));
        Self {
            migration: directories
                .iter()
                .any(|name| *name == "migrations" || *name == "alembic"),
            example: directories.iter().any(|name| {
                name.to_str().is_some_and(|name| {
                    EXAMPLES
                        .iter()
                        .any(|example| name.eq_ignore_ascii_case(example))
                })
            }),
            bundle,
        }
    }
}

/// The places of the files read, keyed by the path a finding renders.
#[derive(Default)]
pub(crate) struct Places(HashMap<String, Place>);

impl Places {
    pub(crate) fn insert(&mut self, path: &Path, place: Place) {
        match self.0.entry(path.display().to_string()) {
            Entry::Vacant(entry) => {
                entry.insert(place);
            }
            // Only lossy UTF-8 renders two files alike; neither may then hide a finding.
            Entry::Occupied(mut entry) => {
                if *entry.get() != place {
                    entry.insert(Place::default());
                }
            }
        }
    }

    /// Whether `finding` is a `TPX003` cluster that [`copies`] would not report.
    pub(crate) fn self_contained(&self, finding: &Finding) -> bool {
        let Detail::Duplicate { locations, .. } = &finding.detail else {
            return false;
        };
        let elsewhere = Place::default();
        let places: Vec<&Place> = locations
            .iter()
            .map(|location| self.0.get(&location.path).unwrap_or(&elsewhere))
            .collect();
        copies(&places)
    }
}

/// Whether every member is an example, or every member sits in a bundle and not all in one.
fn copies(places: &[&Place]) -> bool {
    let bundles: Option<HashSet<&Path>> =
        places.iter().map(|place| place.bundle.as_deref()).collect();
    places.iter().all(|place| place.example) || bundles.is_some_and(|bundles| bundles.len() > 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(relative: &str) -> Place {
        Place::of(Path::new("/repo"), Path::new(relative))
    }

    #[test]
    fn a_migration_is_any_file_below_a_migrations_or_alembic_directory() {
        assert!(place("app/migrations/0001_initial.py").migration);
        assert!(place("alembic/versions/4f2e_add_user.py").migration);
        assert!(!place("app/migrations.py").migration);
        assert!(!place("app/Migrations/0001_initial.py").migration);
    }

    #[test]
    fn an_example_directory_matches_in_any_case_and_a_file_name_does_not() {
        for relative in [
            "examples/basic/run.py",
            "docs/Examples/run.py",
            "src/demo/app.py",
            "COOKBOOK/rag.py",
            "notebooks/a.py",
            "quickstarts/first.py",
        ] {
            assert!(place(relative).example, "{relative}");
        }
        assert!(!place("src/examples.py").example);
        assert!(!place("src/exampled/run.py").example);
    }

    #[test]
    fn a_bundle_is_the_outermost_skills_or_plugins_directory_with_a_name() {
        assert_eq!(
            place("skills/pdf/scripts/fill.py").bundle,
            Some(PathBuf::from("/repo/skills/pdf"))
        );
        assert_eq!(
            place("plugins/office/skills/docx/a.py").bundle,
            Some(PathBuf::from("/repo/plugins/office"))
        );
        assert_eq!(
            place("vendor/skills/pdf/a.py").bundle,
            Some(PathBuf::from("/repo/vendor/skills/pdf"))
        );
        assert_eq!(place("skills/loader.py").bundle, None);
        assert_eq!(place("src/skill/pdf/a.py").bundle, None);
    }

    #[test]
    fn copies_in_examples_alone_or_across_bundles_are_not_reported() {
        let (example, other_example) = (place("examples/a/run.py"), place("demo/b/run.py"));
        let plain = place("src/run.py");
        let (pdf, docx) = (place("skills/pdf/a.py"), place("skills/docx/a.py"));
        let pdf_again = place("skills/pdf/b.py");
        let bundled_examples = place("skills/pdf/examples/a.py");

        assert!(copies(&[&example, &other_example]));
        assert!(copies(&[&pdf, &docx]));
        assert!(copies(&[&bundled_examples, &example]));
        assert!(!copies(&[&example, &plain]));
        assert!(!copies(&[&pdf, &pdf_again]));
        assert!(!copies(&[&pdf, &docx, &plain]));
        assert!(!copies(&[&pdf, &example]));
    }

    #[test]
    fn one_bundle_name_in_two_repositories_is_two_bundles() {
        let relative = Path::new("skills/pdf/a.py");
        let (one, two) = (
            Place::of(Path::new("/one"), relative),
            Place::of(Path::new("/two"), relative),
        );

        assert!(copies(&[&one, &two]));
    }

    /// Lossy UTF-8 renders both as `examples/\u{fffd}/a.py`; a nested repository makes the second
    /// a plain file.
    #[cfg(unix)]
    #[test]
    fn files_that_render_alike_cannot_hide_a_finding() {
        use std::os::unix::ffi::OsStrExt;

        let first = Path::new(OsStr::from_bytes(b"examples/\xfe/a.py"));
        let second = Path::new(OsStr::from_bytes(b"examples/\xff/a.py"));
        let mut places = Places::default();
        places.insert(first, place("examples/x/a.py"));
        places.insert(second, place("a.py"));

        assert_eq!(
            places.0.get(&first.display().to_string()),
            Some(&Place::default())
        );
    }
}
