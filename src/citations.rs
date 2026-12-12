//! Notes that name another module of the run. Such a note already points at its owner, so its
//! copies are not repeated explanations and `TPX003` does not compare it.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use crate::extract::{ProseBlock, without_scaffolding};

/// The modules of one run under every dotted name they answer to: `src/pkg/api.py` is
/// `src.pkg.api`, `pkg.api` and `api`.
pub(crate) struct Modules(HashSet<String>);

impl Modules {
    pub(crate) fn of(files: &[PathBuf]) -> Self {
        let mut names = HashSet::new();
        for file in files {
            let name = module_name(file);
            names.extend(
                std::iter::once(0)
                    .chain(name.match_indices('.').map(|(dot, _)| dot + 1))
                    .map(|start| name[start..].to_owned()),
            );
        }
        Self(names)
    }

    /// Whether `block` names a module other than its own: a path ending in `.py`, or a dotted name
    /// of two parts or more that starts with a module. One bare word is too often just a word, and
    /// a module of the block's own name may be the block's file.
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
        let own = last_part(&own);
        let another = |name: &str| self.0.contains(name) && last_part(name) != own;
        without_scaffolding(raw)
            .split(|c: char| !is_token_char(c))
            .map(|token| token.trim_matches(['.', '/', '-']))
            .any(|token| {
                if let Some(path) = token.strip_suffix(".py") {
                    return another(path.replace('/', ".").trim_end_matches(".__init__"));
                }
                // `pkg.api.Client.send` names `pkg.api`.
                let mut name = token;
                while let Some((parent, _)) = name.rsplit_once('.') {
                    if another(name) {
                        return true;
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

fn last_part(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}
