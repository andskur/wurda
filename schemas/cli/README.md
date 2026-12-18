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

- `0`: Success (including empty `search` or `analyse` hits).
- `2`: CLI usage error (`clap` parse failure or out-of-range numeric flags).
- `3`: Input or lookup error (`invalid_input`, `input_too_long`, `not_found`, `retired`, unknown language/pairing/script/character, unmapped input/sound).
- `4`: Data or missing-file error (`pack`, `rule_pack`, `table_pack`, `duplicate_language`, `not_available`, missing pack directory or input file).
- `5`: Authoring build or validation error (`build_failed`, `validation_failed`, including conformance vector drift).
- `6`: Cryptographic signature, manifest, or hash verification error (`signature`, `manifest`, `incompatible`, `pack_hash`).

## Commands Covered

- User (`cli`): `search`, `entry`, `forms`, `analyse`, `write`, `read`, `translit`, `scripts`, `profiles`, `info`.
- Authoring (`authoring`): `data extract`, `data install`, `build lexicon`, `validate`, `diff`, `sign`, `verify`, `vectors generate`, `vectors check`.
