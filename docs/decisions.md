# Wurda Decision Log

This log records engineering and linguistic choices made while building Wurda where a specification was silent, marked proposed, or needed a temporary stand-in. Every change to this file goes through a pull request.

Component-specific implementation and data decisions live in each engine repository's own `docs/decisions.md` (`wurda-alphabet/docs/decisions.md`, `wurda-morphology/docs/decisions.md`, and `wurda-lexicon/docs/decisions.md`), using this same entry format. Cross-engine and repository-wide decisions live below.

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

## 2026-12-17: Lexicon v1 binary pack layout and safety decisions live in wurda-lexicon/docs/decisions.md

- **Question:** Where Lexicon-specific `WURDAPK\0` format, entry model provenance, and FST safety boundary decisions are recorded without duplicating across repositories.
- **Options:** Maintain two copies in both `wurda/docs/decisions.md` and `wurda-lexicon/docs/decisions.md` vs keep the single authoritative record in `wurda-lexicon/docs/decisions.md` and cross-reference it here.
- **Choice:** `wurda-lexicon/docs/decisions.md` is the canonical record for Lexicon pack format decisions (section kind IDs `1..=13`, indexed-blob sections, posting encodings, `rkyv` `little_endian`/`unaligned`/`pointer_width_32`, `postcard` `META`, zero `unsafe` reader, `FormHit`/`HitKind`, required descendant/etymology provenance, unknown minor section flag tolerance, and `verify_bytes` + signature trust gate before `Pack::open`). Cross-engine choices (`sha2 = "0.11"`, header endianness alignment, and `jsonschema = "0.18"`) stay here.
- **Reason:** Prevents drift between two logs while preserving one discoverable index from `wurda/docs/decisions.md`.
- **Spec section:** Lexicon spec (Pack format, Entry model, Reader, Security, Open points), SF-377
- **PR:** https://github.com/andskur/wurda/pull/6 (and https://github.com/andskur/wurda-lexicon/pull/4)

## 2026-12-17: SDK sibling path dependencies, pinned CI refs, and spec reconciliations (SF-385)

- **Question:** How `wurda` depends on the three engine crates before crates.io publication, and how small spec ambiguities (`pairings` vs `profiles`, `etymology`, `read` default pairing, `analyse` fallback, and canonical `WurdaError` details) are resolved.
- **Options:** Wait for crates.io publication vs use relative sibling path dependencies with pinned CI commit SHAs; omit `profiles` / `etymology` vs expose both alongside the spec methods.
- **Choice:**
  1. `Cargo.toml` uses relative sibling path dependencies for `wurda-alphabet`, `wurda-morphology`, and `wurda-lexicon` (`[dev-dependencies]` only for `wurda-lexicon-builder` and `serde_json` so default and `wasm32` builds stay minimal), `.github/workflows/ci.yml` pins `wurda-ci` to commit SHA `a597275872ee16d328671014e26817f1cc8e2e0b` and `checkout-siblings` to `origin/main` SHAs (`alphabet-ref`, `morphology-ref`, `lexicon-ref`) until crates.io release (`SF-426`), and `dist-workspace.toml` sets `pr-run-mode = "skip"` so `Release / plan` does not run on PRs before engine crates are published (`SF-352` / `SF-426`).
  2. `Core` exposes both `pairings()` (matching the Rust API table) and `profiles()` (matching `wurda profiles`), adds `open_builtin()` and `etymology(id, max_depth)` for bounded etymology/cognate/descendant walks, passes `ReadRequest.pairing` (`None` included) straight through to `Alphabet::read` so transliteration-only reading remains reachable while `write` defaults `pairing: None`, treats `0` as default (`20`) for `search` and `read` while rejecting values above `100` / `50` with `input_too_long`, and strips optional leading `*` in `analyse` before falling back from `pack` to `analyser` (matching class and lemma in pack) and `guess`.
  3. Re-export `Separator`, `Direction`, and `BasisKind` from `wurda-alphabet`, box `ErrorDetails` and `EntryDetail` inside `WurdaError` and `EntryResponse::Found` for stack size with fixed explicit `null` JSON fields, and track all remaining SF-385 spec deviations on Linear `SF-426`.
