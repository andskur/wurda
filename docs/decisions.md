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

## 2026-12-17: Read Rust toolchain pin from rust-toolchain.toml in shared CI

- **Question:** Whether `wurda-ci` reusable workflows should accept a `rust-toolchain` input or read the pin from each repository's `rust-toolchain.toml`.
- **Options:** Pass a `rust-toolchain` workflow input (risking drift with `rust-toolchain.toml`) vs read `channel` from `rust-toolchain.toml` directly.
- **Choice:** `wurda-ci`'s `rust-ci.yml` reads `channel` from `rust-toolchain.toml` and passes it to `dtolnay/rust-toolchain`, with no separate `rust-toolchain` workflow input.
- **Reason:** Keeps `rust-toolchain.toml` as the single source of truth across local development and CI.
- **Spec section:** High-level architecture (Security), SF-351
- **PR:** https://github.com/andskur/wurda/pull/3

## 2026-12-17: Run release-pr only via workflow_dispatch and trigger release PR checks manually

- **Question:** How `release-plz` is triggered and how its PRs run CI checks without storing `CARGO_REGISTRY_TOKEN`, adding a personal access token, or enabling `can_approve_pull_request_reviews` in repository settings.
- **Options:** Trigger `release-pr` on every push to `main` (which fails while `can_approve_pull_request_reviews: false`, and enabling it lets GitHub Actions approve PRs) and store tokens in secrets vs run `release-pr` on `workflow_dispatch` only with `github.token` and run `ci.yml` via `workflow_dispatch` (or an empty commit) on the release branch.
- **Choice:** Reusable `wurda-ci` `rust-release.yml` runs `release-plz release-pr` only using `github.token` (no crates.io token, no tag/publish jobs); callers trigger `release.yml` / `release-pr.yml` on `workflow_dispatch` only and enable `workflow_dispatch` on `ci.yml`, while Andrew pushes tags and runs `cargo publish` locally and decides later on `SF-426` whether to enable Actions PR creation.
- **Reason:** Keeps CI free of publish tokens, avoids red runs on `main` pushes while preserving repo security defaults (`can_approve_pull_request_reviews: false`), and keeps release PRs verifiable before review.
- **Spec section:** High-level architecture (Delivery, Security), SDK spec (Delivery), Lexicon spec (Delivery), SF-352
- **PR:** https://github.com/andskur/wurda/pull/5
