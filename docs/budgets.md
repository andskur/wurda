# Size and Speed Budgets

This document records the target budgets from [docs/architecture.md](architecture.md) and [docs/spec.md](spec.md), what CI enforces on every pull request in [.github/workflows/budgets.yml](../.github/workflows/budgets.yml), current measured numbers (across the fixture pack, a synthetic 4,000-entry scale pack, and full-pack reference runs), and known v0.1 gaps.

## Summary of Targets and Enforced Gates

| Area | Spec / Architecture Target (*proposed*) | CI Enforced Gate (`budgets.yml`) | Current Measured Status |
| --- | --- | --- | --- |
| Linked `wasm32-unknown-unknown` size (engines + `Core`, no `.wpk` data) | Maintainer decision (2026-12-24): `wurda-wasm-probe < 600,000 B` gzipped (`500,000 B + 100,000 B`); `wurda_wasm_bg.wasm < 700,000 B` gzipped (optimize before `660,000 B`) | `gzip -9 < 585,000 B` on `wurda-wasm-probe`; `gzip -9 < 700,000 B` on `wurda_wasm_bg.wasm` | **PASS:** with bindrunes, on Linux CI: probe `1,636,083 B` raw / `580,368 B` gzip `-9`; bindings `2,182,149 B` raw / `699,575 B` gzip `-9` after `wasm-opt -O1 --converge --low-memory-unused --strip-debug --strip-producers --strip-dwarf` (down from `2,340,011 B` raw / `714,828 B` gzip before `wasm-opt`; local Mac before alternatives spacing fix: probe `578,880 B`, bindings `697,050 B`). Prior `0.15.0` on Linux CI: probe `1,629,198 B` raw / `577,068 B` gzip `-9`; bindings `2,176,114 B` raw / `692,871 B` gzip `-9`. Prior rune-lore, cross-alphabet links, and Old Frisian, on Linux CI: probe `1,648,328 B` raw / `579,745 B` gzip `-9`; bindings `2,203,158 B` raw / `693,320 B` gzip `-9` after `wasm-opt -O1 --converge` (local Mac: probe `577,378 B`, bindings `691,212 B`). Prior rune-lore before Old Frisian, on Linux CI: probe `1,640,202 B` raw / `579,044 B` gzip `-9`; bindings `2,184,702 B` raw / `688,644 B` gzip `-9`. Prior `0.12.0` with Old Frisian, on Linux: bindings `682,497 B` and probe `572,727 B` gzip `-9`. Prior `0.11.0` with Old English and Old Norse search fixes, on Linux: bindings `679,565 B` and probe `570,389 B` gzip `-9` (bindings after `wasm-opt -O1`). With Gothic: bindings `658,919 B`. Before Gothic: probe `1,537,404 B` raw / `551,277 B` gzip `-9` Linux CI (within `600,000 B` ceiling); bindings `2,076,897 B` raw / `658,404 B` gzip `-9` Linux CI after `wasm-opt -O1` (down from `2,190,829 B` raw / `666,966 B` gzip before `wasm-opt`) |
| Fixture lexicon `.wpk` size (29 entries, 644 forms) | Builder regression guard | `<= 8,388,608 B` (`8 MiB`) | **PASS:** `34,178 B` (`33.4 KiB`) in format 2.0 |
| Full `2026-10-01` Proto-Germanic `.wpk` size (5,760 entries) | `< 5 MB` (`5,000,000 B`) with all forms | Fails if `WURDA_FULL_PGMC_PACK > 5,000,000 B` when supplied locally | **PASS (format 2.0):** `4,703,602 B` (`4.70 MB` decimal / `4.49 MiB`) |
| `Pack::open` (lexicon pack open) | `< 20 ms` (`20,000 us`) | Fixture: `mean <= 5,000 us`, `p95 <= 10,000 us` | **PASS:** `368.71 us` mean on fixture; `1.665 ms` median on full format 2.0 pack |
| CLI start to first output | `< 100 ms` with Proto-Germanic pack | `wurda --version` & `wurda --pack fixture info` `mean/p95 <= 100,000 us` | **PASS:** `3.06 ms` (`--version`), `6.21 ms` (fixture `info`), `14.20 ms` mean / `15.28 ms` p95 (full-pack `info`, `16.7 MB` RSS), `21.13 ms` mean / `37.11 ms` p95 (full-pack `search sword`, `17.5 MB` RSS) |
| `Core::paradigm` | `< 100 us` | `mean <= 200 us`, `p95 <= 300 us` (`2x`/`3x` CI headroom) | **PASS:** `19.85 us` mean (`20.38 us` p95) |
| `Core::analyse` (pack + morphology) | `< 1 ms` (`1,000 us`) | `mean <= 1,000 us`, `p95 <= 1,500 us` | **PASS:** `4.32 us` (pack) / `41.75 us` (morphology) mean |
| `Core::write` (untraced) | `<= 50 us` | `mean <= 150 us`, `p95 <= 250 us` (`3x`/`5x` CI headroom) | **PASS:** `6.77 us` mean (`7.00 us` p95) |
| `Core::write` (traced, 4 alts) | Tracked deviation over `50 us` | `mean <= 300 us`, `p95 <= 500 us` | **PASS (tracked deviation):** `88.65 us` mean (`160.21 us` p95) |
| `Core::read` (8 runes + lexicon, `ᚠᛟᚱᛁᛃᚨᚾᚨ`) | `<= 2 ms` (`2,000 us`) | `mean <= 4,000 us`, `p95 <= 6,000 us` (`2x`/`3x` CI headroom) | **PASS (within CI gate; over 2 ms spec mean):** `2,300.39 us` mean (`3,310.21 us` p95) on fixture |
| `Core::search` & `Core::entry` (synthetic 4,000-entry pack) | `< 10 ms` (`10,000 us`) on mid-range phone | `mean <= 10,000 us`, `p95 <= 10,000 us` (`<= 500/1,000 us` on fixture) | **PASS:** `6.55` to `221.31 us` mean on 4,000 entries (`0.56` to `3.19 ms` cold/warm on full format 2.0 pack) |
| `Core::alliterate` & `Core::rhyme` (full `2026-10-01` pack, 5,760 entries) | `< 50 ms` release scan | Manual release benchmark (`tests/prosody_sdk.rs`, `#[ignore]`) | **PASS (mean); GAP (p95 on `alliterate`):** `alliterate` `43.22 ms` mean (`58.32 ms` p95); `rhyme` `20.31` to `31.71 ms` mean (`23.95` to `45.96 ms` p95) |
| Zipped `WurdaFFI.xcframework.zip` (5 Apple slices, stripped) | Stepped gate (`<= 10,500,000 B` after staticlib LTO) | `<= 10,500,000 B` (`swift.yml`) | **PASS:** `9,621,201 B` local after building `wurda-ffi` with `cargo rustc --lib --crate-type staticlib` (`-44.7%` from `17,402,264 B` CI baseline, `-7,781,063 B`); gate lowered from `17,500,000 B` to `10,500,000 B` |

