//! Prose-budget linting for Python source code.
//!
//! [`extract`] owns what one prose block is; [`detect`] owns what makes prose a finding: a cluster
//! of blocks that say the same thing ([`detect::duplicate`]) or one block that is too long
//! ([`detect::volume`]). [`rules`] is the `TPX` code namespace and opt-out marker, [`finding`] is
//! the owned finding the JSON schema mirrors, and [`cli`] is the walk, exit contract and rendering.
//! `attributes` reads which files `.gitattributes` marks generated or vendored, and `trees` which
//! sit in a self-contained tree such as `migrations` or `examples`.
//!
//! There is no Python API by design: the wheel carries the native executable
//! (`[tool.maturin] bindings = "bin"`), so `import tooprolix` raises `ModuleNotFoundError`.

mod attributes;
mod trees;

pub mod cli;
pub mod config;
pub mod detect;
pub mod extract;
pub mod finding;
pub mod rules;

pub use crate::extract::Error;
