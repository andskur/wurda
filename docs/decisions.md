# Wurda Decision Log

This log records engineering and linguistic choices made while building Wurda where a specification was silent, marked proposed, or needed a temporary stand-in. Every change to this file goes through a pull request.

Component-specific implementation and data decisions live in each engine repository's own `docs/decisions.md` (`wurda-alphabet/docs/decisions.md`, `wurda-morphology/docs/decisions.md`, `wurda-lexicon/docs/decisions.md`, and `wurda-prosody/docs/decisions.md`), using this same entry format. Cross-engine and repository-wide decisions live below.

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
- **Spec section:** High-level architecture (Security)
- **PR:** https://github.com/andskur/wurda/pull/3

## 2026-12-17: Run release-pr only via workflow_dispatch and trigger release PR checks manually

- **Question:** How `release-plz` is triggered and how its PRs run CI checks without storing `CARGO_REGISTRY_TOKEN`, adding a personal access token, or enabling `can_approve_pull_request_reviews` in repository settings.
- **Options:** Trigger `release-pr` on every push to `main` (which fails while `can_approve_pull_request_reviews: false`, and enabling it lets GitHub Actions approve PRs) and store tokens in secrets vs run `release-pr` on `workflow_dispatch` only with `github.token` and run `ci.yml` via `workflow_dispatch` (or an empty commit) on the release branch.
- **Choice:** Reusable `wurda-ci` `rust-release.yml` runs `release-plz release-pr` only using `github.token` (no crates.io token, no tag/publish jobs); callers trigger `release.yml` / `release-pr.yml` on `workflow_dispatch` only and enable `workflow_dispatch` on `ci.yml`, while the maintainer pushes tags and runs `cargo publish` locally and decides later whether to enable Actions PR creation.
- **Reason:** Keeps CI free of publish tokens, avoids red runs on `main` pushes while preserving repo security defaults (`can_approve_pull_request_reviews: false`), and keeps release PRs verifiable before review.
- **Spec section:** High-level architecture (Delivery, Security), SDK spec (Delivery), Lexicon spec (Delivery)
- **PR:** https://github.com/andskur/wurda/pull/5

## 2026-12-17: Shared little-endian binary header for Alphabet rule packs and Morphology table packs

- **Question:** Byte order, exact header fields, content version storage, and payload size caps for `WURDARP\0` (`wurda-alphabet`) and `WURDATP\0` (`wurda-morphology`).
- **Options:** Big-endian vs little-endian integers; inferring content version from `Cargo.toml` package version vs an explicit data file (`YYYY.MM.COUNTER`); unbounded vs capped `postcard` payloads.
- **Choice:** Both engines use identical little-endian header layouts: 8-byte magic (`WURDARP\0` / `WURDATP\0`), `format_major: u16` LE (`1`), `format_minor: u16` LE (`0`), `content_version_len: u16` LE (`1..=64`), `content_version` (UTF-8 `YYYY.MM.COUNTER` stored in `data/pack.toml` / `data/manifest.toml`), `payload_sha256: [u8; 32]`, `payload_len: u32` LE, and `postcard`-encoded payload. Uncompressed payload size is capped before decoding (`1 MiB` / `1_048_576` bytes for Alphabet rule packs, matching wasm memory budgets, and `16 MiB` for Morphology), Alphabet `SegmentPattern.any_of` uses flat `FlatSegmentPattern` values capped at `16` items in both schema and runtime integrity checks, and `SegmentPattern.any_of` recursion is removed so crafted packs cannot stack-overflow or exhaust wasm memory during decode or validation.
- **Reason:** Matches `WURDAPK\0` little-endian encoding, decouples data content versions from crate semver bumps, prevents untrusted OOM/stack-overflow crashes on small wasm stacks, and guarantees `Morphology` shares one pack layout with `Alphabet`.
- **Spec section:** Alphabet spec (Rule packs, Limits, Security), Morphology spec (File formats, Security)
- **PR:** https://github.com/andskur/wurda/pull/6 (and https://github.com/andskur/wurda-alphabet/pull/4, https://github.com/andskur/wurda-morphology/pull/4)

## 2026-12-17: Align sha2 on 0.11 across all three engines and record build-dependencies

