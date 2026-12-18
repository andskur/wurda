# wurda

`wurda` is the Rust SDK facade and command-line interface for the Wurda open core, combining historical script rendering, morphological inflection and analysis, and lexicon search for old Germanic languages (starting with Proto-Germanic and Elder Futhark).

The name comes from Proto-Germanic `*wurdą` ("word").

## Repositories

Wurda is organized across six repositories:

| Repository | Role | Licence |
| --- | --- | --- |
| `wurda` (this repo) | Core SDK facade (`Core`), `wurda` CLI, JSON Schemas, conformance suite, mdBook docs | MPL-2.0 |
| `wurda-alphabet` | Historical script, phonology, orthography, transliteration, and runic reading engine | MPL-2.0 |
| `wurda-morphology` | Paradigm generation and morphological analysis engine | MPL-2.0 |
| `wurda-lexicon` | Binary `.wpk` pack reader, release manifest verifier, and pack builder | MPL-2.0 |
| `wurda-lexicon-data` | Pinned Wiktionary extract configuration, permanent entry IDs, and curated YAML layer | CC BY-SA 4.0 |
| `wurda-ci` | Shared GitHub Actions Rust, wasm32, deny/audit, and conformance workflows | MPL-2.0 |

## Crate Features

- Default (`default = []`): Pure-Rust `Core` library with no I/O, no network access, no clock reads, no randomness, and no `unsafe`. Builds cleanly for `wasm32-unknown-unknown`.
- `cli`: Enables the `wurda` command-line binary (`clap`, `directories`, `serde_json`) for dictionary lookup and runic operations (`search`, `entry`, `forms`, `analyse`, `write`, `read`, `translit`, `scripts`, `profiles`, `info`).
- `authoring`: Extends `cli` with data-pipeline, signing, and conformance subcommands (`data extract`, `data install`, `build lexicon`, `validate`, `diff`, `sign`, `verify`, `vectors generate`, `vectors check`).

## Quickstart

Build the CLI with user commands only:

```sh
cargo build --features cli
```

Build the full CLI including authoring and release tools:

```sh
cargo build --features authoring
```

Try packless runic commands right away:

```sh
cargo run --features cli -- write hundaz
cargo run --features cli -- translit ᚺᛁᛚᛞᛁᛉ
cargo run --features cli -- scripts
```

Check the `wasm32-unknown-unknown` library target and test suites:

```sh
cargo check --no-default-features --target wasm32-unknown-unknown
cargo test --no-default-features
cargo test --features cli
cargo test --all-features
```

## Documentation

- Documentation source book: [docs/book/src/SUMMARY.md](docs/book/src/SUMMARY.md)
- CLI Guide (all 19 commands): [docs/book/src/cli-guide.md](docs/book/src/cli-guide.md)
- SDK Guide (`Core`): [docs/book/src/sdk.md](docs/book/src/sdk.md)
- Installation and Data Packs: [docs/book/src/install.md](docs/book/src/install.md)
- Attribution and Licences: [docs/book/src/attribution-and-licenses.md](docs/book/src/attribution-and-licenses.md)
- Technical Spec and Architecture: [docs/spec.md](docs/spec.md), [docs/architecture.md](docs/architecture.md), [docs/decisions.md](docs/decisions.md)
- CLI JSON Envelope Schema: [schemas/cli/envelope.schema.json](schemas/cli/envelope.schema.json)

## Licensing

- Source code in `wurda` is licensed under the Mozilla Public License, version 2.0 ([LICENSE](LICENSE)).
- Wiktionary-derived lexicon fixtures and `.wpk` data packs are licensed under CC BY-SA 4.0 (see [tests/fixture/LICENSE](tests/fixture/LICENSE) and [tests/fixture/ATTRIBUTION.md](tests/fixture/ATTRIBUTION.md)).
