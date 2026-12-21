# Wurda v0.3.1 Release Notes

Wurda `0.3.1` is a patch release that fixes `wurda data install` in standard CLI builds and shows full inscriptions wherever attestations are displayed.

Engine crates (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, `wurda-lexicon-builder`, `wurda-prosody`) stay at `0.1.0`. The signed Proto-Germanic lexicon pack stays at [`2026.10.01-1`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-1), and the signed inscriptions pack stays at [`wurda-inscriptions` `2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1) (both signed with key ID `92C302CDDA0F3753`). `wurda/wasm` (`wurda-wasm`) remains `publish = false` and unpublished.

## What Changed

- **`wurda data install` in the normal CLI:** Moved `wurda data install` into the `cli` feature so users installing via `cargo install wurda --features cli --locked` or the prebuilt release binaries can verify and install both lexicon (`WURDAPK\0`) and inscriptions (`WURDAIP\0`) packs without enabling `authoring`. Running `wurda data extract` without `authoring` prints a clear error naming the feature to enable.
- **Full inscription context in `attests` and `entry`:** `wurda attests <word>` now prints each full inscription under its row: runes (from Alphabet), verbatim Rundata transliteration (keeping section and line markers), and verbatim English translation. The attesting token is highlighted in both the runes and transliteration (`\x1b[1;7m...\x1b[0m` on a TTY without `NO_COLOR`, `[[...]]` otherwise), and long lines wrap with a hanging indent. Pass `--short` to restore the compact one-line-per-inscription layout. `wurda entry <word>` shows the same full blocks when there are 3 or fewer attestations, or a summary line pointing to `wurda attests <lemma>` when there are more than 3. The Rundata attribution line remains at the end.
- **Additive SDK, JSON, and WebAssembly APIs:** Added `#[non_exhaustive]` types (`AttestationContext`, `AttestsDetailResponse`, `EntryDetailWithContext`, `EntryResponseWithContext`, `InscriptionTokenWithSpan`, `InscriptionDetailWithSpans`, `InscriptionSummary`, `InscriptionsListResponse`) and `Core::{entry_full, attests_full, inscription_full, inscriptions}` while leaving all `0.3.0` public structs untouched. Updated `schemas/cli/envelope.schema.json` with additive optional fields (`transliteration`, `runes`, `token_span`, `token_runes_span`, `span`, `runes_span`) and the `inscriptions` command result. Added `inscriptions()` to `wurda-wasm` and updated `wasm/types.d.ts`.
- **Docs and CI:** Added a `CLI-Only Build and Tests` CI job running `--no-default-features --features cli`, added a docs test verifying every documented `wurda <subcommand>` exists in the CLI-only binary, updated `install.md` and `README.md` with exact copy-pasteable download and install commands (plus manual fallback), and added automated mdBook deployment on release tags.

## Compatibility

`cargo-semver-checks` against `0.3.0` passes with zero breaking changes (208 of 208 checks passing under both default features and `--features cli`).

## Install and Verify

```sh
cargo install wurda --version 0.3.1 --features cli --locked

curl -fLO https://github.com/andskur/wurda-lexicon-data/releases/download/2026.10.01-1/wurda-lexicon-gem-pro-2026.10.01-1.wpk
curl -fLO https://github.com/andskur/wurda-lexicon-data/releases/download/2026.10.01-1/wurda-lexicon-gem-pro-2026.10.01-1.wpk.minisig
curl -fLO https://github.com/andskur/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk
curl -fLO https://github.com/andskur/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk.minisig

wurda data install wurda-lexicon-gem-pro-2026.10.01-1.wpk
wurda data install wurda-inscriptions-2026.12.20-1.wpk

wurda attests harjaz
```

The manual fallback is to copy each `.wpk` file and its `.minisig` file into the platform data directory (`~/.local/share/wurda` on Linux, `~/Library/Application Support/wurda` on macOS, `%APPDATA%\wurda` on Windows) or into `WURDA_DATA`.
