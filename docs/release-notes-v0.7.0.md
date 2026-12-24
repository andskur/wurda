# wurda v0.7.0

This release adds support for opening multiple inscriptions packs at once and introduces `WURDAIP` format `2.0`, enabling the continental early runic inscriptions pack (`2026.12.24-2`, RunesDB.de, CC BY-SA 4.0) to sit cleanly beside the Scandinavian Rundata pack (`2026.12.20-1`, ODbL) with separate source attribution and licences on every record.

Engine crates remain at `wurda-alphabet 0.1.0`, `wurda-morphology 0.2.0`, `wurda-lexicon 0.3.0`, `wurda-lexicon-builder 0.3.0`, and `wurda-prosody 0.2.0`. Signed data packs are [`2026.10.01-3`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-3) (format `2.2`), [`2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1) (Scandinavia, format `1.0`), and [`2026.12.24-2`](https://github.com/andskur/wurda-inscriptions-continental/releases/tag/2026.12.24-2) (Germany and neighbours, format `2.0`, `146,436 B`).

## Added

- Multi-pack inscriptions loading in `Core`, CLI, WebAssembly (`Wurda.withInscriptionsPacks`), and Swift FFI (`WurdaCore::open_multi`), returning answers across all open packs in deterministic order (`scandinavia` first, then `(corpus_id, data_version, source.database)`).
- `WURDAIP` format `2.0` carrying per-pack `corpus_id`/`corpus_label`, per-record `corpus`, `corpus_label`, `region_label`, `source_id`, `source_url`, `title_en`, `title_de`, `certainty_note`, coordinates (`lat_e6`/`lon_e6`), line-level damage and pre-rendered runes fields (`cleaned`, `runes`, `runes_basis`, `runes_reason`, `damage`), and `PackedLinkSource::Corpus`.
- Multi-match lookup for shared signa (for example `SG-125`), returning every matching object with `additional_matches` in JSON and numbered `[1 of N]` sections in CLI output.
- Lossless format `1.0` reader defaulting `corpus_id` to `scandinavia` so existing Rundata packs keep working with strictly additive JSON changes.
- `wurda data install` replaces only an older pack with the same `corpus_id`, leaving other corpora and unreadable future formats untouched.
- `wurda build inscriptions` derives manifest `url` (`release_repo`), `name` (`manifest_name`), and `language` from `config/source.json` and sets `min_sdk` from the pack format major version (`0.7.0` for format `2.0`).

## Upgrade note

- Once a second inscriptions pack (such as `2026.12.24-2`) is installed in a shared data folder, `wurda 0.6.0` exits with status `4` (`multiple inscriptions packs found`) without deleting any files. Pointed at a format `2.0` pack alone, `wurda 0.6.0` exits with status `4` (`unsupported inscriptions pack major version 2 (supported: 1)`). Upgrade every tool sharing that data folder to `0.7.0` or newer.

## Budgets

- `wurda-wasm-probe.wasm`: `1,277,332 B` raw / `472,216 B` gzip `-9` (gate `< 500,000 B`).
- `wurda_wasm_bg.wasm`: `1,944,203 B` raw / `604,512 B` gzip `-9` on Linux CI (gate raised from `595,000 B` to `614,518 B`, below the approved `700,000 B` ceiling).
- Continental inscriptions pack `2026.12.24-2`: `146,436 B` (gate `< 1,000,000 B`, SHA-256 `a1df7acc31d07e15217bbf178046580ee8c9afbd3678a388065756ee938719c8`).

## Attribution

Dictionary data: English Wiktionary contributors via kaikki.org (wiktextract; Tatu Ylonen, LREC 2022) and Wurda contributors, CC BY-SA 4.0.
Scandinavian inscriptions: Based on the Scandinavian Runic-text Database, Uppsala University (ODbL).
Continental inscriptions: Based on RunesDB.de find data (Zenodo 17531311), Gottingen Academy of Sciences and Humanities in Lower Saxony (RuneS), CC BY-SA 4.0.
