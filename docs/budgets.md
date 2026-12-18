# Size and Speed Budgets

This document records the target budgets from [docs/architecture.md](architecture.md) and [docs/spec.md](spec.md), what CI enforces on every pull request in [.github/workflows/budgets.yml](../.github/workflows/budgets.yml), current measured numbers (across the fixture pack, a synthetic 4,000-entry scale pack, and full-pack reference runs), and known v0.1 gaps.

## Summary of Targets and Enforced Gates

| Area | Spec / Architecture Target (*proposed*) | CI Enforced Gate (`budgets.yml`) | Current Measured Status |
| --- | --- | --- | --- |
| Linked `wasm32` size (engines + `Core`, no `.wpk` data) | `< 500 KB` (`500,000 B`) gzipped | `gzip -9 < 500,000 B` on `wurda-wasm-probe` (`--no-default-features`, `opt-level = "z"`, LTO, panic abort, stripped) | **PASS:** `1,072,993 B` raw, `401,356 B` gzip `-9` locally (with all four engines including `wurda-prosody`) |
| Fixture lexicon `.wpk` size (29 entries, 644 forms) | Builder regression guard | `<= 8,388,608 B` (`8 MiB`) | **PASS:** `6,437,336 B` (`6.14 MiB`) |
| Full `2026-10-01` Proto-Germanic `.wpk` size (5,764 entries) | `< 5 MB` (`5,000,000 B`) with all forms | Fails if `WURDA_FULL_PGMC_PACK > 5,000,000 B` when supplied locally | **GAP (v0.1 format):** `115,443,224 B` (`115.4 MB`, deferred to pack format v2) |
| `Pack::open` (lexicon pack open) | `< 20 ms` (`20,000 us`) | Fixture: `mean <= 5,000 us`, `p95 <= 10,000 us` | **PASS on fixture:** `1,575.89 us` mean; **GAP on full pack:** `51` to `57 ms` |
| CLI start to first output | `< 100 ms` with Proto-Germanic pack | `wurda --version` & `wurda --pack fixture info` `mean/p95 <= 100,000 us` | **PASS on fixture:** `3.08 ms` / `13.13 ms` mean; **GAP on full pack:** `0.17` to `0.57 s` (`237 MB` RSS) |
| `Core::paradigm` | `< 100 us` | `mean <= 200 us`, `p95 <= 300 us` (`2x`/`3x` CI headroom) | **PASS:** `6.93 us` mean (`7.58 us` p95) |
| `Core::analyse` (pack + morphology) | `< 1 ms` (`1,000 us`) | `mean <= 1,000 us`, `p95 <= 1,500 us` | **PASS:** `1.55 us` (pack) / `35.00 us` (morphology) mean |
| `Core::write` (untraced) | `<= 50 us` | `mean <= 150 us`, `p95 <= 250 us` (`3x`/`5x` CI headroom) | **PASS:** `6.50 us` mean (`6.58 us` p95) |
| `Core::write` (traced, 4 alts) | Tracked deviation over `50 us` | `mean <= 300 us`, `p95 <= 500 us` | **PASS (tracked deviation):** `80.10 us` mean (`116.67 us` p95) |
| `Core::read` (8 runes + lexicon, `ᚠᛟᚱᛁᛃᚨᚾᚨ`) | `<= 2 ms` (`2,000 us`) | `mean <= 4,000 us`, `p95 <= 6,000 us` (`2x`/`3x` CI headroom) | **PASS:** `1,876.28 us` mean (`2,356.83 us` p95) on fixture |
| `Core::search` & `Core::entry` (synthetic 4,000-entry pack) | `< 10 ms` (`10,000 us`) on mid-range phone | `mean <= 10,000 us`, `p95 <= 10,000 us` (`<= 500/1,000 us` on fixture) | **PASS:** `3.92` to `185.82 us` mean on 4,000 entries (`629` to `797 us` reference search on full pack) |
| `Core::alliterate` & `Core::rhyme` (full `2026-10-01` pack, 5,764 entries) | `< 50 ms` release scan | Manual release benchmark (`tests/prosody_sdk.rs`, `#[ignore]`) | **PASS:** `15.61` to `18.69 ms` mean (`16.63` to `20.39 ms` p95) |

