//! A deliberate panic, so `[profile.release]`'s panic strategy can be observed.
//!
//! `tests/cli.rs::a_panic_in_a_release_build_stays_a_code_and_keeps_its_output` runs this under
//! `--release` and asserts what `panic = "abort"` would break: an exit code instead of a signal,
//! and buffered bytes still flushed. An example, not a `[[bin]]`, so the wheel never ships it.
use std::io::Write as _;

fn main() {
    let mut out = std::io::BufWriter::new(std::io::stdout());
    // Stays in the buffer: only unwinding's `Drop` flushes it, `abort` loses it.
    write!(out, "buffered-before-the-panic").expect("writing into a BufWriter's own buffer");
    panic!("deliberate: proving the panic strategy is unwind");
}