## 1. Linked `wasm32-unknown-unknown` Size

`benches/wasm-probe` builds a linked `wasm32-unknown-unknown` binary with `default-features = false` (`opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`) calling `Core::open` (with runtime byte slices, no embedded `.wpk`) and exercising every public `Core` operation (`info`, `scripts`, `profiles`, `pairings`, `search`, `entry`, `etymology`, `paradigm`, `analyse`, `write`, `read`, `transliterate`, `alliterate`, `rhyme`) so LTO cannot strip any of the four engines:

```sh
cargo build --manifest-path benches/wasm-probe/Cargo.toml --target-dir target --locked --release --target wasm32-unknown-unknown
```

Measured numbers (Rust `1.100.1`):

- With bindrunes (finds, spans, ZWJ-insensitive input, writing, and the ODbL combination table packed at build time via `build.rs` into a `2,215 B` raw / `1,095 B` gzip columnar binary), on Linux CI: `wurda_wasm_bg.wasm` with `wasm-opt -O1 --converge --low-memory-unused --strip-debug --strip-producers --strip-dwarf` `2,182,149 B` raw / `699,575 B` `gzip -9` (down from `2,340,011 B` raw / `714,828 B` `gzip -9` before `wasm-opt`); probe `1,636,083 B` raw / `580,368 B` `gzip -9` (unoptimized). Local Mac (before the alternatives spacing fix): probe `578,880 B`, bindings `697,050 B`. Optimizations applied before stepping the gate from `695,000 B` to the `700,000 B` ceiling: build-time columnar binary packing (`data/bindrunes.tsv` stays human-readable in git and the published crate), bounds-checked parsing with non-generic `for_each_row`, streaming zero-allocation joiner, `#[inline(never)]` on bindrune helpers, direct JSON output without `serde_derive` overhead in `bindings::bindrunes`, and `--low-memory-unused --strip-debug --strip-producers --strip-dwarf` in `budgets.yml`. The probe gate remains `585,000 B` (ceiling `600,000 B`).
- With rune-lore reader, cross-alphabet links, and Old Frisian, on Linux CI: `wurda_wasm_bg.wasm` with `wasm-opt -O1 --converge` `2,203,158 B` raw / `693,320 B` `gzip -9` (down from `2,357,224 B` raw / `706,251 B` `gzip -9` before `wasm-opt`); probe `1,648,328 B` raw / `579,745 B` `gzip -9` (unoptimized); local Mac: probe `577,378 B`, bindings `691,212 B`. Local `wasm-opt` savings checked first: `--low-memory-unused` saves `944 B`, `--strip-debug --strip-producers --strip-dwarf` saves `54 B`, while `--merge-similar-functions`, `--reorder-functions --reorder-locals`, `--inlining-optimizing`, and `--flatten --rereloop` regress gzip size. Since ~1 KB of `wasm-opt` savings does not safely bring Linux CI (`693,320 B`) under `692,000 B`, the bindings gate rises to the pre-approved `695,000 B` (ceiling `700,000 B` unchanged); the probe gate stays `585,000 B` (ceiling `600,000 B`).
- With rune-lore reader and cross-alphabet links (before Old Frisian), on Linux CI: `wurda_wasm_bg.wasm` with `wasm-opt -O1 --converge` `2,184,702 B` raw / `688,644 B` `gzip -9`; probe `1,640,202 B` raw / `579,044 B` `gzip -9` (unoptimized); `WurdaFFI.xcframework.zip` `10,105,878 B` local. Gates approved at `692,000 B` and `585,000 B`, under the ceilings of `700,000 B` and `600,000 B`.
- With Old Frisian (spelling rules for the futhorc and inflection tables) on top of Old English and the Old Norse search fixes, on Linux: `wurda_wasm_bg.wasm` with `wasm-opt -O1` `2,189,887 B` raw / `682,497 B` `gzip -9`, `+2,932 B`; probe `572,727 B` `gzip -9`. The gates stay at `685,000 B` and `575,000 B`.
- With Old English and the Old Norse search fixes together, on Linux: `wurda_wasm_bg.wasm` with `wasm-opt -O1` `2,179,628 B` raw / `679,565 B` `gzip -9`; probe `1,608,198 B` raw / `570,389 B` `gzip -9`. Each of the two fitted alone. The gates rise to `685,000 B` and `575,000 B`, under the ceilings of `700,000 B` and `600,000 B` that the maintainer decided.
- With Old English (futhorc, noun, adjective and verb tables, compounds, verse rules) on top of Gothic, on Linux: `wurda_wasm_bg.wasm` with `wasm-opt -O1` `2,151,327 B` raw / `671,042 B` `gzip -9`, `+12,123 B` over Gothic; probe `562,368 B` `gzip -9`. Both ways to make the engine smaller that were found before `660,000 B` are in use (the normalisation tables and `wasm-opt`), so the gate rises to `675,000 B`, below the ceiling of `700,000 B`.
- With Old Norse search fixes (five-step English gloss ordering, query-time spelling variants, `SearchMatchKind::HeadwordVariant`) on top of Gothic `0.9.0`, local Apple Silicon: `wurda_wasm_bg.wasm` with `wasm-opt -O1` `2,147,159 B` raw / `667,483 B` `gzip -9` (`+8,635 B` over the `658,848 B` Gothic Linux CI baseline after trimming `BTreeSet` helpers in `wurda-lexicon`). Gate stepped from `660,000 B` to `675,000 B`, under the `685,000 B` limit and the `700,000 B` ceiling.
- With Gothic (alphabet, inflection tables, verses, settings per language) on top of Old Norse `0.8.0`, on Linux: `wurda_wasm_bg.wasm` with `wasm-opt -O1` `658,919 B` `gzip -9`, `+17,199 B` over `641,720 B` and within the `25,000 B` agreed for Gothic. On Linux CI the bindings are `2,110,465 B` raw / `658,848 B` `gzip -9`, and the probe is `1,537,828 B` raw / `547,846 B` `gzip -9` (gate `565,000 B`). `WurdaFFI.xcframework.zip` is `9,719,154 B` on macOS CI (gate `10,500,000 B`). The gate stays `660,000 B`, so the next language has to make room first or ask for a higher gate below the `700,000 B` ceiling.
- With medieval runes and the Old Gutnish companion pack together, on Linux: probe `534,428 B` `gzip -9`, `wurda_wasm_bg.wasm` with `wasm-opt -O1` `641,720 B` `gzip -9`. The copy of `unicode-normalization` without compatibility tables makes room for both under the `660,000 B` gate.
- Medieval runes (`wurda-alphabet` rule pack `2026.12.9`), regional rendering conventions, and period filtering:
  - `wurda-wasm-probe.wasm` (no `wasm-opt`): `1,537,404 B` raw / `551,277 B` `gzip -9` Linux CI (`+4,317 B` gzip over `546,960 B` from medieval rune tables/rules, regional transliteration conventions, and period filtering). Gate stepped from `550,000 B` to `565,000 B`, under the `600,000 B` ceiling documented in [docs/decisions.md](decisions.md).
  - `wurda_wasm_bg.wasm` (with `wasm-opt -O1`): `2,076,897 B` raw / `658,404 B` `gzip -9` Linux CI (down from `2,190,829 B` raw / `666,966 B` `gzip -9` before `wasm-opt`), still under the `660,000 B` gate and `700,000 B` ceiling.
