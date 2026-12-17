# Wurda Decision Log

This log records engineering and linguistic choices made while building Wurda where a specification was silent, marked proposed, or needed a temporary stand-in. Every change to this file goes through a pull request.

## Entry format

- **Date:** YYYY-MM-DD
- **Question:** What needed deciding
- **Options:** Alternatives considered
- **Choice:** What was chosen
- **Reason:** Why this keeps the engines deterministic, I/O-free, wasm-ready, and easy to change
- **Spec section:** Relevant document and section
- **PR:** Pull request link or identifier

---

## 2026-12-17: Rust edition 2024 and pinned toolchain 1.100.1

- **Question:** Which Rust edition and pinned toolchain version to use across all Rust repositories.
- **Options:** Rust 2021 edition vs Rust 2024 edition; pinning the installed stable toolchain `1.100.1` vs an older toolchain.
- **Choice:** Rust `edition = "2024"` (resolver 3 by default; `wurda-lexicon` is a two-crate workspace per the Lexicon spec, the others are single packages per the component spec layouts) with `rust-toolchain.toml` pinned to `1.100.1` including `rustfmt`, `clippy`, and `wasm32-unknown-unknown`.
- **Reason:** Matches the active toolchain in the build environment, enforces modern Rust safety defaults, and keeps CI and local builds identical across all platforms.
- **Spec section:** High-level architecture (Technical stack, Security)
- **PR:** https://github.com/andskur/wurda/pull/1
