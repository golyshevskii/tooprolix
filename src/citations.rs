//! Notes that name another module of the run. Such a note already points at its owner, so its
//! copies are not repeated explanations and `TPX003` does not compare it.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use crate::extract::{ProseBlock, compared_text, without_scaffolding};

/// The modules of one run under every dotted name they answer to: `src/pkg/api.py` is
/// `src.pkg.api`, `pkg.api` and `api`.
pub(crate) struct Modules {
    names: HashSet<String>,
    /// No longer name can be a module, so a longer prefix of a token is not looked up.
    longest: usize,
}

impl Modules {
    pub(crate) fn of(files: &[PathBuf]) -> Self {
        let mut names = HashSet::new();
        let mut longest = 0;
        for file in files {
            let name = module_name(file);
            longest = longest.max(name.len());
            names.extend(
                std::iter::once(0)
                    .chain(name.match_indices('.').map(|(dot, _)| dot + 1))
                    .map(|start| name[start..].to_owned()),
            );
        }
        Self { names, longest }
    }

    /// Whether `block` names a module other than its own: a path ending in `.py`, or a dotted name
    /// of two parts or more that starts with a module. One bare word is too often just a word, and
    /// a module of the block's own name may be the block's file. A tool directive cites nothing.
    pub(crate) fn cited_by(&self, block: &ProseBlock) -> bool {
        // Both forms hold a dot followed by a token character; most prose has none, and the scan
        // below copies the block.
        let raw = &block.raw;
        if !raw
            .match_indices('.')
            .any(|(dot, _)| raw[dot + 1..].starts_with(is_token_char))
        {
            return false;
        }
        let own = module_name(&block.path);
        // Match the same dotted suffixes as Modules::of, including the bare filename stem.
        let is_own = |name: &str| {
            own.strip_suffix(name)
                .is_some_and(|prefix| prefix.is_empty() || prefix.ends_with('.'))
        };
        let module = |name: &str| name.len() <= self.longest && self.names.contains(name);
        without_scaffolding(&compared_text(block.kind, raw))
            .split(|c: char| !is_token_char(c))
            .map(|token| token.trim_matches(['.', '/', '-']))
            .any(|token| {
                if let Some(path) = token.strip_suffix(".py") {
                    let name = path.replace('/', ".");
                    let name = name.trim_end_matches(".__init__");
                    return module(name) && !is_own(name);
                }
                // `pkg.api.Client.send` names `pkg.api`: the longest module the token starts with,
                // so a note on its own module does not name that module's package.
                let mut name = token;
                while let Some((parent, _)) = name.rsplit_once('.') {
                    if module(name) {
                        return !is_own(name);
                    }
                    name = parent;
                }
                false
            })
    }
}

/// `src/pkg/api.py` as `src.pkg.api`, and a package by its directory.
fn module_name(file: &Path) -> String {
    let stem = file.with_extension("");
    let mut parts: Vec<_> = stem
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy()),
            _ => None,
        })
        .collect();
    if parts.last().is_some_and(|name| name == "__init__") {
        parts.pop();
    }
    parts.join(".")
}

fn is_token_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/')
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use super::Modules;
    use crate::extract::{ProseBlock, extract};

    fn modules(files: &[&str]) -> Modules {
        Modules::of(&files.iter().map(PathBuf::from).collect::<Vec<_>>())
    }

    /// The one comment run of `text`, after a statement so it is not the module header.
    fn note(path: &str, text: &str) -> ProseBlock {
        let mut blocks =
            extract(Path::new(path), &format!("x = 1\n{text}")).expect("the fixture parses");
        assert_eq!(blocks.len(), 1, "{blocks:?}");
        blocks.remove(0)
    }

    #[test]
    fn a_note_on_its_own_module_names_no_owner_through_its_package() {
        let modules = modules(&["pkg/core/__init__.py", "pkg/core/limits.py"]);
        let text =
            "# Kept in step with pkg.core.limits.LIMIT for every old caller.\n# Decided once.\n";

        assert!(!modules.cited_by(&note("pkg/core/limits.py", text)));
        assert!(modules.cited_by(&note("old/mirror.py", text)));
    }

    #[test]
    fn qualified_references_distinguish_modules_with_the_same_basename() {
        let own = "src/score/limits.py";
        let modules = modules(&[own, "core/limits.py"]);
        let cites = |target: &str| {
            let text = format!("# See {target} for the default.\n# Decided once.\n");
            modules.cited_by(&note(own, &text))
        };

        assert!(!cites("score/limits.py"));
        assert!(!cites("src.score.limits.DEFAULT"));
        assert!(!cites("limits.py"));
        assert!(!cites("limits.DEFAULT"));
        assert!(cites("core/limits.py"));
        assert!(cites("core.limits.DEFAULT"));
    }

    #[test]
    fn a_module_named_in_a_tool_directive_is_not_cited() {
        let modules = modules(&["config.py"]);
        let text = |last: &str| {
            format!("# The retry budget stays small because upstream throttles callers.\n{last}\n")
        };

        let directive = note(
            "a/retry.py",
            &text("# pylint: disable=invalid-name  # see config.py"),
        );
        let prose = note("a/retry.py", &text("# See config.py for the budget."));

        assert!(!modules.cited_by(&directive));
        assert!(modules.cited_by(&prose));
    }

    #[test]
    fn a_long_dotted_token_is_scanned_in_linear_time() {
        // Hashing every prefix of the token took 1.5 s at 100 000 dots in a release build; a linear
        // scan takes milliseconds here, unoptimised, so the bound has a wide margin.
        let modules = modules(&["pkg/api.py"]);
        let block = note(
            "a/long.py",
            &format!(
                "# A{}B ends this note.\n# Decided once.\n",
                ".".repeat(50_000)
            ),
        );

        let started = Instant::now();
        let cited = modules.cited_by(&block);

        assert!(!cited);
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "{:?}",
            started.elapsed()
        );
    }
}