- **Reason:** Keeps local and CI builds deterministic without unpublished crates, satisfies every operation and error code in `docs/spec.md`, and preserves a clean `wasm32-unknown-unknown` build.
- **Spec section:** SDK spec (Core, Operations, Labels, Errors, Limits, Interfaces), SF-385, SF-426
- **PR:** https://github.com/andskur/wurda/pull/8

## 2026-12-18: CLI exit-code mapping, JSON error details, and real-pack startup budget (SF-386)

- **Question:** How `wurda` CLI maps every `ErrorCode` variant to exit codes, reports structured candidate IDs on ambiguous `forms`, handles unverified `.minisig` signatures before `SF-353`, and performs against the proposed 100 ms startup budget on the full Proto-Germanic pack.
- **Options:** Wildcard catch-all exit mapping vs exhaustive `ErrorCode` mapping; ignoring `.minisig` when no key is built in vs refusing with exit code `6`; hiding candidate IDs in message prose vs adding `ErrorDetails.candidates`.
- **Choice:**
  1. Map `ErrorCode` exhaustively in the CLI: `3` (input errors: `invalid_input`, `input_too_long`, `not_found`, `retired`, `unknown_language`, `unknown_pairing`, `unknown_script`, `unmapped_input`, `unmapped_sound`, `unknown_character`, `lemma_class_mismatch`, `missing_stems`), `6` (trust/hash errors: `signature`, `manifest`, `incompatible`, and `pack` when `pack_code == "pack_hash"`), and `4` (data/pack errors: `pack` non-hash, `rule_pack`, `table_pack`, `duplicate_language`, `not_available`, plus missing/unreadable `--pack` or `--data`).
  2. Add `ErrorDetails.candidates: Option<Vec<String>>` (serialized as `null` when absent) so `wurda forms` on an ambiguous lemma returns structured candidate IDs in `--json` error envelopes.
  3. Until `SF-353` commits the built-in release public key, unsigned data-directory packs (no `.minisig`) load with a stderr warning (even with `--json`; suppressed only by `-q`), while any `.minisig` present without a built-in key refuses with exit code `6`.
  4. On the uncompacted `115.9 MB` preview pack (`SF-381`), measured CLI startup latency is `0.17` to `0.57 s` with `237 MB` peak RSS (exceeding the proposed `100 ms` budget because `fs::read` + `Arc::from` copies under `#![forbid(unsafe_code)]` and `Pack::verify_bytes` hashes the `115.9 MB` pack); tracked on `SF-426` and `SF-381`.
- **Reason:** Guarantees deterministic exit codes, safe signature failure semantics, pure JSON stdout alongside stderr warnings, and explicit tracking of pack-size startup impact.
- **Spec section:** SDK spec (CLI, Human output, JSON output, Exit codes, Security), SF-386, SF-426, SF-381
- **PR:** https://github.com/andskur/wurda/pull/9

## 2026-12-18: Packless addition, runic output formatting, and CLI bounds (SF-387)