## 1. Linked `wasm32-unknown-unknown` Size

`benches/wasm-probe` builds a linked `wasm32-unknown-unknown` binary with `default-features = false` (`opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`) calling `Core::open` (with runtime byte slices, no embedded `.wpk`) and exercising every public `Core` operation (`info`, `scripts`, `profiles`, `pairings`, `search`, `entry`, `etymology`, `paradigm`, `analyse`, `write`, `read`, `transliterate`) so LTO cannot strip any of the three engines:

```sh
cargo build --manifest-path benches/wasm-probe/Cargo.toml --target-dir target --locked --release --target wasm32-unknown-unknown
```

Measured numbers (Rust `1.100.1`):

- Local Apple Silicon (with all four engines including `wurda-prosody`): `1,072,993 B` raw, `401,356 B` `gzip -9` (`98,644 B` below the `500,000 B` decimal `500 KB` gate).
- Prior three-engine baseline (before `wurda-prosody`): `991,334 B` raw, `374,377 B` `gzip -9` locally (`990,934 B` raw / `374,388 B` `gzip -9` on CI).
- With `Core::open_builtin` (including compiled-in Alphabet and Morphology packs, measured in probe testing): `990,848 B` raw, `374,048 B` `gzip -9`.

## 2. Lexicon Pack Size and Full-Pack Gap

The deterministic 29-entry, 644-form fixture `.wpk` built from `tests/fixture/` measures `6,437,336 B` (`6.14 MiB`) and is guarded in CI (`tests/budgets.rs` and `examples/budget_bench.rs`) at `<= 8,388,608 B` (`8 MiB`) against builder regressions.

Both the fixture pack and the full `2026-10-01` Proto-Germanic `.wpk` (`115,443,224 B` / `115.4 MB` for `5,764` entries in the v0.1 preview build) exceed the proposed `5 MB` (`5,000,000 B`) target because pack format v1 stores repeated inline `Etym` / descendant tree metadata per descendant node. Passing `WURDA_FULL_PGMC_PACK=/path/to/pack.wpk` to `budget_bench` strictly fails (`exit 1`) if size exceeds `5,000,000 B`. Pack format v2 deduplication and compression are planned post-v0.1.

## 3. Startup and Per-Operation Timings (`budget_bench --release`)

Run locally via:

```sh
cargo build --locked --release --features cli --bin wurda
cargo build --manifest-path benches/wasm-probe/Cargo.toml --target-dir target --locked --release --target wasm32-unknown-unknown
cargo run --locked --release --all-features --example budget_bench -- --require-wasm --require-cli
```

### A. Fixture Pack (`29` entries, `644` forms) and CLI Subprocess Measurements (Local Apple Silicon, Release)