- Pre-medieval-runes headroom pass (`wasm-opt` + XCFramework staticlib LTO):
  - Section breakdown of `wurda_wasm_bg.wasm` before `wasm-opt`: `code` section `1,738,462 B` raw (`492,340 B` `gzip -9`), `data` section `407,712 B` raw (`159,563 B` `gzip -9`). `jsonschema` is a build dependency only and is not linked into wasm.
  - `wasm-opt -Oz` shrinks raw bytes (`2,158,173 B` to `1,914,987 B`) but **regresses `gzip -9` by `+73 KB`** (`658,073 B` to `731,285 B`) because aggressive outlining and instruction reshuffling hurts deflate compression.
  - `wasm-opt -O1` with explicit standard flags (`--enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue`) cuts `wurda_wasm_bg.wasm` from `2,158,165 B` raw / `658,085 B` `gzip -9` to `2,049,424 B` raw / `649,406 B` `gzip -9` (`-8,679 B` gzip), and passes `wasm/tests/smoke.mjs`. The CI gate remains `< 660,000 B` (ceiling `700,000 B`).
  - On `wurda-wasm-probe.wasm`: `1,521,834 B` raw / `546,472 B` `gzip -9` before `wasm-opt`; `1,401,021 B` raw / `532,852 B` `gzip -9` with `-O1` (`531,318 B` with `-Oz`).
  - On Swift (`swift/scripts/build-xcframework.sh`): switching from `cargo build --lib` to `cargo rustc --lib --crate-type staticlib` allows full LTO across the static library and cuts `WurdaFFI.xcframework.zip` from `17,402,264 B` to `9,621,201 B` (`-44.7%`, `-7,781,063 B`).