- **Question:** How `wurda` CLI handles missing packs when running runic/metadata commands, transliteration-only reading, and differences between engine outputs and `docs/spec.md` examples.
- **Options:** Require a pack everywhere vs add packless fallback for commands that need only built-in rules; print raw engine trace/toggle/basis strings vs format concise CLI summaries.
- **Choice:**
  1. **Packless addition (not in Notion spec):** When `--pack`, `--data`, and `WURDA_DATA` are all unset and the default platform data directory fails `read_dir` with `io::ErrorKind::NotFound` or holds zero `.wpk` files, `scripts`, `profiles`, `info`, `translit`, non-ID `write`, and `read --pairing none` open built-in rules with zero packs. Any other directory failure (such as `NotADirectory` or `PermissionDenied`) or broken/empty explicit `--pack`, `--data`, or `WURDA_DATA` still fails with exit code `4`, and `.minisig` verification still fails with exit code `6` when present.
  2. **`write` output:** Omit catch-all `*.letters` trace steps (the final letters line shows all output glyphs) and format rule steps using `before`, `after`, `span`, and note (`n before d is not written`). Format rule toggles with human text and `(rule_id)` (`with the nasal written (eld.nasal-stop-written)`), and derive a concise `Basis:` summary from pairing, basis kind, script name, and period instead of printing the full multi-sentence `basis.toml` paragraph.
  3. **`read` output and `--pairing none`:** Default `read` to `<lang>`'s pairing (`gem-pro.elder-futhark` or first pack pairing when `--lang` is omitted), and accept `--pairing none` for transliteration-only reading. When at least one `RuneKey` or `Known` hit exists, hide `Unknown` expansion candidates unless `--all` is passed (while `--json` always returns all SDK candidates), and resolve morphological slots for lemma `RuneKey` hits via `Core::paradigm` (falling back to gloss/lemma when no form matches).
  4. **Bounds, `--lang`, and `-q`:** Enforce `0..=16` on `write --alternatives` and `0..=50` on `read --max` in `clap` (exit `2`), validate `--lang` across `write`, `read`, and `translit` (`unknown_language` -> exit `3`), suppress stderr warnings plus `write` `Basis:`/`Warning:` and `read` hidden/truncation notes under `-q` (tracked on `SF-426`).
- **Reason:** Keeps `write`, `read`, `scripts`, and `profiles` usable without a downloaded pack while preserving strict exit-4/exit-6 diagnostics, readable terminal output, and full JSON fidelity.
- **Spec section:** SDK spec (CLI, Human output, Write/Read flows), SF-387, SF-426
- **PR:** https://github.com/andskur/wurda/pull/10

## 2026-12-18: Authoring CLI additions, output isolation, install replacement, and error codes (SF-388 Part 1)

- **Question:** How `wurda` authoring commands (`data extract`, `data install`, `build lexicon`, `validate`, `diff`) handle defaults, output locations, same-language pack upgrades, `.minisig` files, single-argument `validate`, and error codes.
- **Options:** Mutate input repo `ids/<lang>.tsv` vs write updated ID maps under `--out`; leave older same-language `.wpk` files in the data dir vs replace them atomically; reuse `invalid_input` vs add explicit build/validation/hash `ErrorCode` variants.
- **Choice:**
  1. **`build lexicon` additions & `--out/ids/` isolation:** Add optional `--extract`, `--data-version` (defaulting to `<dump_date>-1`), `--build-date` (defaulting to `source.extracted`), and `--prev-pack` alongside `--config`, `--release`/`--preview`, and `--out`. Write `SHA256SUMS` for produced artifacts, and on clean `--release` write the updated ID map to `<out>/ids/<lang>.tsv` without mutating the input repository.
  2. **`data install` overwrite & `.minisig` handling:** Write already-verified pack bytes directly via atomic temp-file rename, copy a verified `.minisig` alongside `<dest>.minisig` (or remove any stale `.minisig` when unsigned), and remove older `.wpk`/`.minisig` files sharing any language with the newly installed pack so `wurda` never hits `duplicate_language`. Until `SF-353` embeds the production release public key, removing `.minisig` still allows unsigned install with a stderr warning (`installed without .minisig`), tracked on `SF-426` for release hardening.
  3. **`validate` positional & cross-references:** Accept either `validate [scope] [PATH]` or a lone `validate <PATH>` (defaulting scope to `all`), failing unknown scope with two args as exit `2`. Validate cross-references on `curated`/`all` (`reviewers.yaml`, `sources/works.yaml`, `ids/<lang>.tsv`, and Morphology class/slot checks) without requiring the raw extract.
  4. **Command strings & error mapping:** Emit full subcommand names (`"data extract"`, `"data install"`, `"build lexicon"`, `"validate"`, `"diff"`) in `--json` envelopes, unpack full descendant trees (`descendants_tree_bounded(usize::MAX)`) in `diff`, and add `ErrorCode::PackHash` (`exit 6` for extract/pack hash mismatches), `ErrorCode::BuildFailed` (`exit 5`), and `ErrorCode::ValidationFailed` (`exit 5`), while missing files return path-specific exit `4` messages. Tracked on `SF-426`.
