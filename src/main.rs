//! The `tooprolix` executable: a thin wrapper over [`tooprolix::cli`].
//!
//! Returns [`std::process::ExitCode`] rather than calling [`std::process::exit`], which skips
//! destructors and can lose stdout's last buffer.

fn main() -> std::process::ExitCode {
    // Dropping `argv[0]` is this entry point's convention, not the parser's.
    tooprolix::cli::run(std::env::args_os().skip(1))
}