- With the companion pack (Old Gutnish words beside Old Norse) on Linux: probe `1,455,851 B` raw / `520,795 B` `gzip -9`, bindings `2,084,171 B` raw / `627,835 B` `gzip -9`. The new operations alone brought the bindings to `657,127 B`, above the gate and close to the `660,000 B` mark at which the size is to be reduced first. The builds for the browser and for Swift therefore use a copy of `unicode-normalization` without its compatibility tables, which no engine reads ([vendor/unicode-normalization](../vendor/unicode-normalization/README.md)). With the Viking Age inscriptions reader and the carved spellings from Gotland added, the probe is `527,854 B` and the bindings are `640,375 B` after `gzip -9`. The gates are `550,000 B` and `660,000 B`.
- With Old Norse morphology tables, Format 2.3 `ENTRY_META`/`CROSS_LINKS` reader, on-demand Zoega support, bidirectional cross-links, and Younger Futhark Stage 0 corrections:
  - `wurda-wasm-probe.wasm`: `1,493,837 B` raw / `538,343 B` `gzip -9` Linux CI (stepped from `512,039 B` after merging multi-pack inscriptions v2 and adding compound form analysis, Old Norse search ranking, `runic_text`, and `WriteRequest.slot`). The CI gate is stepped from `530,000 B` to `550,000 B` (under the `600,000 B` ceiling).
  - `wurda_wasm_bg.wasm` (`wasm-bindgen --target web`): `2,014,570 B` raw / `619,266 B` `gzip -9` local Apple Silicon (`2,003,071 B` raw / `619,514 B` `gzip -9` Linux CI; `+22,891 B` local / `+21,691 B` Linux CI from Stage 1 `596,375 B` local / `597,823 B` Linux CI). The CI gate is raised from `599,000 B` to `630,000 B`, below the `660,000 B` optimization threshold and `700,000 B` ceiling set by the maintainer on 24 December 2026 (see [docs/decisions.md](decisions.md)).
