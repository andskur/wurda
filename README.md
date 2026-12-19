# wurda

Wurda is the Rust SDK facade and command-line tool for old Germanic languages and their historical scripts. It combines Elder Futhark runic writing, reading, and transliteration with Proto-Germanic morphological inflection, analysis, and signed lexicon search in one pure-Rust core that runs natively, in WebAssembly, and across future mobile bindings.

The name comes from Proto-Germanic *wurdą* ("word").

## Example

Try writing a reconstructed Proto-Germanic word into Elder Futhark with the CLI (no lexicon pack required for text writing):

```sh
$ wurda write hundaz
ᚺᚢᛞᚨᛉ   hudaz   reconstructed, no inscriptions checked yet

Trace
  x u n d a z      sounds from hundaz
  eld.nasal-stop   n before d is not written
  eld.z            z is written ᛉ; it never starts a word
  ᚺ ᚢ ᛞ ᚨ ᛉ        letters

Alternative
  ᚺᚢᚾᛞᚨᛉ   hundaz   with the nasal written (eld.nasal-stop-written)

Basis: Proto-Germanic in Elder Futhark, a convention based on inscriptions of the 2nd to 5th century. Pairing gem-pro.elder-futhark, profiles 1.0.0.
```

## Status and Licence

- **Status:** v0.1, pre-release (Milestone 0 and Milestone 1 complete; crates and signed `2026.10.01-1` data release not yet published).
- **Licence:** Source code in `wurda` is licensed under the Mozilla Public License, version 2.0 ([LICENSE](LICENSE)). Wiktionary-derived lexicon fixtures and data packs are licensed under CC BY-SA 4.0 (see [tests/fixture/LICENSE](tests/fixture/LICENSE) and [tests/fixture/ATTRIBUTION.md](tests/fixture/ATTRIBUTION.md)).

## Install

Once v0.1 crates and signed data releases are published to crates.io and GitHub Releases:

```sh
cargo install wurda --features cli
wurda data install path/to/wurda-lexicon-gem-pro-2026.10.01-1.wpk
```

You can also run packless runic and metadata commands (`write`, `translit`, `scripts`, `profiles`, `info`, and `read --pairing none`) without installing a data pack. See [Installation and Data Packs](docs/book/src/install.md) for pack discovery paths and signature verification details.

## Building from source

During pre-release development, `Cargo.toml` references the sibling engine crates via relative path dependencies (`../wurda-alphabet`, `../wurda-morphology`, `../wurda-lexicon`, `../wurda-prosody`). Clone all five repositories into the same parent directory and check out the sibling commits pinned in [ci.yml](.github/workflows/ci.yml):

```sh
git clone https://github.com/andskur/wurda.git
git clone https://github.com/andskur/wurda-alphabet.git
git clone https://github.com/andskur/wurda-morphology.git
git clone https://github.com/andskur/wurda-lexicon.git
git clone https://github.com/andskur/wurda-prosody.git
git -C wurda-alphabet checkout ad68ca31cc801e2780edbc814ddc553ea5183132
git -C wurda-morphology checkout 55e021fdb6ff558ca2c02cf5b2a27ec571e5e051
git -C wurda-lexicon checkout d385473359d5e5bcdcb524548b698714d3eb9a0d
git -C wurda-prosody checkout 4e135bbf2b0c568c2460c1c8234a23cce3617ad0
cd wurda
cargo build --features cli
```

Build the full CLI including authoring and release tools:

```sh
cargo build --features authoring
```

Try packless runic commands and run the wasm32 check and test suites:

```sh
cargo run --features cli -- write hundaz
cargo run --features cli -- translit ᚺᛁᛚᛞᛁᛉ
cargo check --no-default-features --target wasm32-unknown-unknown
cargo test --workspace --all-features
```

## Repositories and Features

Wurda is organized across seven repositories:

| Repository | Role | Licence |
| --- | --- | --- |
| `wurda` (this repo) | Core SDK facade, CLI, JSON Schemas, conformance suite, mdBook docs | MPL-2.0 |
| `wurda-alphabet` | Historical script, phonology, orthography, transliteration, and runic reading engine | MPL-2.0 |
| `wurda-morphology` | Paradigm generation and morphological analysis engine | MPL-2.0 |
| `wurda-lexicon` | Binary `.wpk` pack reader, release manifest verifier, and pack builder | MPL-2.0 |
| `wurda-prosody` | Alliteration and internal rhyme (prosody) engine | MPL-2.0 |
| `wurda-lexicon-data` | Pinned Wiktionary extract configuration, permanent entry IDs, and curated YAML layer | CC BY-SA 4.0 |
| `wurda-ci` | Shared GitHub Actions workflows | MPL-2.0 |

Crate features:

- Default (`default = []`): Pure-Rust SDK library with zero runtime I/O, network, clock, randomness, or `unsafe` code; builds for `wasm32-unknown-unknown`.
- `cli`: Enables the `wurda` command-line binary (`search`, `entry`, `forms`, `analyse`, `alliterate`, `rhyme`, `write`, `read`, `translit`, `scripts`, `profiles`, `info`).
- `authoring`: Extends `cli` with data-pipeline, signing, and conformance subcommands (`data extract`, `data install`, `build lexicon`, `validate`, `diff`, `sign`, `verify`, `vectors generate`, `vectors check`).

## Documentation

- Documentation book: [docs/book/src/SUMMARY.md](docs/book/src/SUMMARY.md)
- CLI guide (all 21 commands): [docs/book/src/cli-guide.md](docs/book/src/cli-guide.md)
- SDK guide: [docs/book/src/sdk.md](docs/book/src/sdk.md)
- Installation and data packs: [docs/book/src/install.md](docs/book/src/install.md)
- Attribution and licences: [docs/book/src/attribution-and-licenses.md](docs/book/src/attribution-and-licenses.md)
- Architecture, specs, decisions, and budgets: [docs/architecture.md](docs/architecture.md), [docs/spec.md](docs/spec.md), [docs/decisions.md](docs/decisions.md), [docs/budgets.md](docs/budgets.md)
- Release preparation: [CHANGELOG.md](CHANGELOG.md), [docs/release-checklist.md](docs/release-checklist.md), [docs/release-notes-v0.1.md](docs/release-notes-v0.1.md)
- CLI JSON envelope schema: [schemas/cli/envelope.schema.json](schemas/cli/envelope.schema.json)
