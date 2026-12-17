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

## 2026-12-17: Shared little-endian binary header for Alphabet rule packs and Morphology table packs

- **Question:** Byte order, exact header fields, content version storage, and payload size caps for `WURDARP\0` (`wurda-alphabet`) and `WURDATP\0` (`wurda-morphology`).
- **Options:** Big-endian vs little-endian integers; inferring content version from `Cargo.toml` package version vs an explicit data file (`YYYY.MM.COUNTER`); unbounded vs capped `postcard` payloads.
- **Choice:** Both engines use identical little-endian header layouts: 8-byte magic (`WURDARP\0` / `WURDATP\0`), `format_major: u16` LE (`1`), `format_minor: u16` LE (`0`), `content_version_len: u16` LE (`1..=64`), `content_version` (UTF-8 `YYYY.MM.COUNTER` stored in `data/pack.toml` / `data/manifest.toml`), `payload_sha256: [u8; 32]`, `payload_len: u32` LE, and `postcard`-encoded payload. Uncompressed payload size is capped before decoding (`1 MiB` / `1_048_576` bytes for Alphabet rule packs, matching wasm memory budgets, and `16 MiB` for Morphology), Alphabet `SegmentPattern.any_of` uses flat `FlatSegmentPattern` values capped at `16` items in both schema and runtime integrity checks, and `SegmentPattern.any_of` recursion is removed so crafted packs cannot stack-overflow or exhaust wasm memory during decode or validation.
- **Reason:** Matches `WURDAPK\0` little-endian encoding, decouples data content versions from crate semver bumps, prevents untrusted OOM/stack-overflow crashes on small wasm stacks, and guarantees `Morphology` shares one pack layout with `Alphabet`.
- **Spec section:** Alphabet spec (Rule packs, Limits, Security), Morphology spec (File formats, Security), SF-361, SF-369
- **PR:** https://github.com/andskur/wurda/pull/6 (and https://github.com/andskur/wurda-alphabet/pull/4, https://github.com/andskur/wurda-morphology/pull/4)

## 2026-12-17: Align sha2 on 0.11 across all three engines and record build-dependencies

