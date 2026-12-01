//! The detectors: they consume the block contract from [`crate::extract`] and decide what makes
//! prose a finding. No detector walks the filesystem; [`crate::cli`] owns the walk.
//!
//! There are two finding shapes, so a consumer must not assume every finding has several addresses:
//!
//! * [`duplicate::Cluster`] is relational: a whole connected component of the similarity graph, so
//!   one rationale copied into `n` files is one finding, not `C(n, 2)`;
//! * [`volume::Overrun`] is per block. It does not reuse `Cluster` because a single-member cluster
//!   would contradict that type.

pub mod duplicate;
pub mod volume;
