# wurda

Wurda is the Rust SDK facade and command-line tool for old Germanic languages and their historical scripts. It combines Elder Futhark, Younger Futhark (long-branch, short-twig, and staveless), and medieval runes with Proto-Germanic, Old Norse, and Old Gutnish inflection, analysis, and signed lexicon and inscription search in one pure-Rust core that runs natively, in WebAssembly, and across mobile bindings.

The name comes from Proto-Germanic *wurdą* ("word").

Try the dictionary and runic tools in your browser at [app.wurda.net](https://app.wurda.net).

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

Old Norse example captured with the released `wurda 0.8.0` CLI and signed `wurda-lexicon-non-2026.12.25-4.wpk`:

```sh
$ wurda write non/konungr-1
ᚴᚢᚾᚢᚴᛦ (non/konungr-1)   kunukR   reconstructed, no inscriptions checked yet

Variants
  Younger Futhark, long-branch                  ᚴᚢᚾᚢᚴᛦ    kunukR
  Younger Futhark, short-twig                   ᚴᚢᚿᚢᚴᛧ    kunukR
  Younger Futhark, staveless (Hälsinge runes)   ᚴᚢᚿᚢᚴᛦ    kunukR
  Medieval runes                                ᚴᚮᚿᚢᚿᚵᚱ   konungr
```

Old Frisian example captured with the `wurda 0.12.0` CLI and signed `wurda-lexicon-ofs-2026.12.26-1.wpk`:

```sh
$ wurda --lang ofs write kening
ᚳᛖᚾᛁᛝ   ceniŋ   reconstructed, no inscriptions checked yet

Trace
  k e n i n g   sounds from kening
  ffu.ng        n g -> ᛝ (ng is written with one rune (ing))
  ᚳ ᛖ ᚾ ᛁ ᛝ     letters

Alternative
  ᚳᛖᚾᛁᚾᚷ   cening   with ng two (ffu.ng-two)

Basis: Old Frisian in the Anglo-Saxon futhorc: This rendering is a convention of Wurda. Pairing ofs.anglo-frisian-futhorc, profiles 1.0.0.
```

## Status and Licence

- **Status:** `0.17.0` published on crates.io and GitHub Releases (`wurda-pronounce 0.1.0` using `wurda-alphabet 0.7.0`, `wurda-speak 0.2.0`; core crates `wurda-alphabet 0.6.0`, `wurda-morphology 0.6.0`, `wurda-lexicon 0.9.0`, `wurda-lexicon-builder 0.9.0`, `wurda-prosody 0.3.0`; makes `wurda speak` faster and quieter with verification records, parallel model loading, a 50 MB saved audio cache, and a short speak line). The normal prebuilt download does not include `wurda speak`; speaking needs `cargo install wurda --features speak` and does not work on Intel Macs without your own ONNX Runtime via `ORT_LIB_PATH` (on Linux, GCC 13+ / newer `libstdc++` is required, for example Ubuntu 24.04). Signed releases are live for Proto-Germanic (`2026.10.01-3`), Proto-Norse (`2026.12.20-1`), continental inscriptions (`2026.12.27-1`), Old Norse (`non-2026.12.25-4`), Old Gutnish (`gmq-ogt-2026.12.25-4`), Gothic (`got-2026.12.26-1`, without Bible verses), Old English (`ang-2026.12.26-1`, Wiktionary and Clark Hall 1916), Old English finds (`2026.12.26-1`), Old Frisian (`ofs-2026.12.26-1`, Wiktionary, Richthofen 1840, and Wiktionary family trees), Viking Age (`viking-age-2026.12.25-4`), medieval (`medieval-2026.12.25-4`), Gotland medieval (`gotland-medieval-2026.12.25-4`), pronunciation data (`pronunciation-2026.12.30-1`), and the voice pack (`voice-free-man-2-2026.12.3`).
- **Licence:** Source code in `wurda` is licensed under the Mozilla Public License, version 2.0 ([LICENSE](LICENSE)). Wiktionary-derived lexicon data is under CC BY-SA 4.0; Zoëga's *A Concise Dictionary of Old Icelandic* (1910 book) is in the public domain with no licence stated for the digital text; Old Gutnish text is from Hugo Pipping (1905-1907, public domain) with English meanings under CC BY-SA 4.0; inscription packs are under ODbL 1.0 and DbCL 1.0. Bindrune counts in `data/bindrunes.tsv` are own counts from Samnordisk runtextdatabas (Rundata, Uppsala University, 2014 text file), licensed under ODbL 1.0 and excluded from the MPL-2.0 code licence (see [data/ATTRIBUTION.md](data/ATTRIBUTION.md)).

## Install

Install the CLI from crates.io, download signed data packs with their `.minisig` files, and install them with `wurda data install`:

```sh
cargo install wurda --features cli --locked

# Proto-Germanic lexicon and Proto-Norse inscriptions
curl -fLO https://github.com/wurdanet/wurda-lexicon-data/releases/download/2026.10.01-3/wurda-lexicon-gem-pro-2026.10.01-3.wpk
curl -fLO https://github.com/wurdanet/wurda-lexicon-data/releases/download/2026.10.01-3/wurda-lexicon-gem-pro-2026.10.01-3.wpk.minisig
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk.minisig

# Old Norse lexicon, Old Gutnish word list, and Viking Age / medieval / Gotland inscriptions
curl -fLO https://github.com/wurdanet/wurda-lexicon-data/releases/download/non-2026.12.25-4/wurda-lexicon-non-2026.12.25-4.wpk
curl -fLO https://github.com/wurdanet/wurda-lexicon-data/releases/download/non-2026.12.25-4/wurda-lexicon-non-2026.12.25-4.wpk.minisig
curl -fLO https://github.com/wurdanet/wurda-lexicon-data/releases/download/gmq-ogt-2026.12.25-4/wurda-lexicon-gmq-ogt-2026.12.25-4.wpk
curl -fLO https://github.com/wurdanet/wurda-lexicon-data/releases/download/gmq-ogt-2026.12.25-4/wurda-lexicon-gmq-ogt-2026.12.25-4.wpk.minisig
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/viking-age-2026.12.25-4/wurda-inscriptions-viking-age-2026.12.25-4.wpk
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/viking-age-2026.12.25-4/wurda-inscriptions-viking-age-2026.12.25-4.wpk.minisig
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/medieval-2026.12.25-4/wurda-inscriptions-medieval-2026.12.25-4.wpk
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/medieval-2026.12.25-4/wurda-inscriptions-medieval-2026.12.25-4.wpk.minisig
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/gotland-medieval-2026.12.25-4/wurda-inscriptions-gotland-medieval-2026.12.25-4.wpk
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/gotland-medieval-2026.12.25-4/wurda-inscriptions-gotland-medieval-2026.12.25-4.wpk.minisig

# Old Frisian lexicon
curl -fLO https://github.com/wurdanet/wurda-lexicon-data/releases/download/ofs-2026.12.26-1/wurda-lexicon-ofs-2026.12.26-1.wpk
curl -fLO https://github.com/wurdanet/wurda-lexicon-data/releases/download/ofs-2026.12.26-1/wurda-lexicon-ofs-2026.12.26-1.wpk.minisig

wurda data install wurda-lexicon-gem-pro-2026.10.01-3.wpk
wurda data install wurda-inscriptions-2026.12.20-1.wpk
wurda data install wurda-lexicon-non-2026.12.25-4.wpk
wurda data install wurda-lexicon-gmq-ogt-2026.12.25-4.wpk
wurda data install wurda-inscriptions-viking-age-2026.12.25-4.wpk
wurda data install wurda-inscriptions-medieval-2026.12.25-4.wpk
wurda data install wurda-inscriptions-gotland-medieval-2026.12.25-4.wpk
wurda data install wurda-lexicon-ofs-2026.12.26-1.wpk
```

As a manual fallback, copy each `.wpk` file and its `.minisig` file directly into the platform data directory (`~/.local/share/wurda` on Linux, `~/Library/Application Support/wurda` on macOS, `%APPDATA%\wurda` on Windows), or into `WURDA_DATA`.

You can also run packless runic and metadata commands (`write`, `translit`, `scripts`, `profiles`, `info`, `read --pairing none`, and `read --lang non`) without installing a data pack. See [Get the data](https://wurda.net/docs/start/data/) for pack discovery paths and signature verification details.

## Building from source

Engine dependencies resolve from `crates.io`:

```sh
git clone https://github.com/wurdanet/wurda.git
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
| `wurda` (this repo) | Core SDK facade, CLI, JSON Schemas, conformance suite | MPL-2.0 |
| `wurda-alphabet` | Historical script, phonology, orthography, transliteration, and runic reading engine | MPL-2.0 |
| `wurda-morphology` | Paradigm generation and morphological analysis engine | MPL-2.0 |
| `wurda-lexicon` | Binary `.wpk` pack reader, release manifest verifier, and pack builder | MPL-2.0 |
| `wurda-prosody` | Alliteration and internal rhyme (prosody) engine | MPL-2.0 |
| `wurda-voice` | Pronunciation rules (`wurda-pronounce`) and offline speech synthesis (`wurda-speak`) | MPL-2.0 |
| `wurda-lexicon-data` | Pinned Wiktionary extract configuration, permanent entry IDs, and curated YAML layer | CC BY-SA 4.0 |
| `wurda-ci` | Shared GitHub Actions workflows | MPL-2.0 |

Crate features:

- Default (`default = []`): Pure-Rust SDK library with zero runtime I/O, network, clock, randomness, or `unsafe` code; builds for `wasm32-unknown-unknown`.
- `cli`: Enables the `wurda` command-line binary (`search`, `entry`, `forms`, `analyse`, `compare`, `attests`, `inscription`, `name`, `alliterate`, `rhyme`, `metre`, `write`, `read`, `translit`, `pronounce`, `scripts`, `profiles`, `info`, `data install`, `data install-voice`).
- `speak`: Extends `cli` with offline speech synthesis (`wurda speak`) and resumable HTTPS voice pack downloads. The normal prebuilt download does not include `wurda speak`; install it with `cargo install wurda --features speak`. It does not work on Intel Macs (`x86_64-apple-darwin`) without supplying your own ONNX Runtime via `ORT_LIB_PATH`.
- `authoring`: Extends `cli` with data-pipeline, signing, and conformance subcommands (`data extract`, `build lexicon`, `build inscriptions`, `validate`, `diff`, `sign`, `verify`, `vectors generate`, `vectors check`).

## Documentation

- Web app: [app.wurda.net](https://app.wurda.net)
- Documentation: [wurda.net/docs](https://wurda.net/docs/)
- Attribution and licences: [wurda.net/docs/about/licences](https://wurda.net/docs/about/licences/)
- Architecture, specs, decisions, and budgets: [docs/architecture.md](docs/architecture.md), [docs/spec.md](docs/spec.md), [docs/decisions.md](docs/decisions.md), [docs/budgets.md](docs/budgets.md)
- Release preparation: [CHANGELOG.md](CHANGELOG.md), [docs/release-checklist.md](docs/release-checklist.md), [docs/release-notes-v0.4.2.md](docs/release-notes-v0.4.2.md)
- CLI JSON envelope schema: [schemas/cli/envelope.schema.json](schemas/cli/envelope.schema.json)
