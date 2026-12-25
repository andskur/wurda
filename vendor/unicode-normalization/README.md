# unicode-normalization without the compatibility tables

This is [`unicode-normalization` 0.1.26](https://github.com/unicode-rs/unicode-normalization) from crates.io (MIT or Apache-2.0, tables under Unicode-3.0) with one change in `src/decompose.rs`: asking for a compatibility form (NFKC or NFKD) panics (`unimplemented!`) instead of looking it up. The published crate links the compatibility tables into every program, also when only NFC and NFD are used, and those tables are 28 KB of the gzipped WebAssembly file. The benchmarks, tests and scripts of the crate are left out.

Only the WebAssembly and Swift builds use this copy, through `[patch.crates-io]` in `wasm/Cargo.toml`, `swift/Cargo.toml`, and `benches/wasm-probe/Cargo.toml`. The `wurda` crate and the CLI use the published crate, and the parity checks of `wasm/tests` compare the two.

To move to a new version, copy `Cargo.toml`, the licence files and `src` from the new release and repeat the change.