- **Question:** Which `sha2` major version all three engine crates use, and whether `sha2` (runtime) plus build/authoring crates (`toml`, `postcard`, `sha2`, `unicode-normalization`) are permitted despite not all appearing in each spec's Delivery crate list.
- **Options:** Leave Alphabet on `sha2 = "0.11"` while Morphology/Lexicon use `0.10` (causing duplicate crypto stacks in the SDK) vs standardize all three engines on `sha2 = "0.11"`.
- **Choice:** All three engines (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`) standardize on `sha2 = "0.11"` for runtime SHA-256 verification of packs. Build-time TOML/JSON Schema compilation dependencies (`toml`, `serde_json`, `jsonschema`) remain restricted to `[build-dependencies]` and optional `authoring` features so they never enter runtime app binaries.
- **Reason:** Avoids building two incompatible `sha2`/`digest` versions in `wurda`, keeps runtime verification I/O-free and deterministic, and keeps runtime binaries minimal.
- **Spec section:** High-level architecture (Security), Alphabet spec, Morphology spec (Delivery, Security), Lexicon spec (Security)
- **PR:** https://github.com/andskur/wurda/pull/6

## 2026-12-17: Pin jsonschema to 0.18 with all-features checked in cargo-deny

- **Question:** How Alphabet and Morphology validate TOML inputs against Draft 2020-12 JSON Schemas while passing `cargo-deny` license policy.
- **Options:** Allow `MIT-0` (`borrow-or-share` pulled in by `jsonschema >= 0.20`) in `deny.toml` vs pin `jsonschema = { version = "0.18", default-features = false, features = ["draft202012"] }` across both engines and set `all-features = true` in `deny.toml` (scheduled for security review on `2027-06-01`).
- **Choice:** Pin `jsonschema = "0.18"` (`default-features = false`, `draft202012`) in both `wurda-alphabet` and `wurda-morphology` for build-time and `authoring` validation (~120 extra compile-time crates, zero impact on default runtime binaries), and set `all-features = true` in `deny.toml` so CI audits `authoring` dependencies too. Review before `2027-06-01` whether to add `MIT-0` to `deny.toml` and upgrade `jsonschema`.
- **Reason:** Preserves the strict license allowlist cleanly without exceptions in v0.1 while ensuring CI never skips `authoring` dependency checks.
- **Spec section:** Alphabet spec (File formats), Morphology spec (File formats)
- **PR:** https://github.com/andskur/wurda/pull/6

## 2026-12-17: Alphabet Elder Futhark separator IDs and spelling rule status/check schema

- **Question:** Canonical IDs for Elder Futhark word separators (`᛫`, `᛬`, `᛭`), and how phonology/orthography rule schemas encode the Spelling rules table `Status`, `Check`, and `*proposed*` markers.
- **Options:** Keep spec's `attested`/`convention` status enum only (dropping `"attested from about 400"`, `"to confirm"`, and pending check state) vs extend rule models/schemas cleanly and update the Alphabet spec.
- **Choice:**
  1. Name Elder Futhark separators `single-dot` (`᛫`), `double-dot` (`᛬`), and `cross` (`᛭`) in `data/scripts/elder-futhark.toml`.
  2. Extend both phonology and orthography rule schemas and models with required `check` (`"pending"` or `"confirmed"`), `status` (`"attested"`, `"convention"`, or `"to_confirm"`), optional `status_note` (preserving notes such as `"attested from about 400"`), and `proposed` booleans on period ranges and substitution rules. Enforce `status = "to_confirm" => check = "pending"` in schema and runtime validation. Request a matching Alphabet spec Rule engine section update.
- **Reason:** Descriptive kebab-case IDs fit the profile naming scheme, and extending rule metadata ensures zero spelling-rule check or status markers are lost before expert review.
- **Spec section:** Alphabet spec (Scripts, Rule engine, Spelling rules)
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
  6. `ADJ` and `PRON` `slot_order` arrays in `tags.toml` are marked provisional until full comparison/gender/vocative grids are settled against Wiktionary.
- **Reason:** Keeps Morphology deterministic and regex-free ("cannot run code"), avoids inventing unsourced class IDs before spec review, and preserves complete census traceability against `gem-pro-2026-10-01.jsonl`.
- **Spec section:** Morphology spec (Tag set, Classes, Paradigm tables, Junction rules, Timeline)
- **PR:** https://github.com/andskur/wurda/pull/6 (and https://github.com/andskur/wurda-morphology/pull/4)

## 2026-12-17: Lexicon v1 binary pack layout and safety decisions live in wurda-lexicon/docs/decisions.md

- **Question:** Where Lexicon-specific `WURDAPK\0` format, entry model provenance, and FST safety boundary decisions are recorded without duplicating across repositories.
- **Options:** Maintain two copies in both `wurda/docs/decisions.md` and `wurda-lexicon/docs/decisions.md` vs keep the single authoritative record in `wurda-lexicon/docs/decisions.md` and cross-reference it here.
- **Choice:** `wurda-lexicon/docs/decisions.md` is the canonical record for Lexicon pack format decisions (section kind IDs `1..=13`, indexed-blob sections, posting encodings, `rkyv` `little_endian`/`unaligned`/`pointer_width_32`, `postcard` `META`, zero `unsafe` reader, `FormHit`/`HitKind`, required descendant/etymology provenance, unknown minor section flag tolerance, and `verify_bytes` + signature trust gate before `Pack::open`). Cross-engine choices (`sha2 = "0.11"`, header endianness alignment, and `jsonschema = "0.18"`) stay here.
- **Reason:** Prevents drift between two logs while preserving one discoverable index from `wurda/docs/decisions.md`.
- **Spec section:** Lexicon spec (Pack format, Entry model, Reader, Security, Open points)
- **PR:** https://github.com/andskur/wurda/pull/6 (and https://github.com/andskur/wurda-lexicon/pull/4)

## 2026-12-17: SDK sibling path dependencies, pinned CI refs, and spec reconciliations

- **Question:** How `wurda` depends on the three engine crates before crates.io publication, and how small spec ambiguities (`pairings` vs `profiles`, `etymology`, `read` default pairing, `analyse` fallback, and canonical `WurdaError` details) are resolved.
- **Options:** Wait for crates.io publication vs use relative sibling path dependencies with pinned CI commit SHAs; omit `profiles` / `etymology` vs expose both alongside the spec methods.
- **Choice:**
  1. `Cargo.toml` uses relative sibling path dependencies for `wurda-alphabet`, `wurda-morphology`, and `wurda-lexicon` (`[dev-dependencies]` only for `wurda-lexicon-builder` and `serde_json` so default and `wasm32` builds stay minimal), `.github/workflows/ci.yml` pins `wurda-ci` and `checkout-siblings` to `origin/main` SHAs (`alphabet-ref`, `morphology-ref`, `lexicon-ref`) until crates.io release, and `dist-workspace.toml` sets `pr-run-mode = "skip"` so `Release / plan` does not run on PRs before engine crates are published.
  2. `Core` exposes both `pairings()` (matching the Rust API table) and `profiles()` (matching `wurda profiles`), adds `open_builtin()` and `etymology(id, max_depth)` for bounded etymology/cognate/descendant walks, passes `ReadRequest.pairing` (`None` included) straight through to `Alphabet::read` so transliteration-only reading remains reachable while `write` defaults `pairing: None`, treats `0` as default (`20`) for `search` and `read` while rejecting values above `100` / `50` with `input_too_long`, and strips optional leading `*` in `analyse` before falling back from `pack` to `analyser` (matching class and lemma in pack) and `guess`.
  3. Re-export `Separator`, `Direction`, and `BasisKind` from `wurda-alphabet`, box `ErrorDetails` and `EntryDetail` inside `WurdaError` and `EntryResponse::Found` for stack size with fixed explicit `null` JSON fields, and track remaining minor spec differences for post-v0.1 review.
- **Reason:** Keeps local and CI builds deterministic without unpublished crates, satisfies every operation and error code in `docs/spec.md`, and preserves a clean `wasm32-unknown-unknown` build.
- **Spec section:** SDK spec (Core, Operations, Labels, Errors, Limits, Interfaces)
- **PR:** https://github.com/andskur/wurda/pull/8

## 2026-12-18: CLI exit-code mapping, JSON error details, and real-pack startup budget

- **Question:** How `wurda` CLI maps every `ErrorCode` variant to exit codes, reports structured candidate IDs on ambiguous `forms`, handles unverified `.minisig` signatures before release key rotation, and performs against the proposed 100 ms startup budget on the full Proto-Germanic pack.
- **Options:** Wildcard catch-all exit mapping vs exhaustive `ErrorCode` mapping; ignoring `.minisig` when no key is built in vs refusing with exit code `6`; hiding candidate IDs in message prose vs adding `ErrorDetails.candidates`.
- **Choice:**
  1. Map `ErrorCode` exhaustively in the CLI: `3` (input errors: `invalid_input`, `input_too_long`, `not_found`, `retired`, `unknown_language`, `unknown_pairing`, `unknown_script`, `unmapped_input`, `unmapped_sound`, `unknown_character`, `lemma_class_mismatch`, `missing_stems`), `6` (trust/hash errors: `signature`, `manifest`, `incompatible`, and `pack` when `pack_code == "pack_hash"`), and `4` (data/pack errors: `pack` non-hash, `rule_pack`, `table_pack`, `duplicate_language`, `not_available`, plus missing/unreadable `--pack` or `--data`).
  2. Add `ErrorDetails.candidates: Option<Vec<String>>` (serialized as `null` when absent) so `wurda forms` on an ambiguous lemma returns structured candidate IDs in `--json` error envelopes.
  3. Until the release signer embeds `BUILTIN_RELEASE_PUBKEY`, unsigned data-directory packs (no `.minisig`) load with a stderr warning (even with `--json`; suppressed only by `-q`), while any `.minisig` present without a built-in key refuses with exit code `6`.
  4. On the uncompacted `115.9 MB` preview pack, measured CLI startup latency is `0.17` to `0.57 s` with `237 MB` peak RSS (exceeding the proposed `100 ms` budget because `fs::read` + `Arc::from` copies under `#![forbid(unsafe_code)]` and `Pack::verify_bytes` hashes the `115.9 MB` pack); planned fix is pack format v2.
- **Reason:** Guarantees deterministic exit codes, safe signature failure semantics, pure JSON stdout alongside stderr warnings, and explicit tracking of pack-size startup impact.
- **Spec section:** SDK spec (CLI, Human output, JSON output, Exit codes, Security)
- **PR:** https://github.com/andskur/wurda/pull/9

## 2026-12-18: Packless addition, runic output formatting, and CLI bounds

- **Question:** How `wurda` CLI handles missing packs when running runic/metadata commands, transliteration-only reading, and differences between engine outputs and `docs/spec.md` examples.
- **Options:** Require a pack everywhere vs add packless fallback for commands that need only built-in rules; print raw engine trace/toggle/basis strings vs format concise CLI summaries.
- **Choice:**
  1. **Packless addition (not in Notion spec):** When `--pack`, `--data`, and `WURDA_DATA` are all unset and the default platform data directory fails `read_dir` with `io::ErrorKind::NotFound` or holds zero `.wpk` files, `scripts`, `profiles`, `info`, `translit`, non-ID `write`, and `read --pairing none` open built-in rules with zero packs. Any other directory failure (such as `NotADirectory` or `PermissionDenied`) or broken/empty explicit `--pack`, `--data`, or `WURDA_DATA` still fails with exit code `4`, and `.minisig` verification still fails with exit code `6` when present.
  2. **`write` output:** Omit catch-all `*.letters` trace steps (the final letters line shows all output glyphs) and format rule steps using `before`, `after`, `span`, and note (`n before d is not written`). Format rule toggles with human text and `(rule_id)` (`with the nasal written (eld.nasal-stop-written)`), and derive a concise `Basis:` summary from pairing, basis kind, script name, and period instead of printing the full multi-sentence `basis.toml` paragraph.
  3. **`read` output and `--pairing none`:** Default `read` to `<lang>`'s pairing (`gem-pro.elder-futhark` or first pack pairing when `--lang` is omitted), and accept `--pairing none` for transliteration-only reading. When at least one `RuneKey` or `Known` hit exists, hide `Unknown` expansion candidates unless `--all` is passed (while `--json` always returns all SDK candidates), and resolve morphological slots for lemma `RuneKey` hits via `Core::paradigm` (falling back to gloss/lemma when no form matches).
  4. **Bounds, `--lang`, and `-q`:** Enforce `0..=16` on `write --alternatives` and `0..=50` on `read --max` in `clap` (exit `2`), validate `--lang` across `write`, `read`, and `translit` (`unknown_language` -> exit `3`), suppress stderr warnings plus `write` `Basis:`/`Warning:` and `read` hidden/truncation notes under `-q`.
- **Reason:** Keeps `write`, `read`, `scripts`, and `profiles` usable without a downloaded pack while preserving strict exit-4/exit-6 diagnostics, readable terminal output, and full JSON fidelity.
- **Spec section:** SDK spec (CLI, Human output, Write/Read flows)
- **PR:** https://github.com/andskur/wurda/pull/10

## 2026-12-18: Authoring CLI additions, output isolation, install replacement, and error codes

- **Question:** How `wurda` authoring commands (`data extract`, `data install`, `build lexicon`, `validate`, `diff`) handle defaults, output locations, same-language pack upgrades, `.minisig` files, single-argument `validate`, and error codes.
- **Options:** Mutate input repo `ids/<lang>.tsv` vs write updated ID maps under `--out`; leave older same-language `.wpk` files in the data dir vs replace them atomically; reuse `invalid_input` vs add explicit build/validation/hash `ErrorCode` variants.
- **Choice:**
  1. **`build lexicon` additions & `--out/ids/` isolation:** Add optional `--extract`, `--data-version` (defaulting to `<dump_date>-1`), `--build-date` (defaulting to `source.extracted`), and `--prev-pack` alongside `--config`, `--release`/`--preview`, and `--out`. Write `SHA256SUMS` for produced artifacts, and on clean `--release` write the updated ID map to `<out>/ids/<lang>.tsv` without mutating the input repository.
  2. **`data install` overwrite & `.minisig` handling:** Write already-verified pack bytes directly via atomic temp-file rename, copy a verified `.minisig` alongside `<dest>.minisig` (or remove any stale `.minisig` when unsigned), and remove older `.wpk`/`.minisig` files sharing any language with the newly installed pack so `wurda` never hits `duplicate_language`. Until `BUILTIN_RELEASE_PUBKEY` is embedded, removing `.minisig` still allows unsigned install with a stderr warning (`installed without .minisig`).
  3. **`validate` positional & cross-references:** Accept either `validate [scope] [PATH]` or a lone `validate <PATH>` (defaulting scope to `all`), failing unknown scope with two args as exit `2`. Validate cross-references on `curated`/`all` (`reviewers.yaml`, `sources/works.yaml`, `ids/<lang>.tsv`, and Morphology class/slot checks) without requiring the raw extract.
  4. **Command strings & error mapping:** Emit full subcommand names (`"data extract"`, `"data install"`, `"build lexicon"`, `"validate"`, `"diff"`) in `--json` envelopes, unpack full descendant trees (`descendants_tree_bounded(usize::MAX)`) in `diff`, and add `ErrorCode::PackHash` (`exit 6` for extract/pack hash mismatches), `ErrorCode::BuildFailed` (`exit 5`), and `ErrorCode::ValidationFailed` (`exit 5`), while missing files return path-specific exit `4` messages.
- **Reason:** Keeps the input data repository read-only during builds, keeps data-directory upgrades atomic, guarantees complete `diff` comparisons on entries with `> 256` descendants, and separates missing files, hash failures, and build/validation failures cleanly.
- **Spec section:** SDK spec (CLI, Authoring commands, Exit codes, Security)

## 2026-12-18: Signing and verification CLI conventions

- **Question:** Exact guards, passphrase prompt policy, zeroization limits, feature gating, target detection, and pre-sign verification for `wurda sign` and `wurda verify`.
- **Options:** Put `minisign` under `cli` vs `authoring`; reject piped stdin passphrases vs allow non-TTY stdin for scripted tests (open policy question); skip `.minisig` check vs add `--unsigned` and `--require-packs`.
- **Choice:**
  1. **Feature gating:** Gate `minisign = "=0.8.0"`, `rpassword = "=7.5.5"`, and `zeroize = "=1.9.2"` (alongside `wurda sign` / `wurda verify`) under `authoring` rather than `cli`, keeping `cli` user installations free of signing dependencies (while end-user verification inside `wurda` uses `wurda-lexicon`'s pure-Rust `minisign-verify` support).
  2. **`wurda sign` preconditions & prompt:** Refuse before opening `--key` when `CI` is set and non-empty, when any ancestor of `--key` (both syntactically normalized and canonicalized) has a `.git` file/dir or bare repo layout (`HEAD`/`objects`/`refs`, failing closed on metadata errors), or when canonicalized `--key` matches any target `<FILE>` or `<FILE>.minisig` destination (`exit 6`). Reject non-UTF-8 or control-character target filenames (`exit 3`), emit `timestamp:<unix_secs>\tfile:<name>` trusted comments, and write `<FILE>.minisig` via `create_new(true)` + `sync_all()` + `rename`.
  3. **Passphrase handling & zeroization:** Wrap caller passphrase buffers in `zeroize::Zeroizing<String>` (never `Debug`-formatting `minisign::SecretKey`). Note that `minisign 0.8.0`'s `SecretKey::from_file` takes an owned `Option<String>`, `SecretKey` itself lacks `ZeroizeOnDrop`, and `SecretKey`'s `Debug` impl prints raw secret key bytes. On TTY, `rpassword::prompt_password("Key passphrase: ")` reads `/dev/tty` without echoing; reading a single trimmed line from piped stdin when non-TTY is kept for deterministic CLI testing and remains an open policy question for maintainer sign-off before v0.1.
  4. **`wurda verify` flags, caps, and outputs:** Enforce the 8 KiB (`MAX_SIGNATURE_BYTES`) limit via metadata size check before reading `.minisig`, fall back to `BUILTIN_RELEASE_PUBKEY` (`exit 6` when absent unless `--unsigned`), classify `.json` files as manifests only when named `manifest.json` or parseable as `ReleaseManifest` (so `report.json` verifies as `file`), report `verified_packs` and `skipped_packs`, support `--unsigned` for pre-sign structure/SHA-256 verification, and fail `exit 6` under `--require-packs` when any manifest pack is absent on disk.
- **Reason:** Keeps key material isolated from CI, git repositories, and self-overwrite; avoids trusting arbitrary JSON as manifests; enables pre-sign release validation; and keeps non-authoring binaries minimal.
- **Spec section:** SDK spec (CLI, Security, Exit codes), docs/signing.md

## 2026-12-18: JSON Schema, deterministic fixture subset, and conformance vector suites

- **Question:** How `wurda` validates all CLI JSON envelopes, stores the conformance fixture subset without raw release dumps, structures `wurda vectors generate` / `check` suites, and gates conformance in CI.
- **Options:** Store prebuilt binary `.wpk` in git vs store plain UTF-8 verbatim subset files built deterministically in tests; split schemas per command vs publish one canonical Draft 2020-12 envelope schema covering all 19 commands.
- **Choice:**
  1. **Single CLI JSON envelope schema (`schemas/cli/envelope.schema.json`):** Hand-author one strict JSON Schema Draft 2020-12 document (`additionalProperties: false` across `ErrorDetails` and all 19 command results with typed item schemas) rather than pulling `schemars` into library dependencies, keeping `--no-default-features` free of schema-generation crates and guarding against schema drift via negative tests and live validation across all 19 commands in `tests/conformance_vectors.rs`.
  2. **Deterministic text fixture subset (`tests/fixture/`):** Store 29 verbatim entries from the pinned `2026-10-01` Wiktextract extract in `tests/fixture/gem-pro-subset.jsonl`, their verbatim permanent IDs in `tests/fixture/ids/gem-pro.tsv`, `config/build.toml` (recording `extract_content_sha256`, placeholder `extract_sha256`, and `fail_on_unexplained_form_differences = false`), `LICENSE` (CC BY-SA 4.0), and `ATTRIBUTION.md`, with `.gitattributes` (`-text`) preserving LF line endings. Tests zstd-compress the subset in a temporary directory and build the fixture `.wpk` deterministically (`--build-date 2026-10-30`).
  3. **Conformance vector suites & real CLI dispatch (`tests/vectors/`, `src/cli/vectors.rs`):** Store four tool-generated suites (`alphabet`, `morphology`, `sdk`, `cli`, 55 cases total) with complete un-abbreviated responses (`Paradigm` including `PrincipalParts` stems and `Override`, `Analysis` including `undone_rules`, `ClassInfo`). `cli` vectors use `"cli.run"` to spawn the real `wurda` binary (`clap` parsing, relative deterministic staging workspace, validated safe `argv` without absolute roots or `..` traversal, `SOURCE_DATE_EPOCH` deterministic timestamp for `sign`/`verify` parity, forward-slash normalized JSON paths, `exit_code` with `-1` signal sentinel, and stdout JSON `envelope`) across all 19 CLI commands and error paths. `wurda vectors check <DIR> [--cases <CASES>]` defaults `--cases` to `<DIR>/cases` when present, rejects missing cases coverage, requires staged `fixture`/`signed_vec` inputs explicitly without silent skips, and compares serialized bytes byte-for-byte (exiting `5` on drift or cases mismatch).
  4. **CI enforcement:** Configure `.github/workflows/ci.yml` to run `cargo test --workspace --all-features`, enforcing byte-for-byte vector parity, JSON Schema validation across all 19 commands, and cross-engine ID alignment on `ubuntu-latest` CI for every PR and push to `main` (cross-platform bindings coverage is planned for MS3).
- **Reason:** Keeps the repository pure text, guarantees byte-level SDK/CLI JSON stability for future MS3 language bindings, and catches schema or serialization drift automatically in CI.
- **Spec section:** SDK spec (JSON output, Conformance vectors, Repository, Testing and acceptance)

---

### mdBook documentation layout, scope, and external links

- **mdBook source under `docs/book/`:** Chose `mdBook` (`docs/book/book.toml` + `docs/book/src/SUMMARY.md`) matching `docs/architecture.md`. The initial book covers `wurda` SDK, CLI, installation, architecture links, and attributions/licences, validated by `tests/docs_examples.rs`. Aggregating sibling repositories' `docs/` directories into one site and automated docs-site publishing remain follow-up work pending maintainer confirmation.
- **External links inside `docs/book/src/`:** Files outside `docs/book/src/` (such as `LICENSE`, `docs/spec.md`, `docs/signing.md`, `tests/fixture/ATTRIBUTION.md`, and `schemas/cli/envelope.schema.json`) are linked via GitHub `blob/main` URLs rather than `../../` paths so links do not break when `mdBook` copies only `docs/book/src/`.
- **Spec section:** Docs site, CLI guide

---

### Size and speed budgets enforced in CI

- **Decimal vs binary budget units:** Enforce decimal units matching the architecture/spec (`500 KB = 500,000 B` for linked gzipped wasm32, `5 MB = 5,000,000 B` for the full Proto-Germanic pack target) alongside a binary `8 MiB` (`8,388,608 B`) regression cap for the 29-entry deterministic fixture pack.
- **Fixture pack gate + `WURDA_FULL_PGMC_PACK` enforcement:** Because the full `2026-10-01` Proto-Germanic `.wpk` (`115,443,224 B` / `115.4 MB`) is not checked into git and exceeds `5 MB` under pack format v1 (due to repeated inline `Etym` / descendant trees), `budgets.yml` gates the deterministic 29-entry fixture `.wpk` (`6,437,336 B`) at `<= 8 MiB` against builder regressions. When `WURDA_FULL_PGMC_PACK` is passed locally, `budget_bench` strictly fails (`exit 1`) if size `> 5,000,000 B`.
- **Per-operation latency gates and CI headroom:** Enforce per-operation budgets (`Core::paradigm <= 200/300 us` vs `100 us` spec, `Core::analyse <= 1,000/1,500 us` vs `1 ms` spec, untraced `Core::write <= 150/250 us` vs `50 us` spec, traced `Core::write <= 300/500 us`, 8-rune `Core::read <= 4,000/6,000 us` vs `2 ms` spec, `Pack::open <= 5,000/10,000 us` vs `20 ms` spec on fixture, `CLI --version` & `--pack fixture info <= 100 ms`, and 4,000-entry synthetic scale pack `Core::search`/`Core::entry <= 10 ms`) using explicit `2x` to `3x` headroom on sub-millisecond operations for shared CI runner variance.
- **Recorded full-pack and traced-write deviations:**
  - Traced `Core::write` (`trace: true, max_alternatives: 4`) measures `~80` to `98 us` mean vs the Alphabet `50 us` write target, so `50 us` applies to untraced `write` (`~6.5 us`) while traced `write` carries its own regression gate.
  - On the full `115.4 MB` Proto-Germanic pack (Apple Silicon reference), `Pack::open` measures `51` to `57 ms` (vs `20 ms` target), `Core::open_builtin` measures `106 ms` verified / `44 ms` unverified, and CLI startup measures `0.17` to `0.57 s` (`237 MB` RSS vs `100 ms` target); planned fix is pack format v2.
- **Synthetic multi-thousand-entry search gate:** `budget_bench` builds a deterministic `4,000`-entry (`16,000`-form) synthetic pack without `Etym` trees so CI catches FST/gloss/typo search and `Core::entry` scaling regressions under `< 10 ms`.
- **Spec section:** Architecture non-functional budgets, Alphabet & Morphology performance budgets

---

### Cross-repository decision index and v0.1 release-readiness audit

- **Release automation audit:** Confirmed `release-plz.toml` (`publish = false`, `git_tag_enable = false`, `git_release_enable = false`), `.github/workflows/release-pr.yml` (`workflow_dispatch`, invoking `wurda-ci/rust-release.yml` with `GITHUB_TOKEN` only), and `dist-workspace.toml` + `.github/workflows/release.yml` (`cargo-dist` `0.34.0`, `pr-run-mode = "skip"`, `publish-jobs = []`, 5 target platforms, shell + PowerShell installers). Verified `dist plan` runs cleanly locally without touching remotes or creating tags.
- **Pre-tag blockers logged in [docs/release-checklist.md](release-checklist.md):**
  1. `BUILTIN_RELEASE_PUBKEY` in `src/cli/loader.rs` (`None` until release key rotation).
  2. Expert sign-off and signing of `wurda-lexicon-data` `v2026.10.01-1-draft`.
  3. Publishing `wurda-alphabet`, `wurda-morphology`, and `wurda-lexicon` to `crates.io` and switching `wurda/Cargo.toml` off sibling `path` dependencies before pushing `v0.1.0` (so `release.yml`'s single-repo checkout compiles cleanly).
- **Cross-repository decision index:**
  - **`wurda-alphabet/docs/decisions.md`:** `ipa-handbook-1999` feature backing, shared `e`/`ɛ` heights, required letter-level sources & deferred handbook fields, strict vs lenient transliteration & NFC span preservation, Wiktionary normalisation & affix edge-hyphen stripping, `Merge` rule action & `TraceStep` semantics, `replaces` pairing & `[direction]` metadata, and `RuneKey`, `Reading` ranking tiers, `50,000`-node / `250`-write-check bounds & translit-only mode.
  - **`wurda-morphology/docs/decisions.md`:** Omitted `wa`/`nd` noun stems, `noun.i-jo.f`, `noun.jo.f`, `noun.a`/`ja` variants, `noun.root`/`noun.root.s` split, `+`-anchored junction rules, `ADJ` 62-slot order, `VERB` 51-slot order & principal parts, `pron.full` 50-slot order & `PGD` reconciliation, `gem.raise-e` replace mode, analyser ranking, Wiktionary comparison oracle, and conformance vector pinning.
  - **`wurda-lexicon/docs/decisions.md`:** `13` v1 section IDs, offset-indexed `rkyv` blobs (`little_endian`, `unaligned`, `pointer_width_32`) & `postcard` `META`, LEB128 varint postings, zero-`unsafe` reader split (`Pack::open` vs `verify_bytes` / `verify`), `sha2 = "0.11"`, `Fact<T>` & pre-order `descendants`, `zstd` extract verification, `import_jsonl` rules & TSV ID map schema, curated YAML rules, `Ed25519` `minisign-verify` manifests, builder integration, reader search FST API, and conformance vectors.
  - **`wurda-lexicon-data/docs/decisions.md`:** `193` flat curated YAML files with `imported` review status, `sources/works.yaml` & `ProtoGermanicDictionary` `MIT` notes, and `v2026.10.01-1-draft` bundle config & checksums.
- **Spec section:** Release flow, Delivery, Supply chain

---

### Dependabot configuration for private `wurda-ci` workflows and sibling path dependencies

- **Ignore `andskur/wurda-ci*` under `github-actions`:** `andskur/wurda-ci` is a private personal-account repository, so Dependabot fails with `git_dependencies_not_reachable` when scanning reusable workflows and composite actions (`rust-ci.yml`, `rust-release.yml`, `checkout-siblings`). Ignoring `andskur/wurda-ci*` keeps Dependabot `github-actions` updates green without storing a broad-scope PAT in Dependabot secrets; `wurda-ci` SHAs are bumped explicitly when shared workflows change.
- **Defer root `cargo` Dependabot updates while sibling `path` overrides exist:** Dependabot's Cargo file fetcher aborts with `path_dependencies_not_reachable` on `../wurda-alphabet`, `../wurda-morphology`, and `../wurda-lexicon` before `ignore` rules apply. Root `cargo` updates (`directory: "/"`) are removed from `.github/dependabot.yml` until Step 4 of [docs/release-checklist.md](release-checklist.md) switches `Cargo.toml` to `crates.io` dependencies, while `/benches/wasm-probe` remains enabled.
- **Spec section:** CI, Release flow

---

### Upgrade `jsonschema` to `0.66` and allow `MIT-0` in `deny.toml` (supersedes `2026-12-17` pin to `0.18`)

- **Date:** 2026-12-18
- **Decision:** Upgrade `jsonschema` across all four Rust repositories (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, and `wurda`) to the latest stable `0.66.1` (`version = "0.66"`, `default-features = false`), migrate callers to `jsonschema::draft202012::new` / `iter_errors` / `instance_path()`, and add `"MIT-0"` to `[licenses] allow` in `deny.toml`.
- **Reason:** Draft 2020-12 is built into `0.66` (no `draft202012` feature flag needed), and keeping `default-features = false` ensures `resolve-http`, `resolve-file`, `tls-aws-lc-rs`, and `idna` stay disabled so schema validation remains local-only. Transitive `borrow-or-share` (via `referencing` -> `fluent-uri`) uses `MIT-0`, which is OSI-approved and more permissive than `MIT`. Supersedes the `2026-12-17` pin to `0.18` and removes the temporary `jsonschema >= 0.19.0` Dependabot ignores in `wurda-alphabet` and `wurda-morphology`.
- **Spec section:** CI, Authoring schema validation

---

## 2026-12-18: Prosody as a fourth pure engine (`wurda-prosody`) with rule data and linear lexicon scan

- **Question:** How to structure the alliteration and rhyme finder, store language rules, resolve unstressed prefixes without boundary markers, and scan the lexicon without altering `.wpk` v1.
- **Options:**
  1. Place prosody inside `wurda-morphology` vs create a separate fourth engine repository `wurda-prosody`.
  2. Hardcode Proto-Germanic rules in Rust vs store rules as per-language TOML data compiled into a built-in rule pack (`WURDAPP\0`).
  3. Guess prefix boundaries syntactically vs require an `is_lemma` check against the same pack with a 3-letter minimum remainder.
  4. Add a new stave/rime FST section to the `.wpk` pack format vs scan `entry_count`/`entry_by_index` linearly in the SDK.
- **Choice:**
  1. **Separate engine repository (`wurda-prosody`):** Keeps prosody independent of inflection tables and rules so future verse features (line checking, Sievers metre, Old Norse *dróttkvætt*) can evolve without touching `wurda-morphology` or `wurda-lexicon`.
  2. **Per-language TOML rule data (`data/<lang>.toml` -> `WURDAPP\0`):** Follows `wurda-alphabet`'s little-endian `WURDARP\0` header layout and Draft 2020-12 schema validation (`build.rs`), so adding Old Norse in MS4 requires only a new data file.
  3. **Lexicon-backed prefix skipping (`is_lemma` callback, `min_remainder_len = 3`):** Prefixes (`ga-, bi-, fra-, uz-, and-, anda-, ana-, at-` for verbs; `ga-` for other POS) are tried longest-first and skipped at most once when the remainder is at least 3 base letters and exists as a non-affix lemma in the pack (`gastiz` stays on `g`; `gahauzijaną` skips `ga-` to `h`).
  4. **Linear scan with no pack format change:** `Core::alliterate` and `Core::rhyme` scan `pack.entry_count()` entries via `entry_by_index`, skipping affixes and POS mismatches before resolving gender/class/gloss only for returned hits.
- **Reason:** Keeps `wurda-prosody` pure, deterministic, I/O-free, dependency-free of other engines, and wasm32-ready, while leaving the frozen `.wpk` v1 format intact.
- **Spec section:** [docs/prosody.md](prosody.md), [docs/architecture.md](architecture.md) (Prosody engine)
- **PR:** https://github.com/andskur/wurda/pull/21

## 2026-12-18: Prosody edge cases (empty codas, affix queries, prefix-skip scope, same-vowel diphthongs, subscript `₂`, and verified headwords)

- **Question:** How to handle open syllables under `--half` (skothending), affix queries, `--no-prefix-skip` scope, diphthongs under `--same-vowel`, subscript `₂` in `*hē₂r`, and five prose example forms from the original design notes that differ from headwords in the `2026-10-01` Wiktionary extract.
- **Options:**
  1. Allow empty codas to match under `--half` vs require a non-empty matching coda.
  2. Accept affix queries (returning empty results) vs reject affix queries with `invalid_input`.
  3. Apply `--no-prefix-skip` only to candidates vs apply it symmetrically to both the query and candidate entries.
  4. Under `--same-vowel`, match a diphthong against its first vowel (`ai` == `a`) vs treat each diphthong (`ai`, `au`, `eu`, `iu`) as its own vowel nucleus distinct from single vowels.
  5. Leave `₂` unnormalised vs strip `₂` during prosody normalisation; invent missing headwords vs substitute verified `2026-10-01` pack headwords in lexicon documentation and golden fixtures.
- **Choice:**
  1. **Require non-empty coda in `skothending` (`--half`):** Under `--half`, two rimes match only when `a.coda == b.coda && !a.coda.is_empty() && a.nucleus != b.nucleus`, because skaldic skothending requires matching post-vocalic consonants.
  2. **Reject affix queries with `invalid_input`:** While lexicon scans skip affix entries, passing an affix query (`-*` or `*-`) to `Core::alliterate` / `Core::rhyme` fails with `ErrorCode::InvalidInput` (`stressed_part` returns `Ok(None)`), matching `analyse` rejecting empty/affix-only input.
  3. **Apply `--no-prefix-skip` to both query and candidates:** Disabling prefix skipping (`prefix_skip: false`) keeps the unstripped onset for both the query word and every scanned entry so queries like `gahauzijaną --no-prefix-skip` search `g-` rather than `h-`.
  4. **Treat diphthongs as distinct nuclei under `--same-vowel`:** Under `--same-vowel`, `Stave::Vowel("ai")` matches only `Stave::Vowel("ai")`, not `Stave::Vowel("a")`, keeping diphthong nuclei consistent between stave narrowing and rime matching.
  5. **Strip subscript `₂` (`\u{2082}`) in prosody normalisation:** Both `*hē₂r` and `*Wē₂landuz` in the `2026-10-01` extract use `ē₂`, so stripping `₂` normalises it cleanly to `ē` (and `e` for stave).
  6. **Use verified `2026-10-01` Wiktionary headwords in docs and golden fixtures:** Five shorthand forms cited in the original design notes correspond to these actual headwords in the `2026-10-01` extract and draft pack: `*stīganą` (`gem-pro/stigana-1`, for `stīgijaną`), `*hataz` (`gem-pro/hataz-1`, for `hatizą`), `*harduz` (`gem-pro/harduz-1`, for `hardaz`), `*gardaz` (`gem-pro/gardaz-1`, for `garþaz`), and `*barną` (`gem-pro/barna-1`, for `barnaz`). Lexicon docs and golden fixtures will use only the verified pack forms, while `wurda-prosody` unit tests will test both sets and the SDK golden tests will verify behaviour against the real pack headwords.
  7. **Preserve diacritics during prefix matching and keep ogoneks under `--loose`:** Unstressed prefixes are matched against the normalised lemma with diacritics preserved (so `*gāną` does not match `ga-`, whereas `*ananą` matches `ana-` and is blocked by `min_remainder_len = 3`), and `--loose` rhyme strips only vowel length and circumflex marks while retaining nasal ogoneks (`ǭ -> ǫ`, whereas stave comparison strips all diacritics including ogoneks).
- **Reason:** Avoids inventing unattested forms, keeps query and candidate prosody extraction symmetric, prevents empty-coda noise in `--half` rhyme results, and defines unambiguous edge-case behaviour ahead of the engine and SDK work.
- **Spec section:** [docs/prosody.md](prosody.md) (Normalisation Table, Rhyme Rules, Flags Summary, Shared Search Behaviour)
- **PR:** https://github.com/andskur/wurda/pull/21

## 2026-12-18: SDK `is_lemma` lookup via `Pack::by_lemma` and `CoreInfo` additive fields

- **Question:** How `Core::alliterate` and `Core::rhyme` back `wurda_prosody::Prosody::stressed_part`'s `is_lemma` callback without changing the `.wpk` v1 pack format, and whether `Core::info()` adds prosody version fields to JSON output.
- **Options:** Build a fresh normalised `HashSet` per call vs pass `Pack::by_lemma` (folded FST lookup); keep `CoreInfo` unchanged vs add `prosody_version` and `prosody_rule_pack_version`.
- **Choice:**
  1. Back `is_lemma` and query verb-POS detection with `Pack::by_lemma` filtered to non-affix entries whose `Prosody::normalise(language, &r.lemma)` matches the target exactly (preserving diacritics and vowel length). This enforces the exact-normalised contract in `docs/prosody.md` so length-distinct lemmas do not collide (preventing false skips such as `fraisaną` against `īsāną`, `gauraz` against `ūraz`, `galaubô` against `laubō`, and `garūnô` against `rūnō`), and exclude the query word itself by exact normalised lemma rather than folded lemma (so `weraz` keeps `wēraz`). `normalise` runs only on rare `by_lemma` fold hits, keeping linear scans well under the 50 ms release budget on the 5,764-entry pack.
  2. Add `prosody_version` and `prosody_rule_pack_version` to `CoreInfo`, `schemas/cli/envelope.schema.json` (`InfoResult`), and regenerate `tests/vectors/{sdk,cli}.json`, while keeping `wurda info` human stdout unchanged.
- **Reason:** Matches the approved diacritic-preserving prefix and exact-lemma rules without building a separate lemma set or altering the frozen `.wpk` v1 format, keeps existing CLI human output stable, and exposes prosody rule-pack versioning to SDK and JSON consumers.
- **Spec section:** [docs/prosody.md](prosody.md), [docs/budgets.md](budgets.md)
- **PR:** https://github.com/andskur/wurda/pull/25

## 2026-12-19: Real-pack prosody golden-test observations (no rule changes)

- **Question:** How to handle three linguistic or display nuances surfaced when running `wurda alliterate` and `wurda rhyme` against the full `2026-10-01` Proto-Germanic draft pack (5,764 entries).
- **Observations:**
  1. `wurda rhyme harjaz` (27 matches) includes 9 `harja-` compounds, derivatives, and proper names (`Harjabrandaz`, `harjafardiz`, `harjafulką`, `Harjagastiz`, `Harjamōdaz`, `harjanaz`, `Harjawaldaz`, `harjawegaz`, `harjōną`) because they are distinct lemmas sharing `-arj-`.
  2. `wurda rhyme haitaną` (38 matches) includes `haitanaz` ("past participle of `*haitaną`") and `haitandz` ("present participle of `*haitaną`") because the Wiktionary extract lists them as adjective headwords.
  3. `human_class` displays `verb.st-j.6` literally (for example on `gahabjaną` and `swarjaną`) rather than formatting a human-readable label such as `strong class 6 (j-present)`.
- **Choice:** Keep all agreed prosody rules unchanged and park these three items for expert review so any future filtering or display refinement is decided explicitly.
- **Spec section:** [docs/prosody.md](prosody.md)
- **PR:** https://github.com/andskur/wurda/pull/29

## 2026-12-19: Hide same-root prosody hits by default

- **Question:** How to expose `wurda-prosody`'s same-root rule in the SDK, CLI, JSON schema, and conformance vectors.
- **Options:** Leave same-root compounds and participles visible by default vs hide them by default behind an opt-in `--same-root` flag and report the hidden count.
- **Choice:**
  1. Add `same_root: bool` (default `false`, `#[serde(default)]`) to `AlliterateRequest` and `RhymeRequest` and `same_root_hidden: usize` to `AlliterateResponse` and `RhymeResponse`. Count hidden hits only after affix, POS, query-exclusion, and stave/rime matching so `total(default) + same_root_hidden(default) == total(same_root = true)` and `--limit` truncation preserves the full hidden count.
  2. Add `--same-root` to both `wurda alliterate` and `wurda rhyme`, update the human count line to report `(<N> same-root hidden, --same-root to show)` (or `(<shown> of <total>; <N> same-root hidden, --same-root to show)` when truncated), and update `schemas/cli/envelope.schema.json` and the conformance vectors.
- **Reason:** Keeps default hending and alliteration results free of self-root compounds and participles while preserving full access via `--same-root`.
- **Spec section:** [docs/prosody.md](prosody.md) (Same-Root Filtering)
- **PR:** https://github.com/andskur/wurda-prosody/pull/7 (engine), https://github.com/andskur/wurda/pull/30 (SDK and CLI)

---

### Weekly `deps-update.yml` workflow for `Cargo.lock` while using sibling path overrides

- **Date:** 2026-12-18
- **Decision:** Add `.github/workflows/deps-update.yml` (weekly Monday `06:00 UTC` schedule + `workflow_dispatch`) in `wurda` and `wurda-lexicon` to check out pinned sibling SHAs from `.github/workflows/ci.yml`, run `cargo update --workspace` and `cargo upgrade --dry-run --incompatible --pinned` (from `cargo-edit`, since `cargo-outdated` fails when stripping relative path dependencies referenced in `[features]`), open or update a `chore(deps): weekly cargo update` PR on `deps/cargo-update`, and dispatch `ci.yml` (plus `budgets.yml` in `wurda`) on that branch.
- **Required status checks note:** PRs created with `GITHUB_TOKEN` do not trigger `pull_request` workflows. If GitHub branch protection does not accept `workflow_dispatch` runs as required PR status checks when a `deps/cargo-update` PR is opened, the maintainer can either close and reopen the PR manually to trigger `pull_request`, or (after maintainer approval) store a dedicated fine-grained PAT with only `contents: write` and `pull-requests: write` scoped to `andskur/wurda` and `andskur/wurda-lexicon` as an Actions secret.
- **Exit path:** Once the engine crates resolve from crates.io, drop the `path = "../…"` overrides, restore the root `cargo` block in `.github/dependabot.yml` of wurda and wurda-lexicon, and delete `deps-update.yml`.
- **Spec section:** CI, Release flow

## 2026-12-19: Pack format 2.0 full-pack re-measurement and v0.1 prosody inclusion

- **Question:** How do v0.1 size, startup, RSS, wasm32, and prosody budgets measure after pack format 2.0 replaces format 1.0 and `wurda-prosody` ships in v0.1?
- **Choice:** Update `docs/budgets.md`, `docs/architecture.md`, `docs/release-notes-v0.1.md`, `CHANGELOG.md`, `README.md`, and `docs/book/` with the verified format 2.0 measurements on Apple Silicon (release mode):
  - Full `2026-10-01` PGmc `.wpk` (`5,760` entries): `4,703,602 B` (`4.70 MB` decimal / `4.49 MiB`; **PASS** vs `5,000,000 B`, replacing the `115.4 MB` format 1.0 gap).
  - Fixture `.wpk` (`29` entries, `644` forms): `34,178 B` (down from `6,437,336 B`).
  - `Pack::open` on full pack: `1.665 ms` median (**PASS** vs `< 20 ms`).
  - CLI startup on full pack: `info` `14.20 ms` mean / `15.28 ms` p95 (`16.7 MB` peak RSS), `search sword` `21.13 ms` mean / `37.11 ms` p95 (`17.5 MB` peak RSS) (**PASS** vs `< 100 ms`).
  - Linked `wasm32-unknown-unknown` `wurda-wasm-probe` (with all four engines including `wurda-prosody` and `ruzstd`): `1,164,359 B` raw / `433,265 B` `gzip -9` (**PASS** vs `< 500,000 B`).
  - Prosody real-pack scans: `Core::alliterate("harjaz")` `43.22 ms` mean / `58.32 ms` p95 (**PASS** mean, **GAP** p95 vs `< 50 ms`); `Core::rhyme("harjaz")` `20.31` to `31.71 ms` mean / `23.95` to `45.96 ms` p95 (**PASS**).
- **Reason:** Keeps published budget and release docs honest and aligned with the shipped format 2.0 pack and four-engine v0.1 scope.
- **Spec section:** [docs/budgets.md](budgets.md), [docs/architecture.md](architecture.md), [docs/release-notes-v0.1.md](release-notes-v0.1.md)

## 2026-12-19: Open `wurda-wasm` bindings package and shared envelope/pubkey extraction

- **Question:** How to expose `wurda::Core` and release verification to browsers and Node.js without duplicating the JSON envelope format, release public key, or cryptographic verification code.
- **Options:** Put `wasm-bindgen` behind a feature flag inside the root `wurda` crate vs add a standalone `wasm/` crate (`wurda-wasm`, `publish = false`) mirroring `benches/wasm-probe`; write a second JS envelope wrapper vs move `JsonEnvelope` and `BUILTIN_RELEASE_PUBKEY` into `wurda`.
- **Choice:**
  1. Move `JsonEnvelope` (`ENVELOPE_FORMAT = 1`) into `wurda::envelope` and `BUILTIN_RELEASE_PUBKEY` plus `verify_release_pack` into `wurda::release`, reusing `wurda_lexicon::{ReleasePublicKey, VerifiedManifest, Pack}` with zero new crypto. The CLI (`src/cli/output.rs`, `src/cli/loader.rs`) reuses both with unchanged output.
  2. Add standalone `wurda/wasm/` (`wurda-wasm`, `cdylib` + `rlib`, `publish = false`, MPL-2.0) with its own `Cargo.toml` and `Cargo.lock`, depending on `wurda` with `default-features = false` and `wasm-bindgen = "=0.2.130"`, using the `benches/wasm-probe` size-optimised release profile.
  3. Exchange requests and responses over the boundary via `js_sys::JSON::stringify` / `JSON::parse` and `serde_json` so every method returns the exact JSON envelope defined by `schemas/cli/envelope.schema.json`.
  4. Omit `#![forbid(unsafe_code)]` only in `wasm/Cargo.toml` because `#[wasm_bindgen]` proc-macro expansion emits `unsafe` FFI glue; `wasm/src/lib.rs` contains zero manual `unsafe` blocks.
  5. Extend `schemas/cli/envelope.schema.json` additively with `pairings`, `etymology`, and `verify_release`, and align `SearchMatchKind` (`headword`), `SourceInfo` (`inscription`), nullable `char` fields on `GlyphItem`/`ScriptLetter`, and `InscriptionRef` label items with actual SDK serialization.
- **Reason:** Keeps root `wurda` free of wasm-bindgen dependencies and preserves `#![forbid(unsafe_code)]`, guarantees single-source JSON envelope and signature verification logic, and ensures generated bindings match `wurda --json`.
- **Spec section:** [docs/architecture.md](architecture.md) (SDK, WebAssembly bindings), [schemas/cli/envelope.schema.json](../schemas/cli/envelope.schema.json)

## 2026-12-19: Verb and adjective paradigm tables in `wurda forms`

- **Question:** How to render verb and adjective paradigms in human-readable `wurda forms` output without changing JSON output, adding external crates, breaking noun/pronoun tables, losing any slot, or exceeding 80 columns for verbs.
- **Options:**
  1. Add `unicode-width` as a new CLI dependency vs implement a small zero-dependency `display_width` helper covering Unicode combining marks and zero-width format characters.
  2. Dispatch by `Pos` enum only vs dispatch by UD feature structure (`extract_nominal_grid`, then `extract_verb_layout`, then `extract_adj_layout`, then list fallback) with per-row `used` tracking so any unmatched slot still prints below the tables.
  3. Reuse the 3-space column gap everywhere vs keep 3-space gap for existing tables and use a 2-space gap for the new verb and adjective blocks.
- **Choice:**
  1. Zero-dependency `display_width` counting combining marks (`U+0300..=U+036F`, `U+1AB0..=U+1AFF`, `U+1DC0..=U+1DFF`, `U+20D0..=U+20FF`, `U+FE20..=U+FE2F`) and zero-width format characters as width 0.
  2. Feature-based dispatch keeping `extract_nominal_grid` byte-for-byte unchanged, adding `extract_verb_layout` (non-finite line plus `Present active`, `Past active`, and `Present passive` blocks), `extract_adj_layout` (`Comparative`/`Superlative` line plus `Strong` and `Weak` blocks), `extract_gender_number_layout` (headingless `Masculine`/`Feminine`/`Neuter` block for `Case+Gender+Number` determiners and pronouns without `Strength`), and `extract_case_only_layout` (two-column case and `Form` table for `Case`-only entries such as `se-`), and printing any unmatched slot in the existing list format after the tables.
  3. Use a 2-space column gap in verb and adjective blocks (matching the agreed layout and keeping every verb block in the `2026.10.01-1` pack at most 56 display columns wide).
- **Reason:** Avoids new dependencies and keeps `wasm32` untouched, preserves every stored form across every entry in the pack, aligns combining-mark columns such as `ǫ̂` and `į̄` accurately, and leaves existing noun/pronoun tables and `--json` output unchanged.
- **Spec section:** [docs/book/src/cli-guide.md](book/src/cli-guide.md) (`wurda forms`)

## 2026-12-19: Descendant tree view (`wurda entry --tree`) and vendored language-name table

- **Question:** How to display full nested descendant trees with English language names in `wurda entry --tree [--depth N]` without changing JSON output, adding runtime crates, touching `wasm32` size, or inventing names outside the pinned `2026-10-01` Wiktionary extract.
- **Options:**
  1. Depend on an external ISO/Wiktionary language-name crate vs vendor the generated `data/language-names.tsv` from `wurda-lexicon-data` via `include_str!("language-names.tsv")` inside the `cli`-gated `src/cli/` module.
  2. Merge only adjacent siblings vs merge any sibling at the same level with identical `(lang, uncertain, merged_children)` bottom-up, preserving first-seen order and deduplicating repeated terms.
  3. Guess a name for the `und` sentinel code vs exclude `und` and `unknown` so undetermined nodes fall back to printing the code alone.
- **Choice:**
  1. Vendor `src/cli/language-names.tsv` verbatim from `wurda-lexicon-data` commit `815ac1e070317d38caedc63c7e89035301dfe2b3` (`SHA-256 c7513c559679794e6f4a33dd77a7e4f2036c554434d31e1f596d761268835383`, 405 codes, CC BY-SA 4.0 header) and verify the digest in unit tests with a zero-dependency pure-Rust SHA-256 helper.
  2. Merge bottom-up across siblings with identical `(lang, uncertain, merged_children)`, keeping terms in data order and deduplicating identical spellings inside a merged node (verified line counts on `2026.10.01-1`: `wulfaz` 45, `fadēr` 41, `berganą` 30).
  3. Count hidden *merged* lines in `└─ … N more` when `--depth N` cuts a branch, keep non-`--tree` and `--json` output unchanged, and fall back to the code alone for unknown codes (including `und`).
- **Reason:** Keeps `wurda` offline, deterministic, dependency-free, and zero-cost on `wasm32`, strictly sources every language name from the pinned Wiktionary extract, and preserves original scripts (Proto-Norse runes, Gothic) verbatim.
- **Spec section:** [docs/book/src/cli-guide.md](book/src/cli-guide.md) (`wurda entry`)

## 2026-12-19: Optional `WURDAIP\0` inscriptions pack integration and `0.2.0` SDK bump

- **Question:** How to expose accepted runic attestations across `Core`, `PackLexiconAdapter`, and the CLI without changing `WURDAPK\0` lexicon packs, adding third-party crates, or breaking callers that omit an inscriptions pack.
- **Options:** Require an inscriptions pack everywhere vs load an optional `WURDAIP\0` pack alongside `.wpk` lexicon packs; keep `wurda` at `0.1.x` vs bump to `0.2.0` for additive public fields on `CoreConfig`, `CoreInfo`, `EntryDetail`, and expanded `Attestation`.
- **Choice:**
  1. Bump `wurda` to `0.2.0` (`Engine` crates stay `0.1.0`) and add `CoreConfig.inscriptions_pack` (+ `CoreConfig::with_inscriptions_pack`), `CoreInfo.inscriptions_pack`, `EntryDetail.attestations`, `AttestsResponse`, `InscriptionDetail`, `Core::attestations`, and `Core::inscription`.
  2. Keep `Core::open` behaviour identical when no inscriptions pack is loaded (`Label { kind: Reconstructed, checked_against: None }`; `attestations` and `inscription` return `ErrorCode::NotAvailable`).
  3. Wire optional `InscriptionsPack` into `PackLexiconAdapter::by_rune_key` at weight `400` (`HitKind::InscriptionReading`) and dispatch `.wpk` files in `src/cli/loader.rs` by 8-byte magic (`WURDAPK\0` vs `WURDAIP\0`), verifying `.minisig` for both when loading from a data directory.
  4. Add `wurda attests` and `wurda inscription`, print `Attested in:` on attested `wurda entry` output, and end every human CLI output containing inscription data with the required Rundata attribution line.
- **Reason:** Keeps lexicon data (`CC BY-SA 4.0`) and inscription data (`ODbL-1.0 AND DbCL-1.0`) strictly separate, keeps `wasm/` bindings untouched for now (due to the 500 KB gzip budget), and keeps all inscription links traceable to source citations.
- **Spec section:** [docs/book/src/sdk.md](book/src/sdk.md), [docs/book/src/cli-guide.md](book/src/cli-guide.md)

## 2026-12-20: Plain-English inscription output labels backed by Rundata 3.1 documentation

- **Question:** How human-readable CLI output (`wurda attests`, `wurda inscription`) should present Swedish Rundata 3.1 object/material terms, dating period codes, country codes, Swedish province prefixes, and `FORNSPR`/`FVN` normalisation labels while keeping JSON backwards-compatible.
- **Options:** Replace verbatim Swedish fields in JSON vs keep all existing fields verbatim and add parallel `*_sv`/`*_en` fields; invent period/normalisation prose vs cite the official Rundata 3.1 documentation (`bskr_rdm.pdf` inside `srd2014.zip`).
- **Choice:**
  1. **Object and material terms:** Carry both verbatim Swedish (`object_type`, `material_type`, `material`, and `*_sv`) and plain English dictionary translations (`object_type_en`, `material_type_en`, `material_en`) from `wurda-inscriptions` `data/vocabulary-sv-en.tsv` inside `WURDAIP\0` and JSON responses. Human output displays English (falling back to Swedish if absent).
  2. **Dating period codes (`bskr_rdm.pdf`, `srd2014.zip`):** In `Signum` (pp. 2-3) and `Informationen i filen RUNDATA.xls` (p. 7), `U` marks Proto-Norse (*urnordisk*, boundary around ca 725), `V` marks Viking Age (*vikingatida*), `M` marks Medieval (*medeltida*, boundary around ca 1100 or early 1100s), and `SENTIDA` marks post-medieval (*eftermedeltida*). Human output expands `U`, `U/V`, `U?`, `V`, and `M` and converts Swedish century shorthand (`400-t`, `s 400-t - b 500-t`, `m 500-t`) and numeric ranges to plain English with en dashes. JSON keeps `dating.text` verbatim.
  3. **Normalisation labels (`bskr_rdm.pdf`, `srd2014.zip`):** In `Datafilerna` (p. 1) and `Normalisering` (pp. 5-6), `FORNSPR` holds national Old Nordic normalisations (*nationella fornspråk*, i.e., Old West Norse, Runic Swedish, or Runic Danish; Proto-Norse records are kept un-normalised), and `FVN` holds strict Old West Norse (*fornvästnordiska*) normalisations (with Proto-Norse records likewise not normalised to Old West Norse). `wurda inscription` renders these as `Normalisation (National Old Nordic)`, `Normalisation (Old West Norse)`, and `Translation (English)`.
  4. **Countries and provinces (`bskr_rdm.pdf`, `srd2014.zip`):** In `Signum` (pp. 1-2), Swedish prefixes name historic provinces (for example `Bo` = Bohuslän, `G` = Gotland, `Sö` = Södermanland, `U` = Uppland; `SE` means unknown place in Sweden). In `Informationen i filen RUNDATA.xls` (p. 6), Danish `Härad` values append the region/part of the country (for example `Odense hd, Fyn`). Human output displays full country names (`Denmark`, `Sweden`, `Norway`, `Germany`) and uses the province/region in compact `attests` lines while JSON keeps the country code (`DK`, `SE`, `NO`, `DE`).
  5. **Glosses in `attests`:** `AttestsResponse.gloss_preview` joins every gloss across all senses with `"; "`, matching `wurda entry`.
  6. **Release manifest for inscriptions packs:** `wurda build inscriptions` writes `manifest.json` (and includes it in `SHA256SUMS`) when `--data-version` follows `YYYY.MM.DD-N`, and `wurda verify` validates `kind: "inscriptions"` packs against `INSCRIPTIONS_FORMAT_MAJOR`.
- **Reason:** Makes CLI output clear to English readers without losing any verbatim Rundata string in JSON or breaking existing consumers of `format: 1`.
- **Spec section:** [docs/book/src/cli-guide.md](book/src/cli-guide.md) (`wurda attests`, `wurda inscription`, `wurda build inscriptions`)

## 2026-12-21: Raise `wurda-wasm` gzip size gate from 500,000 B to 540,000 B for the name builder

- **Question:** Adding the dithematic name builder (`Core::build_name`, `Core::name_elements`, format 2.1 `NAME_ELEMENTS` decoding in `wurda-lexicon`, rule-based compounding in `wurda-morphology`, and `buildName` / `nameElements` in `wurda-wasm`) pushes `wurda_wasm_bg.wasm` past the `500,000 B` `gzip -9` gate. What new gate should CI enforce?
- **Options:** Keep the `500,000 B` gate by dropping `buildName` / `nameElements` from the web app, or raise the `wurda_wasm_bg.wasm` gate only as much as needed (rounded up to the next `10,000 B`) within the maintainer's approved `550,000 B` ceiling.
- **Choice:** Raise the `wurda_wasm_bg.wasm` `gzip -9` gate in `.github/workflows/budgets.yml` from `500,000 B` to `540,000 B` (`532,086 B` measured locally rounded up to the next `10,000 B`), while keeping the `wurda-wasm-probe` gate at `500,000 B` (`458,036 B` measured locally).
- **Reason:** Measurements on Rust `1.100.1` (Apple Silicon release build):
  - `wurda-wasm-probe.wasm`: `1,164,359 B` raw / `433,265 B` gzip `-9` before -> `1,238,848 B` raw / `458,036 B` gzip `-9` after (`+24,771 B`).
  - `wurda_wasm_bg.wasm`: `1,502,142 B` raw / `475,513 B` gzip `-9` locally (`476,783 B` CI) before -> `1,705,061 B` raw / `532,086 B` gzip `-9` after (`+56,573 B` local).
  - `twiggy top -n 15` (unstripped build for symbol names; `function names` subsection and `.rodata` excluded from code attribution) confirmed no unexpected dependency bloat (`jsonschema` is build-only and absent from the wasm dependency tree). The largest new code items are `wurda::names_ops::build_name` (`11,990 B` shallow) and `Morphology::compound_name` (`6,668 B` shallow), alongside existing `wurda_alphabet::reader::read` (`25,509 B`), `wurda_alphabet::rulepack::validate_indexed_payload` (`20,648 B`), `Pack::search` (`9,287 B`), `sha2::compress256` (`8,415 B`), `Morphology::generate` (`8,002 B`), `minisign_verify::Blake2b::compress` (`7,430 B`), and `minisign_verify::ed25519::verify` (`7,297 B`), plus the format 2.1 `NAME_ELEMENTS` decoder and new `serde_json` serializers.
- **Spec section:** [docs/budgets.md](budgets.md), [docs/book/src/names.md](book/src/names.md)

## 2026-12-21: Keep `panic = "abort"` in `wurda-ffi` and use `xcode-27` CI runner

- **Question:** Whether `swift/Cargo.toml` should keep `panic = "abort"` (matching the wasm release profile) or switch to `panic = "unwind"` so UniFFI can catch panics across the FFI boundary, and which GitHub Actions macOS runner should build the XCFramework.
- **Options:** Keep `panic = "abort"` (smaller staticlibs, matches `wasm/` profile) vs switch to `panic = "unwind"` (lets UniFFI catch unexpected dependency panics instead of aborting the host app); keep `macos-26` (Xcode 26.6) vs move to `xcode-27` (macOS 27 + Xcode 27 GA).
- **Choice:**
  1. Keep `panic = "abort"` in `swift/Cargo.toml` to match the wasm-like FFI release profile. Tighten the `WurdaCore::call` doc comment so it claims only that invalid input and unknown operations return error envelopes rather than panicking. On `aarch64-apple-darwin`, switching to `panic = "unwind"` measured `11,852,224 B` stripped (`2,518,843 B` gzip `-9`) vs `10,341,096 B` stripped (`2,199,638 B` gzip `-9`) for `panic = "abort"` (`+319,205 B` gzip `-9` per slice, roughly `+2.2 MB` across the seven targets). If an engine panic is ever observed in production, revisiting `panic = "unwind"` is a one-line profile change.
  2. Switch `.github/workflows/swift.yml` and `.github/workflows/release-xcframework.yml` from `macos-26` (Xcode 26.6) to `xcode-27` (macOS 27 + Xcode 27 GA) so CI and release builds match the watchOS 27.0 SDK and the `watchOSDevice.xcspec` evidence, and log `xcrun --find strip` plus before/after staticlib byte sizes in `swift/scripts/build-xcframework.sh`.
  3. Keep `rust-toolchain.toml` scoped to `wasm32-unknown-unknown` only; Apple targets are installed exclusively in the macOS workflows.
- **Spec section:** [docs/budgets.md](budgets.md), [swift/README.md](../swift/README.md)

## 2026-12-22: Stop calling generated word forms attested

- **Question:** Copying an entry's `attested` label onto every generated paradigm form (1,800 forms across 75 attested words on lexicon `2026.10.01-2` and inscriptions `2026.12.20-1`), non-matching rune renderings (such as `write gem-pro/hurna-1` giving `ᚺᚢᚱᚾᚨ` instead of carved `ᚺᛟᚱᚾᚨ`), and unattested `read` form candidates (such as `harjamiz`) misleads readers about what is actually carved on stones.
- **Options:** Keep copying the word label onto forms and spellings; tag only paradigm forms that share a spelling with a carving; or separate word labels from spelling labels and never label generated paradigm forms as attested.
- **Choice:**
  1. Keep word labels (`search`, `entry`, paradigm header, `analyse`, `alliterate`, `rhyme`, `compare`, `etymology`), the leading asterisk rule, and `--attested-only` unchanged.
  2. Add a separate spelling label rule in `src/ops.rs`: `entry` runes, `write` by entry ID, and `read` lemma candidates are `attested` only when their transliteration matches the normalised carved form of a `direct` link for that entry (case-insensitive), listing only the inscriptions with that spelling. Compound-only words never qualify. Free-text `write` stays `reconstructed`.
  3. Always label paradigm forms (including name builder table forms) as `reconstructed` with empty `inscriptions` and `checked_against` set, even when a form shares a spelling with a carving (because a shared spelling does not prove the grammatical case).
  4. In `read`, keep inscription-reading candidates `attested`, label lemma candidates with the spelling rule, and label form and unknown candidates `reconstructed`.
  5. Show a `Carved:` line under the heading of `wurda forms` (with `in ` before compounds, three signums plus `and N more` when there are many, and the Rundata attribution at the end), and print `attested` or `reconstructed` on the `Runes:` line of `wurda entry`.
  6. Keep all public Rust types and JSON field sets unchanged; only label values change.
- **Reason:** Generated inflections and reconstructed headword spellings should never claim direct epigraphic attestation. On the released packs, attested paradigm forms drop from `1,800` to `0`, and attested headword rune lines drop from `75` to `18` (`after`, `aljamarkiz`, `alu`, `an`, `arbiją`, `ek`, `hagustaldaz`, `hlaiwą`, `hrōzaz`, `laukaz`, `līną`, `rūnō`, `stainaz`, `wakraz`, `was`, `þar`, `þat`, `þewaz`).
- **Spec section:** [docs/spec.md](spec.md), [docs/book/src/cli-guide.md](book/src/cli-guide.md), [docs/book/src/sdk.md](book/src/sdk.md)

## 2026-12-22: Export `metre` and `metres` from `wurda-wasm` under a 600,000 B gzip ceiling

- **Question:** Exporting `metre(req)` and `metres()` from `wurda-wasm` brings `wurda_wasm_bg.wasm` past the previous `548,000 B` `gzip -9` gate and `550,000 B` ceiling. Should `wurda-wasm` run `wasm-opt`, omit the exports, or raise the gate under a higher approved ceiling?
- **Options:**
  1. Run `wasm-opt` (`-Oz` or `-O2`) to shrink the binary.
  2. Omit `metre` and `metres` from `wurda-wasm`.
  3. Raise the `gzip -9` gate only as far as needed (rounded up to the next `5,000 B`) within a higher ceiling approved by the maintainer.
- **Choice:** Export `metre` and `metres` from `wurda-wasm` without `wasm-opt`, and raise the `wurda_wasm_bg.wasm` `gzip -9` gate in `.github/workflows/budgets.yml` from `548,000 B` to `585,000 B`, within the `600,000 B` ceiling approved by the maintainer on 22 December 2026. Keep the `wurda-wasm-probe` gate unchanged at `500,000 B`.
- **Reason:** Measurements on Rust `1.100.1`:
  - `wurda-wasm-probe.wasm`: `1,269,679 B` raw / `469,738 B` gzip `-9` locally (`30,262 B` below the `500,000 B` gate).
  - `wurda_wasm_bg.wasm`: `1,753,466 B` raw / `545,371 B` gzip `-9` before -> `1,853,586 B` raw / `578,177 B` gzip `-9` locally after merging the spelling-label changes (pre-merge Linux CI measured `1,854,044 B` raw / `579,864 B` gzip `-9`). Rounding the Linux CI reference up to the next `5,000 B` gives `585,000 B`, leaving `15,000 B` below the approved `600,000 B` ceiling.
  - `wasm-opt` is not used because `-Oz` and `-O2` cut the raw size but raise the gzipped size to about `640,000 B`.
- **Spec section:** [docs/budgets.md](budgets.md), [wasm/README.md](../wasm/README.md)

## 2026-12-23: Release all six metres without metre review status and align CLI metre labels

- **Question:** Whether to release *dróttkvætt* alongside the other five metres in `wurda 0.5.0` without a "Rules under review" status, and how CLI human output should display verdicts and an allowed missing odd-line *dróttkvætt* half rhyme.
- **Options:**
  1. Keep *dróttkvætt* marked `review = "pending"` and held back from release.
  2. Mark *dróttkvætt* as `checked` without consulting Gade (1995) and Myrvoll (2016).
  3. Remove the metre review status (`MetreReviewStatus`, `review`, `review_note`) completely before the first release of the metre checker, keep all rule citations (and note in `wurda-prosody/docs/verse.md` that Gade 1995 and Myrvoll 2016 were not consulted), and align CLI human wording with the web page.
- **Choice:** Option 3. Switch `wurda` to `wurda-prosody = "0.2.0"` from crates.io (removing the `allow-git` line from `deny.toml`). Remove `MetreReviewStatus` and the `review`/`review_note` fields from `MetreListItem`, `MetreCheckItem`, `schemas/cli/envelope.schema.json`, `wasm/types.d.ts`, CLI output, vectors, tests, and docs (leaving dictionary `ReviewStatus` and `ReviewInfo` unchanged). In human CLI output (`src/cli/metre.rs`), print verdicts as `Fits`, `Close`, `Does not fit`, and `Cannot tell` (keeping snake_case values in JSON), and print `missing_odd_line_rhyme` as `[allowed (missing)]` instead of `[pass]`.
- **Reason:** The maintainer decided on 23 December 2026 to release all six metres now with no "Rules under review" note for *dróttkvætt*. Removing the unused status avoids misstating that Gade (1995) and Myrvoll (2016) were consulted. Matching the web page wording removes confusing `[pass]` and snake_case labels from human CLI output without changing JSON values.
- **Spec section:** [docs/book/src/metre.md](book/src/metre.md), [docs/book/src/cli-guide.md](book/src/cli-guide.md)

## 2026-12-24: Raise `wurda-wasm` gzip size gate from 585,000 B to 595,000 B for descendant language names and `roman` spellings

- **Question:** Moving the Wiktionary language name table (`src/language-names.tsv`, `3,313 B` gzip) and descendant variant-merging helpers into the library for every binding, alongside `wurda-lexicon 0.3.0` section `18` (`roman` spellings) and the `descendants` / `languageNames` exports, pushes `wurda_wasm_bg.wasm` past the `585,000 B` `gzip -9` gate while staying within the maintainer's approved `600,000 B` ceiling.
- **Options:** Keep the `585,000 B` gate by withholding language names from `wurda-wasm`, or raise the gate to `595,000 B` (rounding ~`590,200 B` projected Linux CI up to the next `5,000 B`, leaving `5,000 B` below the `600,000 B` ceiling).
- **Choice:** Keep `descendants` and `languageNames` in every binding including `wurda-wasm`, keep `OnceLock<BTreeMap>` in `src/descendants.rs` (smaller and faster than rebuilding without `OnceLock`), and raise the `wurda_wasm_bg.wasm` `gzip -9` gate in `.github/workflows/budgets.yml` from `585,000 B` to `595,000 B`. Keep the `wurda-wasm-probe` gate unchanged at `500,000 B`.
- **Reason:** Local Apple Silicon measurements on Rust `1.100.1`:
  - `wurda-wasm-probe.wasm`: `1,277,332 B` raw / `472,216 B` gzip `-9` (`27,784 B` below the `500,000 B` gate).
  - `wurda_wasm_bg.wasm`: `1,886,201 B` raw / `588,263 B` gzip `-9` (`+10,086 B` gzip over the `578,177 B` baseline; removing `OnceLock` measured larger at `589,240 B` gzip).
  - Even without `wasm` wrapper exports, `wurda-lexicon 0.3.0` plus `language-names.tsv` puts Linux CI above `585,000 B`, so `595,000 B` is the tightest `5,000 B`-rounded gate that ships full library parity within the `600,000 B` ceiling.
- **Spec section:** [docs/budgets.md](budgets.md), [docs/spec.md](spec.md)

## 2026-12-24: Younger Futhark variants, shared rune keys, packless Old Norse reading, and `599,000 B` wasm gate

- **Question:** Adding Old Norse (`non`) and three Younger Futhark variants (`long-branch`, `short-twig`, and `staveless`) to `wurda` requires decisions on the default variant, staveless Unicode code points, shared rune-key storage, packless Old Norse reading behavior, and the `wurda_wasm_bg.wasm` gzip gate.
- **Options:**
  1. Treat staveless as a separate Unicode script or omit it; give each variant its own rune-key namespace; return an error on packless `read --lang non`; keep the `595,000 B` wasm gate.
  2. Default Old Norse to long-branch, use BabelStone Runic Staveless code points with a `font_required` warning, share one `key_family` across all three variants, allow packless `read` for Old Norse with a `rule_note` warning, and raise the `wurda_wasm_bg.wasm` gate to `599,000 B` (strictly under the approved `600,000 B` ceiling).
- **Choice:** Option 2.
  1. **Default variant:** Keep `elder-futhark` and `gem-pro.elder-futhark` first in every list so existing consumers (`wurda-web`, `wurda-swift`) do not change behavior. For Old Norse (`non`), `non.younger-futhark.long-branch` is the default solely as a display choice because it needs no special font, not as a claim about historical prevalence.
  2. **Staveless code points:** Unicode has no separate code points for staveless (Hälsinge) runes (L2/24-129). `younger-futhark.staveless` uses Younger Futhark code points matching BabelStone Runic Staveless v. 3.002 (SIL OFL 1.1), mapping `m` to `U+16D8` and `R` to `U+16E6`, and attaches `font_note` on `ScriptSummary` plus a `WarningKind::FontRequired` warning on write output. Bare runes matching short-twig read as short-twig unless staveless is requested explicitly.
  3. **Shared rune keys:** All three Younger Futhark orthographies declare `key_family = "younger-futhark"` (surfaced as optional `key_family` on `ProfileSummary`), so all three share one rune-key namespace (`younger-futhark@1:<transliteration>`) and future Old Norse lexicon packs do not duplicate keys per variant. Proto-Germanic keys remain byte-for-byte unchanged (`elder-futhark.early@1:<transliteration>`). `Core::open` checks orthography major-version disabling against `key_namespace()`.
  4. **Packless Old Norse `read`:** Allow `wurda read` without a pack for `--lang non` or `--pairing non.*`, and emit `WarningKind::RuleNote` (`"No Old Norse words are installed; showing transliteration and unverified expansions."`) whenever no `non` pack is loaded.
  5. **Wasm size gate:** After optimizing `wurda-alphabet`'s reader and deduplicating optional metadata across variant TOMLs, local Apple Silicon sizes are `1,311,381 B` raw / `479,656 B` gzip `-9` for `wurda-wasm-probe.wasm` (`+7,440 B` vs v0.6.0 `472,216 B`) and `1,917,488 B` raw / `596,375 B` gzip `-9` for `wurda_wasm_bg.wasm` (`+8,112 B` vs v0.6.0 `588,263 B`). Raise the `wurda_wasm_bg.wasm` CI gate in `.github/workflows/budgets.yml` from `595,000 B` to `599,000 B`, within the `600,000 B` ceiling approved by the maintainer on 22 December 2026. Keep the `wurda-wasm-probe` gate unchanged at `500,000 B`.
- **Reason:** Delivers all three Younger Futhark variants with one shared rune-key namespace, transparent font/dictionary warnings, and unchanged Proto-Germanic behavior while remaining inside the approved `600,000 B` ceiling.
- **Spec section:** [docs/budgets.md](budgets.md), [docs/book/src/cli-guide.md](book/src/cli-guide.md), [docs/book/src/sdk.md](book/src/sdk.md)

## 2026-12-24: Raise `wurda-wasm` ceiling to 700,000 B gzip and `wurda-wasm-probe` ceiling to 600,000 B gzip for Old Norse support

- **Question:** Adding Old Norse morphology tables, Format 2.3 (`ENTRY_META` / `CROSS_LINKS`) reading, on-demand Zoega inflection, bidirectional cross-links, and the Stage 0 Younger Futhark rule corrections pushes `wurda_wasm_bg.wasm` above the previous `600,000 B` ceiling and `wurda-wasm-probe.wasm` above `500,000 B`.
- **Choice:** Per the maintainer's 24 December 2026 Stage 2 decision: `wurda_wasm_bg.wasm` ceiling rises from `600,000 B` to `700,000 B` `gzip -9` (with optimization required before raising past `660,000 B`), and `wurda-wasm-probe.wasm` (which bundles the same engines) may rise by the same `+100,000 B` delta from `500,000 B` to `600,000 B` `gzip -9`.
  1. Raise `.github/workflows/budgets.yml` gate on `wurda_wasm_bg.wasm` from `599,000 B` to `630,000 B` (measured `2,014,570 B` raw / `619,266 B` `gzip -9` locally on Apple Silicon; `2,003,071 B` raw / `619,514 B` `gzip -9` on Linux CI; `+22,891 B` local / `+21,691 B` Linux CI over Stage 1 `596,375 B` / `597,823 B`). Leaves `30,000 B` below the `660,000 B` optimization threshold and `70,000 B` below the `700,000 B` ceiling for medieval runes.
  2. Raise `examples/budget_bench.rs` gate on `wurda-wasm-probe.wasm` from `500,000 B` to `530,000 B` (measured `1,407,056 B` raw / `510,527 B` `gzip -9` locally; `1,412,493 B` raw / `512,039 B` `gzip -9` on Linux CI; `+30,871 B` local / `+32,380 B` Linux CI over Stage 1 `479,656 B` / `479,659 B`). Leaves `70,000 B` below the `600,000 B` ceiling.
- **Reason:** The Old Norse tables remain compiled into the engine in one file without splitting or omitting features, both stepped CI gates leave room for medieval runes, and [docs/architecture.md](architecture.md) and [docs/budgets.md](budgets.md) are updated to match.
- **Spec section:** [docs/architecture.md](architecture.md) (Non-functional), [docs/budgets.md](budgets.md), [docs/book/src/cli-guide.md](book/src/cli-guide.md), [docs/book/src/sdk.md](book/src/sdk.md)

## 2026-12-25: Gothic, and verses that attest forms

- **Question:** Gothic has a script of its own and a long text. How do people type it, when is a form in a table attested, and how much may the browser engine grow?
- **Choice:**
  1. The Gothic alphabet is the default script. `entry` shows the Elder Futhark spelling beside it and names it a convention.
  2. A form in a table is attested when the Gothic Bible has its spelling and no other word of the pack shares it (maintainer decision). The rule holds for packs with a text, so Proto-Germanic and Old Norse keep theirs. The rendering of a headword is attested in the Gothic alphabet only, never in runes.
  3. `th` and `hw` are read as one letter only where a word is written, and the dictionary decides first. Search already treats them alike.
  4. All of this comes from `languages.rs` and the pack. Gothic adds no test for a language code to the operations. Some older checks for Old Norse are still there.
  5. The gates stay as they were in `0.8.0`. Gothic adds `17,199 B` to `wurda_wasm_bg.wasm` (`658,919 B` `gzip -9` on Linux after `wasm-opt`), of the `25,000 B` agreed for it.
- **Spec section:** [docs/budgets.md](budgets.md), [docs/book/src/cli-guide.md](book/src/cli-guide.md), [docs/book/src/sdk.md](book/src/sdk.md)

## 2026-12-25: Old English, two dictionaries in one pack, and the wasm gates

- **Question:** How Old English words from two dictionaries are shown, how people type them, where tables come from, and how much the browser engine may grow.
- **Choice:**
  1. One pack holds Wiktionary and Clark Hall (1916), with a limit of 7 MB for Old English only (maintainer decision). Every word and sense names its source.
  2. Spellings that a dictionary gives for the same word are not entries. They lead to the entry, which lists them in `other_spellings`. Only Old English shows them: Gothic packs also keep abbreviations (`gþ` for `guþ`) and inflected forms as search spellings.
  3. `ð` and `ƿ` are read as `þ` and `w` by a setting in `languages.rs`. A hit for the respelled query comes first on equal scores, because `ðing` would otherwise find *dung* (also spelled *ding*) before *þing*.
  4. A word that only Clark Hall has gets a table when its last part or its ending gives a safe class. The forms are made on demand and not stored.
  5. In verse, the dictionary tells which words begin with an unstressed prefix. This is on for Old English only, so Proto-Germanic results do not change.
  6. The browser engine is `671,042 B` `gzip -9` with Old English, `12,123 B` more than with Gothic. It already uses the copy of `unicode-normalization` without compatibility tables and `wasm-opt`, so the gate rises from `660,000 B` to `675,000 B`. The ceiling stays `700,000 B` (maintainer decision of 2026-12-24).
- **Spec section:** [docs/budgets.md](budgets.md), [docs/book/src/cli-guide.md](book/src/cli-guide.md), [docs/book/src/sdk.md](book/src/sdk.md)

## 2026-12-26: Old Frisian meanings and the wasm gate

- **Question:** Most Old Frisian words have only a German meaning from a dictionary of 1840. How should the SDK and CLI show it, and how much may the browser engine grow?
- **Choice:**
  1. Keep German meanings as they are and name the language (`German: …`). An English meaning is preferred for previews. Nothing is translated.
  2. Further spellings use `other_spellings`, as for Old English.
  3. Make `labels::work_name` public, so that the CLI and apps show `Richthofen (1840)` and not a work key.
  4. No verse rules: no source for Old Frisian verse was checked, so `metre`, `alliterate`, and `rhyme` say that they are not available.
  5. The browser engine is `682,497 B` `gzip -9` with Old Frisian, `2,932 B` more than with Old English and the Old Norse search. The gates stay at `685,000 B` and `575,000 B` (probe, measured `572,727 B`), below the ceilings of `700,000 B` and `600,000 B` (maintainer decision of 2026-12-24).
- **Reason:** A reader sees where each meaning comes from, and no meaning is guessed.
- **Spec section:** [docs/budgets.md](budgets.md), [docs/book/src/sdk.md](book/src/sdk.md), [docs/book/src/cli-guide.md](book/src/cli-guide.md)

## 2026-12-25: Old Gutnish as a companion pack of Old Norse

- **Question:** How should words from Gotland's medieval law and saga appear, when Old Gutnish is close to Old Norse but not the same, and the Old Norse pack is almost at its size limit?
- **Options:**
  1. Add a separate language that the user has to choose.
  2. Merge the words into the Old Norse entries.
  3. Keep a small pack of its own that names the language it belongs beside, and show its words inside that language.
- **Choice:** Option 3. The pack's `TEXT_FORMS` section names the related language, the display names, and the inscription numbers of the same place, so the code has no rule for one particular language. A lookup in the related language answers with that language's own headwords first. Linked words are listed once, in `regional`, and not again in `cross_links`.
- **Reason:** The words stay visibly Gutnish, with their own meanings (*lamb* means a sheep) and their places, and no form is worked out by rule. An app can load the pack only when Old Norse is open, and everything works as before without it.
- **Runes:** Headwords are written with the Old Norse rules after a few sourced spelling changes. A headword with a sound that has no sourced rule is not written. The label is `attested` when an inscription of the same place carries a linked word in the same spelling, otherwise `reconstructed`.
- **Medieval runes:** The rule pack takes its defaults for *s* and *y* from Norway (ᛌ, ᛦ). The transliterations of Gotland's medieval inscriptions in Rundata have `s` (ᛋ) 832 times, `c` (ᛌ) 9 times, and `y` (ᚤ) 159 times, so Gutnish headwords get ᛋ and ᚤ. Which regional convention applies follows from the inscription numbers that the pack names.
- **Spec section:** [docs/book/src/sdk.md](book/src/sdk.md), [docs/book/src/cli-guide.md](book/src/cli-guide.md)

## 2026-12-25: Show inscription photo credits from an optional photo index

- **Question:** How the CLI and the bindings should show photos of inscriptions, when the photos are openly licensed files from several museums, each with its own creator and licence.
- **Options:**
  1. Put photos or photo credits inside the inscriptions pack.
  2. Put the lookup into `Core`, so that every binding carries it.
  3. Read a separate photo index (`photos.json`, format version 1, built in `wurda-inscriptions`) in the CLI, and let the web app and the Swift package read the same file themselves.
- **Choice:** Option 3. `wurda inscription` reads `--photos FILE`, or `inscription-photos.json` in the data directory, and prints the credit, licence and source link of each photo. JSON output gets an optional `photos` object keyed by inscription ID. The photos themselves are not shown in the terminal.
- **Reason:** Photos have other licences than the inscription data, so they must stay apart from the packs. The index is plain JSON, so the web app needs no engine code for it and `wurda_wasm_bg.wasm` does not grow. Existing JSON output does not change when no index is present.
- **Spec section:** [docs/book/src/cli-guide.md](book/src/cli-guide.md)