- Prior Stage 1 baseline (with Younger Futhark long-branch, short-twig, and staveless rules and shared `key_family` support): probe `1,311,381 B` raw, `479,656 B` `gzip -9`; bindings `1,917,488 B` raw / `596,375 B` `gzip -9` locally (`+8,112 B` gzip from `1,886,201 B` raw / `588,263 B` `gzip -9` in v0.6.0).
- Prior v0.6.0 baseline (with `wurda-lexicon 0.3.0`, `descendants`, and `languageNames`, before Younger Futhark): probe `1,277,332 B` raw / `472,216 B` `gzip -9`; bindings `1,886,201 B` raw / `588,263 B` `gzip -9` locally (`1,886,193 B` raw / `589,840 B` `gzip -9` on Linux CI).
- Prior baseline (with `metre`/`metres` exports, before `wurda-lexicon 0.3.0` and `wurda::descendants`): probe `1,269,679 B` raw / `469,738 B` `gzip -9`; bindings `1,853,586 B` raw / `578,177 B` `gzip -9` locally (`wasm-opt` is not used because `-Oz` and `-O2` cut raw size but increase gzip size to about `640,000 B`).
- Prior format 2.1 baseline (before `Core::compare` and `wurda-prosody` format `2.0`): probe `1,238,848 B` raw, `458,036 B` `gzip -9`; bindings `1,705,061 B` raw / `532,086 B` `gzip -9` locally (up from `1,502,142 B` raw / `475,513 B` locally and `1,501,665 B` raw / `476,783 B` on CI; gate raised from `500,000 B` to `540,000 B` within the approved `550,000 B` ceiling, see [docs/decisions.md](decisions.md)).
- Prior format 2.0 baseline (before the name builder): `1,164,359 B` raw, `433,265 B` `gzip -9` locally (`66,735 B` below the `500,000 B` gate).
- Prior format 1.0 four-engine baseline (with `wurda-prosody`, before `ruzstd`): `1,072,993 B` raw, `401,356 B` `gzip -9` locally.
- Prior three-engine baseline (before `wurda-prosody`): `991,334 B` raw, `374,377 B` `gzip -9` locally (`990,934 B` raw / `374,388 B` `gzip -9` on CI).
- With `Core::open_builtin` (including compiled-in Alphabet and Morphology packs, measured in prior probe testing): `990,848 B` raw, `374,048 B` `gzip -9`.

