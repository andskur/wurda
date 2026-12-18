# Wurda v0.1.0 Release Notes (Draft)

> **Pre-Release Status:** These release notes are staged for Andrew to attach when tagging `v0.1.0` after completing [docs/release-checklist.md](release-checklist.md). Before tagging `v0.1.0`, the remaining release-prep items in that checklist must be completed (`BUILTIN_RELEASE_PUBKEY`, signed `wurda-lexicon-data` `2026.10.01-1`, and `crates.io` publication of sibling crates).

## Overview

Wurda `0.1.0` delivers the Milestone 0 and Milestone 1 open core for Proto-Germanic (`gem-pro`) and Elder Futhark (`elder-futhark`):

- **Pure-Rust `Core` SDK facade (`default = []`):** Deterministic, `#![forbid(unsafe_code)]`, I/O-free facade over `wurda-alphabet`, `wurda-morphology`, and `wurda-lexicon`, compiling cleanly to `wasm32-unknown-unknown` (`374,388 B` gzip `-9` linked probe on CI, `< 500,000 B` budget).
- **`wurda` CLI (19 commands across `cli` and `authoring` features):**
  - Dictionary and morphology lookup: `search`, `entry`, `forms`, `analyse`.
  - Runic writing, reading, transliteration, and metadata: `write`, `read`, `translit`, `scripts`, `profiles`, `info`.
  - Authoring, release signing, and conformance verification: `data extract`, `data install`, `build lexicon`, `validate`, `diff`, `sign`, `verify`, `vectors generate`, `vectors check`.
  - Canonical `--json` output envelope (`format: 1`, validated against `schemas/cli/envelope.schema.json`) and documented exit codes (`0`, `2`, `3`, `4`, `5`, `6`).

## Installers and Supported Targets

Built by `cargo-dist` (`0.34.0`) with features `cli` and `authoring` for:

- Apple Silicon macOS (`aarch64-apple-darwin`)
- Intel macOS (`x86_64-apple-darwin`)
- Linux x86_64 (`x86_64-unknown-linux-gnu`)
- Linux ARM64 (`aarch64-unknown-linux-gnu`)
- Windows x86_64 (`x86_64-pc-windows-msvc`)

Prebuilt shell (`wurda-installer.sh`) and PowerShell (`wurda-installer.ps1`) installers plus per-platform archives and `sha256.sum` checksums are produced when `v0.1.0` is tagged.

## Proto-Germanic Lexicon Data (`2026.10.01-1`)

The CLI makes no network calls in `0.1.0`; install a `.wpk` lexicon pack via `wurda data install <FILE>` or `--pack <FILE>` (or run packless for `write`, `translit`, `scripts`, `profiles`, `info`, and `read --pairing none`).

- **Current Draft Data Release (`SF-384`):** Unsigned preview release `v2026.10.01-1-draft` (`487160464`, `https://github.com/andskur/wurda-lexicon-data/releases/tag/untagged-e78ddddbbcf1c83ef4d6`, `5,760` entries, `7,784` senses, `178,223` forms) in `wurda-lexicon-data`.
- **Target Signed Data Release:** To be promoted to `2026.10.01-1` once Andrew and at least one expert reviewer complete curated review (`193` YAML files / `254` `status: imported` operations), resolve preview diagnostics, pass `--mode release`, and sign the `.wpk` and `manifest.json` with the offline `SF-353` Ed25519 minisign key.

## Verification, Conformance, and Budgets

- **Conformance vectors:** 56 deterministic cases across `alphabet`, `morphology`, `sdk`, and `cli` (full-response JSON, byte-for-byte checked in CI on `tests/vectors/`).
- **Size and speed budgets ([docs/budgets.md](budgets.md)):**
  - Linked `wasm32-unknown-unknown` `wurda-wasm-probe`: `990,934 B` raw / `374,388 B` `gzip -9` on CI (`< 500,000 B` gate).
  - Fixture pack (`29` entries, `644` forms): `6,437,336 B` (`<= 8 MiB` regression cap).
  - 4,000-entry synthetic scale pack: `Core::search` `5.02` to `358.03 us` mean and `Core::entry` `100.51` to `140.12 us` mean on CI (`< 10 ms` gate).
  - CLI `wurda --version` (`1.06 ms` CI mean) and `wurda --pack fixture info` (`18.36 ms` CI mean, `< 100 ms` gate on fixture).
- **Known v0.1 Gaps / Pre-Release Notes:**
  - **Full PGmc `.wpk` size and startup:** The full `2026-10-01` Proto-Germanic `.wpk` (`~115.4 MB` / `115.9 MB` preview) exceeds the proposed `5 MB` pack size target and `100 ms` CLI startup target (`0.17` to `0.57 s`, `237 MB` peak RSS) due to repeated inline `Etym` trees in pack format v1 (tracked for pack format v2 under `SF-381` / `SF-426`).
  - **Attestations and MS2/MS3 APIs:** All v0.1 outputs carry the `reconstructed` label (`inscriptions: []`, `checked_against: null`); Milestone 2 inscription attestations and name generation and Milestone 3 pack-update APIs return `not_available`.

## Attribution and Licensing

- **Code, schemas, and tooling (`wurda`, `wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, `wurda-ci`):** Mozilla Public License 2.0 (`MPL-2.0`, [LICENSE](../LICENSE)).
- **Lexicon packs and fixtures (`wurda-lexicon-data`, `tests/fixture/`):** `CC BY-SA 4.0`, derived from English Wiktionary via pinned `kaikki.org` dumps (`wiktextract`, Tatu Ylonen, LREC 2022) and Wurda contributors.
- **Morphological reference data (`ProtoGermanicDictionary` at commit `6879580a97fd882f0593ff50e8986458472231ce`):** `MIT` License (`Copyright (c) 2024 Andrey Skurlatov`), used in compiled-in `wurda-morphology` tables (`adjectives.toml`, `pronouns.toml`, `verbs.toml`) and curated `pgd` overrides (`SF-356` licensing note tracked on `SF-426`).
- **Runological editions (`wurda-alphabet`):** Scandinavian Runic-text Database (`Rundata`, Uppsala University) and Wolfgang Krause and Herbert Jankuhn, *Die Runeninschriften im älteren Futhark* (1966).