- **Reason:** Keeps the input data repository read-only during builds, keeps data-directory upgrades atomic, guarantees complete `diff` comparisons on entries with `> 256` descendants, and separates missing files, hash failures, and build/validation failures cleanly.
- **Spec section:** SDK spec (CLI, Authoring commands, Exit codes, Security), SF-388, SF-426

## 2026-12-18: Signing and verification CLI conventions (SF-388 Part 2)

- **Question:** Exact guards, passphrase prompt policy, zeroization limits, feature gating, target detection, and pre-sign verification for `wurda sign` and `wurda verify`.
- **Options:** Put `minisign` under `cli` vs `authoring`; reject piped stdin passphrases vs allow non-TTY stdin for scripted tests (open policy question); skip `.minisig` check vs add `--unsigned` and `--require-packs`.
- **Choice:**
  1. **Feature gating:** Gate `minisign = "=0.8.0"`, `rpassword = "=7.5.5"`, and `zeroize = "=1.9.2"` (alongside `wurda sign` / `wurda verify`) under `authoring` rather than `cli`, keeping `cli` user installations free of signing dependencies (while end-user verification inside `wurda` uses `wurda-lexicon`'s pure-Rust `minisign-verify` support).
  2. **`wurda sign` preconditions & prompt:** Refuse before opening `--key` when `CI` is set and non-empty, when any ancestor of `--key` (both syntactically normalized and canonicalized) has a `.git` file/dir or bare repo layout (`HEAD`/`objects`/`refs`, failing closed on metadata errors), or when canonicalized `--key` matches any target `<FILE>` or `<FILE>.minisig` destination (`exit 6`). Reject non-UTF-8 or control-character target filenames (`exit 3`), emit `timestamp:<unix_secs>\tfile:<name>` trusted comments, and write `<FILE>.minisig` via `create_new(true)` + `sync_all()` + `rename`.
  3. **Passphrase handling & zeroization:** Wrap caller passphrase buffers in `zeroize::Zeroizing<String>` (never `Debug`-formatting `minisign::SecretKey`). Note that `minisign 0.8.0`'s `SecretKey::from_file` takes an owned `Option<String>`, `SecretKey` itself lacks `ZeroizeOnDrop`, and `SecretKey`'s `Debug` impl prints raw secret key bytes. On TTY, `rpassword::prompt_password("Key passphrase: ")` reads `/dev/tty` without echoing; reading a single trimmed line from piped stdin when non-TTY is kept for deterministic CLI testing and remains an open policy question on `SF-426` for maintainer sign-off before v0.1.
  4. **`wurda verify` flags, caps, and outputs:** Enforce the 8 KiB (`MAX_SIGNATURE_BYTES`) limit via metadata size check before reading `.minisig`, fall back to `BUILTIN_RELEASE_PUBKEY` (`exit 6` when absent unless `--unsigned`), classify `.json` files as manifests only when named `manifest.json` or parseable as `ReleaseManifest` (so `report.json` verifies as `file`), report `verified_packs` and `skipped_packs`, support `--unsigned` for pre-sign structure/SHA-256 verification, and fail `exit 6` under `--require-packs` when any manifest pack is absent on disk. Tracked on `SF-426`.
- **Reason:** Keeps key material isolated from CI, git repositories, and self-overwrite; avoids trusting arbitrary JSON as manifests; enables pre-sign release validation; and keeps non-authoring binaries minimal.
- **Spec section:** SDK spec (CLI, Security, Exit codes), docs/signing.md, SF-388, SF-426

## 2026-12-18: JSON Schema, deterministic fixture subset, and conformance vector suites (SF-389)

- **Question:** How `wurda` validates all CLI JSON envelopes, stores the conformance fixture subset without raw release dumps, structures `wurda vectors generate` / `check` suites, and gates conformance in CI.
- **Options:** Store prebuilt binary `.wpk` in git vs store plain UTF-8 verbatim subset files built deterministically in tests; split schemas per command vs publish one canonical Draft 2020-12 envelope schema covering all 19 commands.
- **Choice:**
  1. **Single CLI JSON envelope schema (`schemas/cli/envelope.schema.json`):** Hand-author one strict JSON Schema Draft 2020-12 document (`additionalProperties: false` across `ErrorDetails` and all 19 command results with typed item schemas) rather than pulling `schemars` into library dependencies, keeping `--no-default-features` free of schema-generation crates and guarding against schema drift via negative tests and live validation across all 19 commands in `tests/conformance_vectors.rs`.
  2. **Deterministic text fixture subset (`tests/fixture/`):** Store 29 verbatim entries from the pinned `2026-10-01` Wiktextract extract in `tests/fixture/gem-pro-subset.jsonl`, their verbatim permanent IDs in `tests/fixture/ids/gem-pro.tsv`, `config/build.toml` (recording `extract_content_sha256`, placeholder `extract_sha256`, and `fail_on_unexplained_form_differences = false`), `LICENSE` (CC BY-SA 4.0), and `ATTRIBUTION.md`, with `.gitattributes` (`-text`) preserving LF line endings. Tests zstd-compress the subset in a temporary directory and build the fixture `.wpk` deterministically (`--build-date 2026-10-30`).
  3. **Conformance vector suites & real CLI dispatch (`tests/vectors/`, `src/cli/vectors.rs`):** Store four tool-generated suites (`alphabet`, `morphology`, `sdk`, `cli`, 55 cases total) with complete un-abbreviated responses (`Paradigm` including `PrincipalParts` stems and `Override`, `Analysis` including `undone_rules`, `ClassInfo`). `cli` vectors use `"cli.run"` to spawn the real `wurda` binary (`clap` parsing, relative deterministic staging workspace, validated safe `argv` without absolute roots or `..` traversal, `SOURCE_DATE_EPOCH` deterministic timestamp for `sign`/`verify` parity, forward-slash normalized JSON paths, `exit_code` with `-1` signal sentinel, and stdout JSON `envelope`) across all 19 CLI commands and error paths. `wurda vectors check <DIR> [--cases <CASES>]` defaults `--cases` to `<DIR>/cases` when present, rejects missing cases coverage, requires staged `fixture`/`signed_vec` inputs explicitly without silent skips, and compares serialized bytes byte-for-byte (exiting `5` on drift or cases mismatch).
  4. **CI enforcement:** Configure `.github/workflows/ci.yml` (reusable workflow pinned at `a597275872ee16d328671014e26817f1cc8e2e0b`) with `conformance-command: "cargo test --test conformance_vectors --all-features"` so `ci / Conformance Vectors` enforces byte-for-byte vector parity, JSON Schema validation across all 19 commands, and cross-engine ID alignment on `ubuntu-latest` CI for every PR and push to `main` (cross-platform bindings coverage is queued for `SF-412`). Tracked on `SF-426`.
- **Reason:** Keeps the repository pure text, guarantees byte-level SDK/CLI JSON stability for future MS3 language bindings, and catches schema or serialization drift automatically in CI.
- **Spec section:** SDK spec (JSON output, Conformance vectors, Repository, Testing and acceptance), SF-389, SF-426

---

### `SF-390`: mdBook documentation layout, scope, and external links

- **mdBook source under `docs/book/`:** Chose `mdBook` (`docs/book/book.toml` + `docs/book/src/SUMMARY.md`) matching `docs/architecture.md` (`mdBook (*proposed*)`). The initial book covers `wurda` SDK, CLI, installation, architecture links, and attributions/licences, validated by `tests/docs_examples.rs`. Aggregating sibling repositories' `docs/` directories into one site and automated docs-site publishing remain follow-up work pending Andrew's confirmation (`SF-347` / `SF-390` / `SF-426`).
- **External links inside `docs/book/src/`:** Files outside `docs/book/src/` (such as `LICENSE`, `docs/spec.md`, `docs/signing.md`, `tests/fixture/ATTRIBUTION.md`, and `schemas/cli/envelope.schema.json`) are linked via GitHub `blob/main` URLs rather than `../../` paths so links do not break when `mdBook` copies only `docs/book/src/`.
- **Spec section:** Docs site, CLI guide, SF-390, SF-426

---

### `SF-391`: Size and speed budgets enforced in CI

- **Decimal vs binary budget units:** Enforce decimal units matching the architecture/spec (`500 KB = 500,000 B` for linked gzipped wasm32, `5 MB = 5,000,000 B` for the proposed full Proto-Germanic pack target) alongside a binary `8 MiB` (`8,388,608 B`) regression cap for the 29-entry deterministic fixture pack.
- **Fixture pack gate + `WURDA_FULL_PGMC_PACK` enforcement:** Because the full `2026-10-01` Proto-Germanic `.wpk` (`115,443,224 B` / `115.4 MB`) is not checked into git and exceeds `5 MB` under pack format v1 (due to repeated inline `Etym` / descendant trees, tracked on `SF-381` / `SF-426`), `budgets.yml` gates the deterministic 29-entry fixture `.wpk` (`6,437,336 B`) at `<= 8 MiB` against builder regressions. When `WURDA_FULL_PGMC_PACK` is passed locally, `budget_bench` strictly fails (`exit 1`) if size `> 5,000,000 B`.
- **Per-operation latency gates and CI headroom:** Enforce per-operation budgets (`Core::paradigm <= 200/300 us` vs `100 us` spec, `Core::analyse <= 1,000/1,500 us` vs `1 ms` spec, untraced `Core::write <= 150/250 us` vs `50 us` spec, traced `Core::write <= 300/500 us`, 8-rune `Core::read <= 4,000/6,000 us` vs `2 ms` spec, `Pack::open <= 5,000/10,000 us` vs `20 ms` spec on fixture, `CLI --version` & `--pack fixture info <= 100 ms`, and 4,000-entry synthetic scale pack `Core::search`/`Core::entry <= 10 ms`) using explicit `2x` to `3x` headroom on sub-millisecond operations for shared CI runner variance.
- **Recorded full-pack and traced-write deviations:**
  - Traced `Core::write` (`trace: true, max_alternatives: 4`) measures `~80` to `98 us` mean vs the Alphabet `50 us` write target, so `50 us` applies to untraced `write` (`~6.5 us`) while traced `write` carries its own regression gate.
  - On the full `115.4 MB` Proto-Germanic pack (`SF-381` / `SF-386`, Apple Silicon reference), `Pack::open` measures `51` to `57 ms` (vs `20 ms` target), `Core::open_builtin` measures `106 ms` verified / `44 ms` unverified, and CLI startup measures `0.17` to `0.57 s` (`237 MB` RSS vs `100 ms` target); tracked on `SF-426` alongside pack format v2.
- **Synthetic multi-thousand-entry search gate:** `budget_bench` builds a deterministic `4,000`-entry (`16,000`-form) synthetic pack without `Etym` trees so CI catches FST/gloss/typo search and `Core::entry` scaling regressions under `< 10 ms`.
- **Spec section:** Architecture non-functional budgets, Alphabet & Morphology performance budgets, SF-391, SF-426

---

### `SF-392`: Cross-repository decision index and v0.1 release-readiness audit

- **Release automation audit:** Confirmed `release-plz.toml` (`publish = false`, `git_tag_enable = false`, `git_release_enable = false`), `.github/workflows/release-pr.yml` (`workflow_dispatch`, invoking `wurda-ci/rust-release.yml@main` with `GITHUB_TOKEN` only), and `dist-workspace.toml` + `.github/workflows/release.yml` (`cargo-dist` `0.34.0`, `pr-run-mode = "skip"`, `publish-jobs = []`, 5 target platforms, shell + PowerShell installers). Verified `dist plan` runs cleanly locally without touching remotes or creating tags.
- **Pre-tag blockers logged in [docs/release-checklist.md](release-checklist.md):**
  1. `BUILTIN_RELEASE_PUBKEY` in `src/cli/loader.rs` (`None` until `SF-353`).
  2. Expert sign-off and signing of `wurda-lexicon-data` `v2026.10.01-1-draft` (`487160464`, `SF-384`).
  3. Publishing `wurda-alphabet`, `wurda-morphology`, and `wurda-lexicon` to `crates.io` (`SF-352`) and switching `wurda/Cargo.toml` off sibling `path` dependencies before pushing `v0.1.0` (so `release.yml`'s single-repo checkout compiles cleanly).
- **Cross-repository decision index (siblings untouched on `main`):**
  - **`wurda-alphabet/docs/decisions.md`:** `ipa-handbook-1999` feature backing, shared `e`/`ɛ` heights, required letter-level sources & deferred handbook fields (`SF-362`), strict vs lenient transliteration & NFC span preservation (`SF-363`), Wiktionary normalisation & affix edge-hyphen stripping (`SF-364`), `Merge` rule action & `TraceStep` semantics (`SF-365`), `replaces` pairing & `[direction]` metadata (`SF-366`), and `RuneKey`, `Reading` ranking tiers, `50,000`-node / `250`-write-check bounds & translit-only mode (`SF-367`).
  - **`wurda-morphology/docs/decisions.md`:** Omitted `wa`/`nd` noun stems, `noun.i-jo.f`, `noun.jo.f`, `noun.a`/`ja` variants, `noun.root`/`noun.root.s` split, `+`-anchored junction rules (`SF-370`), `ADJ` 62-slot order (`SF-371`), `VERB` 51-slot order & principal parts (`SF-372`), `pron.full` 50-slot order & `PGD` reconciliation (`SF-373`), `gem.raise-e` replace mode (`SF-374`), analyser ranking (`SF-375`), Wiktionary comparison oracle (`SF-376`), and conformance vector pinning (`SF-389`).
  - **`wurda-lexicon/docs/decisions.md`:** `13` v1 section IDs, offset-indexed `rkyv` blobs (`little_endian`, `unaligned`, `pointer_width_32`) & `postcard` `META`, LEB128 varint postings, zero-`unsafe` reader split (`Pack::open` vs `verify_bytes` / `verify`), `sha2 = "0.11"`, `Fact<T>` & pre-order `descendants` (`SF-377`), `zstd` extract verification (`SF-378`), `import_jsonl` rules & TSV ID map schema (`SF-379`), curated YAML rules (`SF-380`), `Ed25519` `minisign-verify` manifests (`SF-383`), builder integration (`SF-381`), reader search FST API (`SF-382`), and conformance vectors (`SF-389`).
  - **`wurda-lexicon-data/docs/decisions.md`:** `193` flat curated YAML files with `imported` review status (`SF-370`..`SF-373`, `SF-376`), `sources/works.yaml` & `ProtoGermanicDictionary` `MIT` / `SF-356` notes, and `SF-384` `v2026.10.01-1-draft` bundle config & checksums (`487160464`).
- **Spec section:** Release flow, Delivery, Supply chain, SF-392, SF-426
