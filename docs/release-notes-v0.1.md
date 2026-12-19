# Wurda v0.1.0 Release Notes

## Overview

Wurda `0.1.0` delivers the Milestone 0 and Milestone 1 open core for Proto-Germanic (`gem-pro`) and Elder Futhark (`elder-futhark`):

- **Pure-Rust `Core` SDK facade (`default = []`):** Deterministic, `#![forbid(unsafe_code)]`, I/O-free facade over `wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, and `wurda-prosody`, compiling cleanly to `wasm32-unknown-unknown` (`433,307 B` gzip `-9` linked probe locally with format 2.0 `ruzstd` and all four engines, `< 500,000 B` budget).
- **`wurda` CLI (21 commands across `cli` and `authoring` features):**
  - Dictionary, morphology, and prosody lookup: `search`, `entry`, `forms`, `analyse`, `alliterate`, `rhyme`.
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

- **Pack Format 2.0:** Replaces draft format 1.0 with compact LEB128 varint records, stride-32 string and etymology node tables, a hash-consed shared descendant DAG, and 32 KiB zstd block compression (`ruzstd`). The full Proto-Germanic pack (`5,764` entries, `7,790` senses, `178,431` forms) is `4,713,081 B` (`4.71 MB` decimal / `4.49 MiB`, down `24.61x` from `115,986,808 B`, SHA-256 `e4ff0775b23ceda51c94b91dab7eab7529e8d8de1663b1b1e57e858ba71f0765`).
- **Signed Data Release:** [`2026.10.01-1`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-1) in `wurda-lexicon-data`, built with `--release` (`0` blocking errors, `303` reviewed curated operations across `224` YAML files) and signed offline with the production Ed25519 minisign release key.
- **Embedded Public Key:** `BUILTIN_RELEASE_PUBKEY` embeds key ID `92C302CDDA0F3753` ([docs/wurda-release.pub](wurda-release.pub)), so `wurda verify` and `wurda data install` verify release packs without `--pubkey`.

## Published Engine Crates (`crates.io` `0.1.0`)

| Crate | Version | Published Source Commit |
| --- | --- | --- |
| `wurda-alphabet` | `0.1.0` | `7c5de6d3cf0e02429ea2488ae1a027fbb280d250` |
| `wurda-morphology` | `0.1.0` | `dfd595c898639ae39daf56385c85c89d5b4727fa` |
| `wurda-lexicon` | `0.1.0` | `0daba1b01dc4352be24bc6dbefaffc53b5f30b1a` |
| `wurda-lexicon-builder` | `0.1.0` | `0daba1b01dc4352be24bc6dbefaffc53b5f30b1a` |
| `wurda-prosody` | `0.1.0` | `7ae2d016efb489283057507dfbe4331301bf7dd5` |

## Verification, Conformance, and Budgets

- **Conformance vectors:** 66 deterministic cases across `alphabet` (`5`), `morphology` (`10`), `sdk` (`21`), and `cli` (`30`) (full-response JSON, byte-for-byte checked in CI on `tests/vectors/`).
- **Size and speed budgets ([docs/budgets.md](budgets.md)):**
  - Linked `wasm32-unknown-unknown` `wurda-wasm-probe`: `1,165,159 B` raw / `433,307 B` `gzip -9` locally (`< 500,000 B` gate).
  - Fixture pack (`29` entries, `644` forms): `34,178 B` in format 2.0 (`<= 8 MiB` regression cap).
  - Full `2026-10-01` PGmc pack (`5,764` entries in `2026.10.01-1`): `4,713,081 B` (`< 5,000,000 B` gate); draft format 2.0 measurements (`5,760` entries, `4,703,602 B`): `Pack::open` `1.665 ms` median (`< 20 ms`), CLI `info` `14.20 ms` mean / `15.28 ms` p95 (`16.7 MB` RSS), CLI `search sword` `21.13 ms` mean / `37.11 ms` p95 (`17.5 MB` RSS).
  - 4,000-entry synthetic scale pack (`129,814 B`): `Core::search` `6.55` to `221.31 us` mean and `Core::entry` `87.28` to `137.59 us` mean locally (`< 10 ms` gate).
  - Prosody scans on full pack: `Core::alliterate("harjaz")` `43.22 ms` mean (`58.32 ms` p95), `Core::rhyme("harjaz")` `20.31` to `31.71 ms` mean (`23.95` to `45.96 ms` p95).
- **Known v0.1 Notes:**
  - **Prosody p95:** `Core::alliterate("harjaz")` meets the `< 50 ms` budget on mean (`43.22 ms`) while p95 measures `58.32 ms` on idle Apple Silicon.
  - **Attestations and MS2/MS3 APIs:** All v0.1 outputs carry the `reconstructed` label (`inscriptions: []`, `checked_against: null`); Milestone 2 inscription attestations and name generation and Milestone 3 pack-update APIs return `not_available`.

## Attribution and Licensing

- **Code, schemas, and tooling (`wurda`, `wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, `wurda-prosody`, `wurda-ci`):** Mozilla Public License 2.0 (`MPL-2.0`, [LICENSE](../LICENSE)).
- **Lexicon packs and fixtures (`wurda-lexicon-data`, `tests/fixture/`):** `CC BY-SA 4.0`, derived from English Wiktionary via pinned `kaikki.org` dumps (`wiktextract`, Tatu Ylonen, LREC 2022) and Wurda contributors.
- **Morphological reference data (`ProtoGermanicDictionary` at commit `6879580a97fd882f0593ff50e8986458472231ce`):** `MIT` License (`Copyright (c) 2024 Andrey Skurlatov`), used in compiled-in `wurda-morphology` tables (`adjectives.toml`, `pronouns.toml`, `verbs.toml`) and curated `pgd` overrides.
- **Runological editions (`wurda-alphabet`):** Scandinavian Runic-text Database (`Rundata`, Uppsala University) and Wolfgang Krause and Herbert Jankuhn, *Die Runeninschriften im älteren Futhark* (1966).
