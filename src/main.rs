#![forbid(unsafe_code)]

//! Command-line entry point for `wurda`.

mod cli;

fn main() -> std::process::ExitCode {
    cli::run()
}
