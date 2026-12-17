#![forbid(unsafe_code)]

//! Command-line entry point for `wurda`.

fn main() {
    println!("wurda {}", wurda::version());
}