## 2. Lexicon Pack Size (Format 2.0)

Under pack format 2.0 (compact LEB128 varint records, stride-32 string and etymology node tables, hash-consed shared descendant DAG, and 32 KiB zstd block compression):

- The deterministic 29-entry, 644-form fixture `.wpk` built from `tests/fixture/` measures `34,178 B` (`33.4 KiB`, down from `6,437,336 B` in format 1.0) and is guarded in CI (`tests/budgets.rs` and `examples/budget_bench.rs`) at `<= 8,388,608 B` (`8 MiB`) against builder regressions.
- The full `2026-10-01` Proto-Germanic `.wpk` (`5,760` entries) measures `4,703,602 B` (`4.70 MB` decimal / `4.49 MiB`, down `24.66x` from `115,986,808 B` in format 1.0), passing the `5,000,000 B` (`5 MB`) target. Both `wurda-lexicon-builder` (`MAX_PACK_BYTES = 5_000_000`) and `budget_bench` (when `WURDA_FULL_PGMC_PACK=/path/to/pack.wpk` is supplied) strictly fail if size exceeds `5,000,000 B`.

## 3. Startup and Per-Operation Timings (`budget_bench --release`)

Run locally via:

```sh
cargo build --locked --release --features cli --bin wurda
cargo build --manifest-path benches/wasm-probe/Cargo.toml --target-dir target --locked --release --target wasm32-unknown-unknown
cargo run --locked --release --all-features --example budget_bench -- --require-wasm --require-cli
```

### A. Fixture Pack (`29` entries, `644` forms, `34,178 B`) and CLI Subprocess Measurements (Local Apple Silicon, Release)

| Measurement | Mean (`us`) | p95 (`us`) | Direct Engine Mean (`us`) | CI Gate (`mean / p95 us`) |
| --- | ---: | ---: | ---: | --- |
| `Pack::open` (fixture) | `368.71` | `477.75` | - | `5,000 / 10,000` |
| `Core::open_builtin(verify=true)` | `672.28` | `910.71` | - | `15,000 / 25,000` |
| `Core::open_builtin(verify=false)` | `706.28` | `1,062.75` | - | `6,000 / 10,000` |
| `CLI wurda --version` | `3,058.59` | `4,444.29` | - | `100,000 / 100,000` |
| `CLI wurda --pack fixture info` | `6,207.33` | `7,631.75` | - | `100,000 / 100,000` |
| `Core::paradigm` (`gem-pro/swerda-1`) | `19.85` | `20.38` | `0.62` (`Pack::forms`) | `200 / 300` |
| `Core::analyse` (pack `"swerdamaz"`) | `4.32` | `4.58` | `3.80` (`Pack::by_form`) | `1,000 / 1,500` |
| `Core::analyse` (morphology `"wulfōz"`) | `41.75` | `106.12` | `22.45` (`Morphology::analyse`) | `1,000 / 1,500` |
| `Core::write` (untraced `"hundaz"`) | `6.77` | `7.00` | `6.31` (`Alphabet::write`) | `150 / 250` |
| `Core::write` (traced `"hundaz"`, 4 alts) | `88.65` | `160.21` | `78.07` (`Alphabet::write`) | `300 / 500` |
| `Core::read` (8 runes `"ᚠᛟᚱᛁᛃᚨᚾᚨ"`) | `2,300.39` | `3,310.21` | `284.25` (`Alphabet::read` without lexicon) | `4,000 / 6,000` |
| `Core::search` (fixture gloss `"sword"`) | `32.15` | `50.17` | - | `500 / 1,000` |
| `Core::search` (fixture headword `"swerda"`) | `6.37` | `6.58` | - | `500 / 1,000` |
| `Core::search` (fixture typo `"swerdx"`) | `7.94` | `8.50` | - | `500 / 1,000` |
| `Core::entry` (fixture ID `"gem-pro/swerda-1"`) | `194.01` | `271.62` | - | `500 / 1,000` |
| `Core::entry` (fixture lemma `"hildiz"`) | `125.96` | `200.92` | - | `500 / 1,000` |

