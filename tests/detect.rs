//! The detectors' public API, exercised from outside the crate.
//!
//! Same reason as `tests/extract.rs`. Touches each public item once; if it stops compiling, the
//! API moved.
//!
//! `Display` is called but not pinned byte for byte: it is a diagnostic, and the user-facing line
//! is [`tooprolix::finding::Finding`]'s, pinned in `tests/cli.rs`.

use std::path::Path;

use tooprolix::detect::duplicate::{Cluster, SHINGLE_K, SIMILARITY_THRESHOLD, duplicates};
use tooprolix::detect::volume::{
    DEFAULT_COMMENT_MAX_VOLUME, DEFAULT_DOCSTRING_MAX_VOLUME, Limits, Overrun, volume,
};
use tooprolix::extract::extract;

#[test]
fn the_duplicate_api_is_reachable_from_another_crate() {
    // Re-wrapped and reworded copies: the cluster carries an exact edge and a near edge at once.
    let left = "import os\n# The retry budget here is deliberately small, and that matters because\n\
                # the upstream service rate limits us on every fourth call.\n";
    let right = "import os\n#   The retry budget here is deliberately\n\
                 #   small, and that matters because the\n\
                 #   upstream service rate limits us on every fourth call.\n";
    let reworded = "import os\n# The retry budget here is deliberately small, and that matters because\n\
                    # the upstream service rate limits us on every fourth request.\n";
    let mut blocks = extract(Path::new("client.py"), left).expect("the source is valid Python");
    blocks.extend(extract(Path::new("server.py"), right).expect("the source is valid Python"));
    blocks.extend(extract(Path::new("worker.py"), reworded).expect("the source is valid Python"));

    let report = duplicates(&blocks, SIMILARITY_THRESHOLD);

    assert_eq!(SHINGLE_K, 3);
    assert!((SIMILARITY_THRESHOLD - 0.75).abs() < f64::EPSILON);
    assert_eq!(
        report.candidates, 2,
        "the exact-text pair is connected arithmetically; only the two mixed pairs are candidates"
    );
    assert_eq!(
        report.comparisons, 1,
        "the first mixed pair joins the group, so the second is not scored"
    );
    assert_eq!(report.clusters.len(), 1, "got {:?}", report.clusters);

    let cluster: &Cluster<'_> = &report.clusters[0];
    let addresses: Vec<&Path> = cluster
        .members
        .iter()
        .map(|member| member.path.as_path())
        .collect();
    assert_eq!(
        addresses,
        vec![
            Path::new("client.py"),
            Path::new("server.py"),
            Path::new("worker.py"),
        ]
    );
    assert_eq!(cluster.weakest.0.path, Path::new("client.py"));
    assert_eq!(cluster.weakest.1.path, Path::new("worker.py"));
    assert!(cluster.weakest_score < 1.0 && cluster.weakest_score >= SIMILARITY_THRESHOLD);
    // Reached, not pinned: see the module header.
    let diagnostic = cluster.to_string();
    for address in ["client.py:2", "server.py:2", "worker.py:2"] {
        assert!(diagnostic.contains(address), "{diagnostic}");
    }
}

/// `Limits` is built with a struct literal on purpose: `#[non_exhaustive]` would break the CLI and
/// only this test would notice.
#[test]
fn the_volume_api_is_reachable_and_configurable_from_another_crate() {
    // 232 words: over the default 200, under a raised limit.
    let source = format!("\"\"\"Overview.\n{}\"\"\"\n", "word ".repeat(231));
    let blocks = extract(Path::new("api.py"), &source).expect("the fixture is valid Python");

    let report = volume(&blocks, Limits::default());
    let relaxed = volume(
        &blocks,
        Limits {
            comment_max_volume: DEFAULT_COMMENT_MAX_VOLUME,
            docstring_max_volume: 500,
        },
    );

    assert_eq!(DEFAULT_DOCSTRING_MAX_VOLUME, 200);
    assert_eq!(DEFAULT_COMMENT_MAX_VOLUME, 100);
    assert_eq!(report.overruns.len(), 1, "got {:?}", report.overruns);

    let overrun: &Overrun<'_> = &report.overruns[0];
    assert_eq!(overrun.block.path, Path::new("api.py"));
    assert_eq!(overrun.words, 232);
    assert_eq!(overrun.max_volume, DEFAULT_DOCSTRING_MAX_VOLUME);
    // Reached, not pinned: see the module header.
    assert!(overrun.to_string().contains("api.py:1"), "{overrun}");
    assert!(
        relaxed.overruns.is_empty(),
        "a per-repository limit had no effect: {:?}",
        relaxed.overruns
    );
}