| Measurement | Mean (`us`) | p95 (`us`) | Direct Engine Mean (`us`) | CI Gate (`mean / p95 us`) |
| --- | ---: | ---: | ---: | --- |
| `Pack::open` (fixture) | `1,575.89` | `2,075.29` | - | `5,000 / 10,000` |
| `Core::open_builtin(verify=true)` | `5,320.75` | `6,685.92` | - | `15,000 / 25,000` |
| `Core::open_builtin(verify=false)` | `1,925.78` | `2,620.54` | - | `6,000 / 10,000` |
| `CLI wurda --version` | `3,075.38` | `4,982.79` | - | `100,000 / 100,000` |
| `CLI wurda --pack fixture info` | `13,128.62` | `14,610.00` | - | `100,000 / 100,000` |
| `Core::paradigm` (`gem-pro/swerda-1`) | `6.93` | `7.58` | `0.37` (`Pack::forms`) | `200 / 300` |
| `Core::analyse` (pack `"swerdamaz"`) | `1.55` | `1.67` | `0.91` (`Pack::by_form`) | `1,000 / 1,500` |
| `Core::analyse` (morphology `"wulfōz"`) | `35.00` | `53.04` | `25.83` (`Morphology::analyse`) | `1,000 / 1,500` |
| `Core::write` (untraced `"hundaz"`) | `6.50` | `6.58` | `7.21` (`Alphabet::write`) | `150 / 250` |
| `Core::write` (traced `"hundaz"`, 4 alts) | `80.10` | `116.67` | `85.30` (`Alphabet::write`) | `300 / 500` |
| `Core::read` (8 runes `"ᚠᛟᚱᛁᛃᚨᚾᚨ"`) | `1,876.28` | `2,356.83` | `266.44` (`Alphabet::read` without lexicon) | `4,000 / 6,000` |
| `Core::search` (fixture gloss `"sword"`) | `22.17` | `22.62` | - | `500 / 1,000` |
| `Core::search` (fixture headword `"swerda"`) | `3.70` | `3.79` | - | `500 / 1,000` |
| `Core::search` (fixture typo `"swerdx"`) | `5.90` | `6.00` | - | `500 / 1,000` |
| `Core::entry` (fixture ID `"gem-pro/swerda-1"`) | `140.57` | `218.00` | - | `500 / 1,000` |
| `Core::entry` (fixture lemma `"hildiz"`) | `101.41` | `166.62` | - | `500 / 1,000` |

### B. Synthetic Scale Pack (`4,000` entries, `16,000` forms, `3,383,368 B`)

| Measurement | Mean (`us`) | p95 (`us`) | Direct Engine Mean (`us`) | Wrapper Overhead | CI Gate (`mean / p95 us`) |
| --- | ---: | ---: | ---: | ---: | --- |
| `Core::search` (gloss `"sword"`) | `185.82` | `253.67` | `182.43` | `+3.39 us` (`+1.9%`) | `10,000 / 10,000` |
| `Core::search` (headword `"kalbaaab"`) | `3.92` | `13.42` | `1.54` | `+2.37 us` | `10,000 / 10,000` |
| `Core::search` (typo `"swerdx"`) | `166.24` | `235.12` | `172.57` | `-6.33 us` | `10,000 / 10,000` |
| `Core::entry` (ID `"gem-pro/swerda-1"`) | `86.30` | `137.17` | - | - | `10,000 / 10,000` |
| `Core::entry` (lemma `"kalbaaabą"`) | `110.60` | `146.62` | - | - | `10,000 / 10,000` |

### C. Reference Full `2026-10-01` Proto-Germanic Pack (`5,764` entries, Apple Silicon)

Measured against the local uncompacted full `2026-10-01` PGmc pack (`115.4 MB` / `115.9 MB` preview):

- `Pack::open`: `51` to `57 ms` (exceeds the `20 ms` target)
- `Core::open_builtin`: `106 ms` with SHA-256 verification enabled, `44 ms` unverified
- CLI startup: `0.17` to `0.57 s`, `237 MB` peak RSS (exceeds the `100 ms` target)
- `Core::search` (`"sword"`, `"swerdx"`, `"thurasiz"`): `629` to `797 us` (within `< 10 ms`)
- `Core::entry`: `143 us` (within `< 10 ms`)
- `Core::read` (10 runes: `1.25 ms` mean; 11 runes: `1.51 ms` mean, `2.03 ms` p95)
- `Core::alliterate("harjaz")` (605 matches): `15.61 ms` mean, `16.63 ms` p95 (under the `< 50 ms` budget)
- `Core::rhyme("harjaz")` (full, 27 matches): `16.41 ms` mean, `18.50 ms` p95
- `Core::rhyme("harjaz", half: true)` (6 matches): `16.29 ms` mean, `18.27 ms` p95
- `Core::rhyme("harjaz", loose: true)` (252 matches with exact normalised `is_lemma`; prior 251-match run measured `18.69 ms` mean, `20.39 ms` p95 on idle Apple Silicon)
