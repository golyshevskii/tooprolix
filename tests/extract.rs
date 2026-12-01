//! The public API, exercised from outside the crate.
//!
//! The only reason for `crate-type = ["rlib"]`: unit tests inside `src/extract.rs` cannot catch an
//! item narrowed to `pub(crate)`. Touches each public item once; if it stops compiling, the API moved.

use std::path::Path;

use tooprolix::extract::{MIN_BLOCK_LINES, MIN_BLOCK_WORDS, ProseKind, extract, normalize};

#[test]
fn the_public_api_is_reachable_from_another_crate() {
    // 2 lines and 13 words: clears both halves of the size conjunction.
    let source = "# Retries are capped at three attempts here,\n\
                  # because the upstream service throttles us.\n";

    let blocks = extract(Path::new("client.py"), source).expect("the source is valid Python");

    assert_eq!(blocks.len(), 1);
    let block = &blocks[0];
    assert_eq!(block.kind, ProseKind::Comment);
    assert_eq!(block.kind.as_str(), "comment");
    assert_eq!(block.path, Path::new("client.py"));
    assert_eq!((block.line_start, block.line_end), (1, 2));
    assert!(block.raw.starts_with("# Retries are capped"));
    assert_eq!(block.normalized, normalize(&block.raw));
    assert_eq!(block.size_lines(), 2);
    assert_eq!(block.size_words(), 13);
    assert!(block.size_lines() >= MIN_BLOCK_LINES && block.size_words() >= MIN_BLOCK_WORDS);
    assert!(block.is_large_enough());
}

/// A caller's own `From` impl names the error through the crate-root re-export.
#[test]
fn the_error_type_is_reachable_through_the_crate_root() {
    let error: tooprolix::Error =
        extract(Path::new("notes.txt"), "").expect_err("only .py is a source");

    assert!(matches!(error, tooprolix::Error::UnsupportedSource(_)));
    assert!(error.to_string().contains("not a source"));
}
