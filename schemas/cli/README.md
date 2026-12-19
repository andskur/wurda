# Wurda CLI JSON Schemas

All `wurda --json` invocations emit a single canonical envelope defined by
[envelope.schema.json](envelope.schema.json) (JSON Schema Draft 2020-12).

## Envelope

- `format`: Always `1`.
- `wurda`: Crate version string (for example `"0.1.0"`).
- `command`: Command string (for example `"search"`, `"forms"`, `"data extract"`, `"build lexicon"`, `"vectors check"`).
- `ok`: `true` on success, `false` on error.
- `result`: Command payload when `ok` is `true`, otherwise `null`.
- `error`: Typed `WurdaError` object (`{ code, message, details }`) when `ok` is `false`, otherwise `null`.

## Exit Codes

- `0`: Success (including empty `search`, `analyse`, `alliterate`, or `rhyme` hits).
- `2`: CLI usage error (`clap` parse failure or out-of-range numeric flags).
- `3`: Input or lookup error (`invalid_input`, `input_too_long`, `not_found`, `retired`, `lemma_class_mismatch`, `missing_stems`, unknown language/pairing/script/character, unmapped input/sound).
- `4`: Data or missing-file error (`pack`, `rule_pack`, `table_pack`, `duplicate_language`, `not_available`, missing pack directory or input file).
- `5`: Authoring build or validation error (`build_failed`, `validation_failed`, including conformance vector drift).
- `6`: Cryptographic signature, manifest, or hash verification error (`signature`, `manifest`, `incompatible`, `pack_hash`, and `pack` with `details.pack_code: "pack_hash"`).

## Commands Covered

- User (`cli`): `search`, `entry`, `forms`, `analyse`, `alliterate`, `rhyme`, `write`, `read`, `translit`, `scripts`, `profiles`, `info`.
- Bindings (`wurda-wasm`): all user commands above plus `pairings`, `etymology`, and `verify_release`.
- Authoring (`authoring`): `data extract`, `data install`, `build lexicon`, `validate`, `diff`, `sign`, `verify`, `vectors generate`, `vectors check`.

## Regenerating Fixture Packs and Vectors

Conformance vector files are trusted inputs to `wurda vectors check`. For `cli.run` cases, the runner validates command subcommands against the allowed `wurda` CLI surface and rejects absolute paths and `..` path traversal before spawning the CLI binary.

To regenerate `tests/vectors/*.json` deterministically from `tests/fixture/` and `tests/vectors/cases/`:

1. Run `cargo test --all-features --test conformance_vectors regenerate_vectors -- --ignored --nocapture` (or build `wurda` with `--all-features`, extract/compress `tests/fixture/gem-pro-subset.jsonl` to a temporary `.jsonl.zst`, run `wurda build lexicon --preview --data-version 2026.10.01-1 --build-date 2026-10-30`, and run `wurda --pack <pack.wpk> vectors generate tests/vectors/cases --out tests/vectors`).
2. Verify zero drift with `cargo test --test conformance_vectors --all-features`.
