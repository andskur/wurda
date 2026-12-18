# Size and Speed Budgets

This document records the target budgets from [docs/architecture.md](architecture.md) and [docs/spec.md](spec.md), what CI enforces on every pull request in [.github/workflows/budgets.yml](../.github/workflows/budgets.yml), current measured numbers, and known v0.1 gaps.

## Summary of Targets and Enforced Gates

| Area | Spec / Architecture Target (*proposed*) | CI Enforced Gate (`budgets.yml`) | Current Measured Status |
| --- | --- | --- | --- |
| Linked `wasm32` size (engines + `Core`, no `.wpk` data) | `< 500 KB` (`512,000 B`) gzipped | `gzip -9 < 512,000 B` on `wurda-wasm-probe` (`--no-default-features`, `opt-level = "z"`, LTO, panic abort, stripped) | **PASS:** `991,334 B` raw, `374,377 B` (`365.6 KiB`) gzip `-9` |
| Fixture lexicon `.wpk` size (29 entries, 644 forms) | Regression guard for pack builder changes | `<= 8,388,608 B` (`8 MiB`) | **PASS:** `6,437,336 B` (`6.14 MiB`) |
| Full `2026-10-01` Proto-Germanic `.wpk` size (5,764 entries) | `< 5 MB` (`5,242,880 B`) with all forms | Advisory / tracked (`WURDA_FULL_PGMC_PACK` when supplied locally) | **GAP (v0.1 format):** `115,440,088 B` (`110.1 MiB` / `115.4 MB`) |
| Search and lookup latency (warm release build) | `< 10 ms` (`10,000 us`) on a mid-range phone | `mean <= 5,000 us` (`5 ms`), `p95 <= 10,000 us` (`10 ms`) per op on fixture pack | **PASS:** `1.64 us` to `773.20 us` mean (`1.75 us` to `1,140.08 us` p95) |
| Full-pack CLI startup to first output | `< 100 ms` with Proto-Germanic pack | Measured on `Core::open_builtin` (fixture); full pack tracked on `SF-426` | **GAP (full pack):** `5.20 ms` fixture verified (`1.93 ms` unverified); `0.17` to `0.57 s` (`237 MB` RSS) on `115.9 MB` preview pack |

## 1. Linked `wasm32-unknown-unknown` Size

`benches/wasm-probe` builds a linked `wasm32-unknown-unknown` binary with `default-features = false` (`opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`) calling `Core::open` (with runtime byte slices, no embedded `.wpk`) and exercising every public `Core` operation (`info`, `scripts`, `profiles`, `pairings`, `search`, `entry`, `etymology`, `paradigm`, `analyse`, `write`, `read`, `transliterate`) so LTO cannot strip any of the three engines:

```sh
cargo build --manifest-path benches/wasm-probe/Cargo.toml --target-dir target --release --target wasm32-unknown-unknown --locked
```

Measured locally on Apple Silicon (Rust `1.100.1`):

- `wurda-wasm-probe.wasm` raw: `991,334` bytes (`968.1 KiB`)
- `wurda-wasm-probe.wasm` `gzip -9`: `374,377` bytes (`365.6 KiB`, `137,623` bytes below the `512,000`-byte gate)
- With `Core::open_builtin` (including compiled-in Alphabet and Morphology packs, measured in probe testing): `990,848` bytes raw, `374,048` bytes `gzip -9`.

## 2. Lexicon Pack Size and Full-Pack Gap

The deterministic 29-entry, 644-form fixture `.wpk` built from `tests/fixture/` measures `6,437,336` bytes (`6.14 MiB`) and is guarded in CI (`tests/budgets.rs` and `examples/budget_bench.rs`) at `<= 8,388,608` bytes (`8 MiB`).

Both the fixture pack and the full `2026-10-01` Proto-Germanic `.wpk` (`115,440,088` bytes / `110.1 MiB` for `5,764` entries in `SF-381`/`SF-384`) exceed the proposed `5 MB` target because pack format v1 stores repeated inline `Etym` / descendant tree metadata per descendant node. Pack format v2 deduplication and compression are tracked on Linear `SF-426` and `SF-381`.

## 3. Startup and Lookup Timing (`budget_bench --release`)

Run locally via:

```sh
cargo run --release --all-features --example budget_bench -- --require-wasm
```

Measured locally on Apple Silicon (Rust `1.100.1`, release mode, `20` warmup + `200` timed iterations on the `6.44 MB` fixture pack):

| Operation | Mean (`us`) | p95 (`us`) | Direct Engine Mean (`us`) | Notes |
| --- | ---: | ---: | ---: | --- |
| `Core::open_builtin(verify=true)` | `5,200.93` | `6,230.75` | - | Includes SHA-256 section + FST verification |
| `Core::open_builtin(verify=false)` | `1,932.33` | `2,832.04` | - | Pack index load only |
| `Core::search` (English gloss `"sword"`) | `23.75` | `36.21` | `12.13` (`Pack::search`) | `+11.61 us` for entry class/gender lookup and `Label` mapping |
| `Core::search` (headword `"swerda"`) | `3.77` | `3.88` | `2.46` (`Pack::search`) | `+1.31 us` SDK mapping |
| `Core::search` (typo `"swerdx"`) | `6.32` | `6.42` | `56.86` (`Pack::search` standalone) | Warm cache; well under `1 ms` |
| `Core::entry` (ID `"gem-pro/swerda-1"`) | `138.26` | `245.58` | `0.47` (`Pack::entry`) | Includes etymology tree, descendants, and `Alphabet::write` rune rendering |
| `Core::entry` (lemma `"hildiz"`) | `99.11` | `161.12` | - | Includes disambiguation + `Alphabet::write` |
| `Core::paradigm` (`"gem-pro/swerda-1"`) | `6.81` | `8.04` | `0.39` (`Pack::forms`) | Includes `Label` + metadata mapping |
| `Core::analyse` (pack `"swerdamaz"`) | `1.64` | `1.75` | `0.96` (`Pack::by_form`) | `+0.68 us` SDK mapping |
| `Core::analyse` (morphology `"wulfōz"`) | `38.93` | `90.12` | `78.37` (`Morphology::analyse`) | Morphological suffix analysis fallback |
| `Core::write` (`"hundaz"`) | `83.28` | `152.67` | `98.27` (`Alphabet::write`) | Phonological parse + Elder Futhark rules + trace |
| `Core::read` (`"ᚺᛁᛚᛞᛁᛉ"`) | `773.20` | `1,140.08` | `250.87` (`Alphabet::read` without lexicon) | `+522.33 us` for rune-key pack lookups and Morphology slot merging |

### Notes on Proposed Targets vs Fixture Benchmarks

- **Wrapper overhead (`< 10%` proposed):** On microsecond-scale fixture queries (`0.4` to `12 us`), allocating response structs (`String`, `Vec`, `Label`) adds `~1` to `12 us` of constant work (while `Core::entry` and `Core::read` additionally call `Alphabet::write`, descendant resolution, and lexicon/morphology slot merging by design). On millisecond-scale queries against a full pack, constant struct-mapping overhead stays negligible.
- **Full-pack startup (`< 100 ms` proposed):** On the `115.9 MB` uncompacted preview pack (`SF-381`), CLI startup (`fs::read` + `Arc::from` + SHA-256 verification under `#![forbid(unsafe_code)]`) measured `0.17` to `0.57 s` and `237 MB` peak RSS (`docs/decisions.md`), tracked on `SF-426` alongside pack format v2 shrinking.
