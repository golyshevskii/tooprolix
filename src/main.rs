//! The `tooprolix` executable: a thin wrapper over [`tooprolix::cli`].

// Abort would end a panic in SIGABRT, not an exit code, and lose the buffered stdout. Checked here,
// because a profile, `.cargo/config.toml`, `RUSTFLAGS` or the environment can each select it.
#[cfg(panic = "abort")]
compile_error!("tooprolix requires panic = \"unwind\"");

fn main() -> std::process::ExitCode {
    // Not `std::process::exit`, which skips destructors and can lose stdout's last buffer.
    tooprolix::cli::run(std::env::args_os().skip(1))
}