### B. Synthetic Scale Pack (`4,000` entries, `16,000` forms, `129,814 B`)

| Measurement | Mean (`us`) | p95 (`us`) | Direct Engine Mean (`us`) | Wrapper Overhead | CI Gate (`mean / p95 us`) |
| --- | ---: | ---: | ---: | ---: | --- |
| `Core::search` (gloss `"sword"`) | `221.31` | `364.29` | `274.67` | `-53.36 us` | `10,000 / 10,000` |
| `Core::search` (headword `"kalbaaab"`) | `6.55` | `25.29` | `3.14` | `+3.41 us` | `10,000 / 10,000` |
| `Core::search` (typo `"swerdx"`) | `175.67` | `251.38` | `196.76` | `-21.09 us` | `10,000 / 10,000` |
| `Core::entry` (ID `"gem-pro/swerda-1"`) | `87.28` | `131.83` | - | - | `10,000 / 10,000` |
| `Core::entry` (lemma `"kalbaaabą"`) | `137.59` | `329.17` | - | - | `10,000 / 10,000` |

### C. Reference Full `2026-10-01` Proto-Germanic Pack (`5,760` entries, `4,703,602 B`, Apple Silicon)

Measured against the format 2.0 `2026-10-01` PGmc pack (`4,703,602 B`, `4.70 MB` decimal / `4.49 MiB`):

- `Pack::open`: `1.665 ms` median (**PASS**, `< 20 ms` target; down from `51` to `57 ms` in format 1.0)
- CLI startup (`wurda --pack full info`, 20 runs): `14.20 ms` mean, `15.28 ms` p95 (`12.60` to `15.76 ms`), peak RSS `16,728,064 B` (`16.7 MB` decimal, **PASS**, `< 100 ms` target; down from `0.17` to `0.57 s` and `237 MB` RSS in format 1.0)
- CLI startup (`wurda --pack full search sword`, 20 runs): `21.13 ms` mean, `37.11 ms` p95 (`15.88` to `46.01 ms`), peak RSS `17,530,880 B` (`17.5 MB` decimal, **PASS**, `< 100 ms` target)
- `Pack::search` / lookups (`real_pack_v2`, cold / warm):
  - `search("sword")`: `3.188 ms` cold / `0.804 ms` warm (**PASS**)
  - `search("swerda")`: `1.896 ms` cold / `0.558 ms` warm (**PASS**)
  - 1-typo `search("swerdx")`: `1.398 ms` cold / `0.701 ms` warm (**PASS**)
  - 2-typo `search("thurasiz")`: `1.752 ms` cold / `0.738 ms` warm (**PASS**)
  - `forms("gem-pro/swerda-1")`: `0.247 ms` cold / `0.001 ms` warm (**PASS**)
  - `by_form(sample)`: `0.952 ms` cold / `0.007 ms` warm (**PASS**)
  - `by_rune_key(sample)`: `1.373 ms` cold / `0.009 ms` warm (**PASS**)
  - `walk_etymology("gem-pro/swerda-1", 4)`: `4.899 ms` cold / `0.042 ms` warm (**PASS**)
  - `walk_etymology("gem-pro/ertho-2", 4)`: `1.771 ms` cold / `0.034 ms` warm (**PASS**)
- Prosody scans (`tests/prosody_sdk.rs`, `#[ignore]`, with same-root filtering enabled by default):
  - `Core::alliterate("harjaz")` (`596` matches): `43.22 ms` mean, `58.32 ms` p95 (`29.29 ms` min; **PASS** on mean, **GAP** on p95 vs `< 50 ms`)
  - `Core::rhyme("harjaz")` (full, `18` matches): `31.71 ms` mean, `45.96 ms` p95 (`20.70 ms` min; **PASS**)
  - `Core::rhyme("harjaz", half: true)` (`6` matches): `20.31 ms` mean, `23.95 ms` p95 (`18.28 ms` min; **PASS**)
  - `Core::rhyme("harjaz", loose: true)` (`243` matches): `21.93 ms` mean, `24.91 ms` p95 (`19.45 ms` min; **PASS**)