- **Question:** Which `sha2` major version all three engine crates use, and whether `sha2` (runtime) plus build/authoring crates (`toml`, `postcard`, `sha2`, `unicode-normalization`) are permitted despite not all appearing in each spec's Delivery crate list.
- **Options:** Leave Alphabet on `sha2 = "0.11"` while Morphology/Lexicon use `0.10` (causing duplicate crypto stacks in the SDK) vs standardize all three engines on `sha2 = "0.11"`.
- **Choice:** All three engines (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`) standardize on `sha2 = "0.11"` for runtime SHA-256 verification of packs. Build-time TOML/JSON Schema compilation dependencies (`toml`, `serde_json`, `jsonschema`) remain restricted to `[build-dependencies]` and optional `authoring` features so they never enter runtime app binaries.
- **Reason:** Avoids building two incompatible `sha2`/`digest` versions in `wurda`, keeps runtime verification I/O-free and deterministic, and keeps runtime binaries minimal.
- **Spec section:** High-level architecture (Security), Alphabet spec, Morphology spec (Delivery, Security), Lexicon spec (Security), SF-361, SF-369, SF-377
- **PR:** https://github.com/andskur/wurda/pull/6

## 2026-12-17: Pin jsonschema to 0.18 with all-features checked in cargo-deny

- **Question:** How Alphabet and Morphology validate TOML inputs against Draft 2020-12 JSON Schemas while passing `cargo-deny` license policy.
- **Options:** Allow `MIT-0` (`borrow-or-share` pulled in by `jsonschema >= 0.20`) in `deny.toml` vs pin `jsonschema = { version = "0.18", default-features = false, features = ["draft202012"] }` across both engines and set `all-features = true` in `deny.toml` (scheduled for security review on `2027-06-01`).
- **Choice:** Pin `jsonschema = "0.18"` (`default-features = false`, `draft202012`) in both `wurda-alphabet` and `wurda-morphology` for build-time and `authoring` validation (~120 extra compile-time crates, zero impact on default runtime binaries), and set `all-features = true` in `deny.toml` so CI audits `authoring` dependencies too. Review before `2027-06-01` whether to add `MIT-0` to `deny.toml` and upgrade `jsonschema`.
- **Reason:** Preserves the strict license allowlist cleanly without exceptions in v0.1 while ensuring CI never skips `authoring` dependency checks.
- **Spec section:** Alphabet spec (File formats), Morphology spec (File formats), SF-361, SF-369
- **PR:** https://github.com/andskur/wurda/pull/6

## 2026-12-17: Alphabet Elder Futhark separator IDs and spelling rule status/check schema

- **Question:** Canonical IDs for Elder Futhark word separators (`᛫`, `᛬`, `᛭`), and how phonology/orthography rule schemas encode the Spelling rules table `Status`, `Check`, and `*proposed*` markers.
- **Options:** Keep spec's `attested`/`convention` status enum only (dropping `"attested from about 400"`, `"to confirm"`, and pending check state) vs extend rule models/schemas cleanly and update the Alphabet spec.
- **Choice:**
  1. Name Elder Futhark separators `single-dot` (`᛫`), `double-dot` (`᛬`), and `cross` (`᛭`) in `data/scripts/elder-futhark.toml`.
  2. Extend both phonology and orthography rule schemas and models with required `check` (`"pending"` or `"confirmed"`), `status` (`"attested"`, `"convention"`, or `"to_confirm"`), optional `status_note` (preserving notes such as `"attested from about 400"`), and `proposed` booleans on period ranges and substitution rules. Enforce `status = "to_confirm" => check = "pending"` in schema and runtime validation. Request a matching Alphabet spec Rule engine section update.
- **Reason:** Descriptive kebab-case IDs fit the profile naming scheme, and extending rule metadata ensures zero spelling-rule check or status markers are lost before expert review (`SF-349`).
- **Spec section:** Alphabet spec (Scripts, Rule engine, Spelling rules), SF-349, SF-361
- **PR:** https://github.com/andskur/wurda/pull/6 (and https://github.com/andskur/wurda-alphabet/pull/4)

## 2026-12-17: Morphology junction-rule context grammar, provisional class census mappings, and stem/tag notes

- **Question:** How Morphology encodes junction-rule contexts, Wiktionary extra classes/tags observed in the 2026-10-01 Kaikki extract, and stem differences (`noun.an.n`).
- **Options:** Arbitrary regex strings in `rules.toml` vs a declarative token grammar; adding unspec'd weak verb classes immediately vs keeping only spec classes while logging extra census templates; adding `noun.an.n` `-ō` vs Wiktionary `-ô`.
- **Choice:**
  1. `rules.toml` contexts use a structured token grammar (`#` word boundary, `+` morpheme boundary, `@Class` / `@Class*` / `@Class?` referencing `[classes]`, `[...]` single-scalar character groups excluding combining marks so multi-code-point letters like `į̄` must go through `[classes]`, and string literals) instead of regexes, validated statically in `JunctionRule::validate`. Named classes cite Wiktionary `Appendix:Proto-Germanic` notation and exclude unused classes/letters (`ð`, `ŋ`).
  2. `verb.st.7` models `7a`..`7e` as subclass data inside `verb.st.7`. Extra weak templates found in the 2026-10-01 extract (`gem-conj-wk1-j`: 28 verbs, `gem-conj-wk3-j`: 7 verbs, `gem-conj-wk-nosuff`: 3 verbs) remain documented in `docs/class-census.md` and omitted from `verbs.toml` pending a Morphology spec class-table update.
  3. `noun.an.n` strips `-ô` (backed by Wiktionary `*hertô`, `*augô`), flagged for Morphology spec alignment from `-ō`.
  4. Adjective census mismatch: the 2026-10-01 extract uses `gem-decl-adj` with class tags (plus 27 `an`/`īn`-stem and 3 `n`-stem without template) rather than the Morphology spec table's `gem-decl-adj-a`, `-i`, `-u`, `-n`, and `-in`; logged to request a Morphology spec Classes table update.
  5. `ignored_wiktionary_tags` includes `alternative`, `canonical`, and `error-unrecognized-form` alongside `table-tags`, `inflection-template`, and `class`, backed by the 2026-10-01 census counts.
  6. `ADJ` and `PRON` `slot_order` arrays in `tags.toml` are marked provisional until `SF-371` and `SF-373` settle full comparison/gender/vocative grids against Wiktionary.
- **Reason:** Keeps Morphology deterministic and regex-free ("cannot run code"), avoids inventing unsourced class IDs before spec review, and preserves complete census traceability against `gem-pro-2026-10-01.jsonl`.
- **Spec section:** Morphology spec (Tag set, Classes, Paradigm tables, Junction rules, Timeline), SF-369
- **PR:** https://github.com/andskur/wurda/pull/6 (and https://github.com/andskur/wurda-morphology/pull/4)

## 2026-12-17: Lexicon v1 binary pack layout (WURDAPK\0), safe rkyv/postcard/FST choices, and verification policy

- **Question:** Exact v1 frozen binary format details and untrusted-byte safety policy for `WURDAPK\0` in `wurda-lexicon`.
- **Options:** Unsafe unchecked rkyv access vs safe `bytecheck` access; dynamic section subset vs all 13 sections present in major 1; implicit vs explicit `rkyv` platform features; trusting FST bytes after `fst::Map::new` vs verifying FST checksums plus SDK signature checks.
- **Choice:**
  1. **Section kind IDs (`1..=13`)**: `Meta = 1`, `Strings = 2`, `Entries = 3`, `Forms = 4`, `Postings = 5`, `FstId = 6`, `FstLemma = 7`, `FstForm = 8`, `FstGloss = 9`, `FstRunekey = 10`, `Names = 11`, `Etym = 12`, `Redirects = 13`. All 13 sections are required in format major `1`; unknown section kinds (`> 13`) in newer minor versions are preserved for `Pack::verify` and ignored by readers (section `flags == 0` is enforced for known v1 kinds `1..=13` only, so newer minor unknown sections with flags remain tolerated). Header `flags` and reserved bytes `20..32` must be `0` in major `1` (rejected with `pack_bounds`).
  2. **Indexed-blob sections (`ENTRIES`, `FORMS`, `ETYM`, `STRINGS`)**: `[count: u32 LE][offsets: [u32 LE; count + 1]][concatenated payloads]`, where each entry/form/etymology blob is an independent `rkyv` archive validated via `bytecheck` at `Pack::open` (`O(1)` read access, zero `unsafe`).
  3. **Postings (`POSTINGS`)**: `[count: LEB128 u32]` followed by `count` LEB128 `u32` triples `(entry_idx, secondary, flags)`. In `FST_FORM` and `FST_RUNEKEY`, `secondary` holds the `FormRow` index (`u32::MAX` = `LEMMA_POSTING_SLOT` sentinel for `HitKind::Lemma`) and `flags` stores `FormOrigin`; in `FST_GLOSS`, `secondary` holds the sense index and bit `0` (`1`) marks the first sense.
  4. **Explicit `rkyv` & `META` encodings**: `rkyv = "0.8"` pins `little_endian`, `unaligned`, `pointer_width_32`, and `bytecheck` (no `aligned` feature) so 32-bit `wasm32` and 64-bit hosts produce identical archives; `META` uses `postcard` (`default-features = false`, `use-std`).
  5. **Zero-`unsafe` reader & eager small sections**: Workspace `#![forbid(unsafe_code)]`; `NAMES` and `REDIRECTS` are validated and deserialized once into sorted owned vectors at `Pack::open` instead of re-checking on every `resolve` or `name_elements` call. `rkyv` check errors map to fixed deterministic strings (no heap addresses).
  6. **`FormHit` shape & provenance**: `FormHit` uses `{ entry, form, kind: HitKind }` (`HitKind::Lemma` vs `HitKind::Form { slot, origin }`, requesting a Lexicon spec Rust API update and subject to `SF-382` search refinements) instead of flattening lemma hits onto a synthetic `"lemma"` slot. `DescendantNode` and `EtymologyLink` require `source` and `review` rather than `Option`.
  7. **Untrusted pack FST safety & verification boundary**: `Pack::open` calls `map.as_fst().verify()` on every FST and checks `FST_ID` entry indices. Because a crafted FST with a valid CRC32C checksum can still trigger panics inside `fst` stream traversal, callers MUST verify the release signature and run `Pack::verify_bytes(&[u8])` (which checks section SHA-256 digests without parsing FSTs) BEFORE passing untrusted bytes to `Pack::open`.
- **Reason:** Freezes a deterministic, cross-platform (`wasm32` + 64-bit) little-endian pack format with zero `unsafe`, safe bounds/integrity checks, and explicit documentation before v1 packs ship.
- **Spec section:** Lexicon spec (Pack format, Entry model, Reader, Security, Open points), SF-377
- **PR:** https://github.com/andskur/wurda/pull/6 (and https://github.com/andskur/wurda-lexicon/pull/4)
