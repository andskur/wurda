# Wurda: high-level architecture

Wurda, the open core for old Germanic languages and their scripts. High-level architecture and v0.1 as-built status.

# Summary

Wurda is the open core: four Rust engines, two open datasets and one SDK that together power dictionaries, runic writing and reading, prosody matching, and inscription browsing for old Germanic languages. Proto-Germanic comes first, written in Elder Futhark; Old Norse and Younger Futhark follow. The Alphabet engine writes, transliterates and reads historical scripts from rule files, the Morphology engine inflects and analyses words and builds names, the Lexicon reader searches a signed data pack built from Wiktionary and a reviewed curated layer, and the Prosody engine computes stressed syllables, staves, and rimes for alliteration and internal rhyme from per-language rule files. The Inscriptions corpus links real objects to dictionary entries, so every word and name is labelled attested or reconstructed. The engines are pure Rust with no network or file access, so one SDK runs the same code on the server, in the browser and on iOS and Android. The first build is the engines and the CLI; the Swift, Kotlin and wasm packages follow on the same code. There is no HTTP API for now; one can sit on top of the SDK later if a server-side consumer appears. The apps stay closed. Code is MPL-2.0, lexicon data CC BY-SA, and data from Rundata ODbL in its own package. The name comes from Proto-Germanic \*wurdą, "word". Decisions made during v0.1 implementation are recorded in [the decision log](decisions.md), and items still undecided are listed in [Open points](#open-points).

## Status (v0.1, as built)

Milestone 0 and Milestone 1 are complete and under pre-release verification across seven repositories:

- **Shipped per repository:**
  - `wurda-alphabet`: Elder Futhark script and sound rules, the `gem-pro.elder-futhark` profile, writing/reading/transliteration, compiled `WURDARP\0` rule pack, and golden/conformance tests.
  - `wurda-morphology`: Proto-Germanic paradigm tables (nouns, adjectives, verbs, pronouns), junction rules, generator and analyser, compiled `WURDATP\0` table pack, Wiktionary comparison checks, and conformance tests.
  - `wurda-lexicon`: `WURDAPK\0` format 2.0 builder and zero-`unsafe` reader (compact varint records, stride-32 string/etymology node tables, hash-consed shared descendant DAG, 32 KiB zstd block compression via `ruzstd`), FST search/form/gloss indexes, and Ed25519 minisign manifest verification.
  - `wurda-prosody`: Fourth engine ([docs/prosody.md](prosody.md)), providing pure alliteration (stave) and skaldic rhyme (hending) rules as per-language TOML data compiled into `WURDAPP\0` rule packs, combined by the SDK with the Lexicon pack without changing the pack format.
  - `wurda-voice`: Fifth engine (`wurda-pronounce` for cited IPA rules behind `cli`, and `wurda-speak` for offline speech synthesis behind `speak`; neither is compiled into `default`, `bindings`, WebAssembly, or Swift builds).
  - `wurda-lexicon-data`: Pinned `2026-10-01` Wiktextract build config, `ids/gem-pro.tsv`, and `224` curated YAML files (`303` reviewed operations, signed release [`2026.10.01-1`](https://github.com/wurdanet/wurda-lexicon-data/releases/tag/2026.10.01-1) in format `2.0` at `4,713,081 B`).
  - `wurda`: Pure-Rust `Core` SDK (`default = []`, `#![forbid(unsafe_code)]`, `wasm32` probe `433,265 B` gzip `-9` locally with all four engines and format 2.0 `ruzstd`), 21-command `wurda` CLI (`cli` and `authoring` features, including `alliterate` and `rhyme`), Draft 2020-12 JSON envelope schema, 66 conformance vector cases, `mdBook` documentation, and CI size/speed budget gates.
  - `wurda-ci`: Shared GitHub Actions workflows for Rust CI, `wasm32`, `cargo-deny`, lexicon data validation, and `release-plz` PR automation.
- **Deferred beyond v0.1:**
  - Inscriptions corpus and attestation lookup (`Core::attestations` returns `NotAvailable`; all v0.1 outputs carry the `reconstructed` label with `checked_against: null`).
  - Name builder (`Core::build_name` returns `NotAvailable`).
  - Language bindings (wasm/npm, Swift XCFramework, Kotlin/Android) and in-app pack updates (`Core::check_manifest`, `Core::install_pack`).
  - Old Norse (`non`) and Younger Futhark, plus later historical languages and scripts.
- **v0.1 budget status ([docs/budgets.md](budgets.md)):**
  - Full `2026-10-01` Proto-Germanic `.wpk` size measures `4,703,602 B` (`4.70 MB` decimal / `4.49 MiB`, 5,760 entries) in format 2.0, passing the `5 MB` (`5,000,000 B`) target.
  - `Pack::open` measures `1.665 ms` median (`< 20 ms` target) and CLI startup on the full pack measures `14.20 ms` mean / `15.28 ms` p95 for `info` (`16.7 MB` RSS) and `21.13 ms` mean / `37.11 ms` p95 for `search sword` (`17.5 MB` RSS), passing the `< 100 ms` target.
  - Traced `Core::write` (`88.65 us` mean vs `50 us` untraced spec), fixture `Core::read` (`2.30 ms` mean vs `2 ms` spec, within `4 ms` CI gate), and `Core::alliterate("harjaz")` p95 (`58.32 ms` p95 / `43.22 ms` mean vs `< 50 ms`) remain tracked in [docs/budgets.md](budgets.md).

# Requirements

## Functional

- Languages: Proto-Germanic in v1, Old Norse next, then Old English and Gothic. Adding a language means data files, paradigm tables and profiles, with no engine change.
- Scripts: Elder Futhark in v1, Younger Futhark with Old Norse, other historical scripts later (Gothic, Glagolitic, early Cyrillic, Ogham).
- Write any Proto-Germanic word or name in Elder Futhark, with spelling rules derived from the oldest inscriptions and an explanation of every step.
- Read runes back into transliteration and candidate words, ranked against the dictionary and the inscriptions.
- Dictionary: search that ignores accents, the asterisk and small typos, and searches English glosses (English only in v1; more gloss languages later as data, no engine change); entries with glosses, sources, forms, etymology, descendants and attesting inscriptions.
- Morphology: the full paradigm of any entry, and from any inflected form back to its entry.
- Names: attested names from inscriptions, and new names built from attested name elements in Morphology. No English names in runes.
- Inscriptions: objects, runes as carved, transliteration, readings, dating and find place, with language labels as each source gives them.
- Attested and reconstructed: every word, name and rendering carries one of the two labels.
- Every fact carries its source and a review status. Nothing unsourced is released.
- Releases reviewed by the maintainer and expert reviewers before publication; community review later.
- Licences and attribution travel with the data, in packs and exports.
- Apps can take a new data release without an app store update (CLI offline installs via `wurda data install` shipped in v0.1; in-app updates deferred to MS3, design open in [Open points](#open-points)).

## Non-functional

- First build: the four engines and the CLI. The engines stay ready for wasm, Swift and Kotlin from day one, with a wasm compile check in CI.
- Identical output for identical input on every platform, checked in CI.
- Works offline on devices.
- Engines without data as wasm under the 24 December 2026 budget decision (enforced in CI, see [budgets.md](budgets.md) and [decisions.md](decisions.md)): `wurda-wasm-probe` under 600,000 B gzipped (`530,000 B` CI gate; `510,527 B` local / `512,039 B` Linux CI) and `wurda_wasm_bg.wasm` under 700,000 B gzipped with optimization before `660,000 B` (`630,000 B` CI gate; `619,266 B` local / `619,514 B` Linux CI).
- Proto-Germanic pack under 5 MB with all forms (decided and met in format 2.0 at `4,703,602 B`; enforced in `wurda-lexicon-builder` and locally via `WURDA_FULL_PGMC_PACK`, see [budgets.md](budgets.md)).
- Search and lookup under 10 ms on a mid-range phone (decided and enforced in CI; see [budgets.md](budgets.md)).
- Every component usable on its own, with its own tests and releases.

# Technical stack

| Layer | Component | Technology | Licence |
| --- | --- | --- | --- |
| Engines | Alphabet, Morphology, Lexicon reader, Prosody | Rust stable, no I/O in the engines | MPL-2.0 |
| Data format | Packs | Own binary format (2.0): header, varint records, shared descendant DAG, 32 KiB zstd blocks (`ruzstd`), FST indexes (`fst` crate); SQLite only as an export | MPL-2.0 |
| Builders | Lexicon and inscriptions builders | Rust CLI, serde over kaikki JSONL | MPL-2.0 |
| Rules | Scripts, profiles, paradigm tables, prosody rules | TOML files compiled into packs and checked against JSON Schema ([decisions.md](decisions.md)) | MPL-2.0 |
| Lexicon data | Curated layer | YAML files in git, one file per entry, reviewed through pull requests | CC BY-SA 4.0 |
| Inscriptions data | Corpus | YAML files in git (deferred to MS2; see [Open points](#open-points)) | ODbL (open for MS2 corpus) |
| Upstream | Wiktionary | Pinned [kaikki.org](http://kaikki.org) dump | CC BY-SA 4.0 |
| Bindings, later | Swift, Kotlin | UniFFI | MPL-2.0 |
| Bindings, later | Web, Node, edge | wasm-bindgen, wasm-pack, TypeScript types | MPL-2.0 |
| CLI | Command-line tool | clap, human and JSON output | MPL-2.0 |
| Release | Signing | minisign (Ed25519) for packs and manifests ([signing.md](signing.md), [decisions.md](decisions.md)) | Open source |
| Delivery | CI and publishing | GitHub Actions, release-plz, cargo-dist for CLI binaries, [crates.io](http://crates.io); npm and Swift Package Manager with the bindings |  |
| Docs | Docs site | mdBook ([book/src/SUMMARY.md](book/src/SUMMARY.md), [decisions.md](decisions.md)) | MPL-2.0 |
| Rendering | Rune fonts | Noto Sans Runic, in the apps | OFL |

# Architecture

```mermaid
flowchart LR
  subgraph Sources
    WK[Wiktionary dump via kaikki]
    CL[Curated layer]
    IN[Inscription data]
    PF[Script and profile files]
    PT[Paradigm tables]
    PRR[Prosody rule files]
  end
  subgraph Build
    LB[Lexicon builder]
    IB[Inscriptions builder]
    REL[Signed release and manifest]
  end
  subgraph Engines
    LR[Lexicon reader]
    MO[Morphology engine]
    AL[Alphabet engine]
    PR[Prosody engine]
  end
  SDK[SDK]
  subgraph Surfaces
    APPS[Closed apps]
    WEB[Website]
    CLI[CLI]
  end
  WK --> LB
  CL --> LB
  PT --> MO
  MO --> LB
  AL --> LB
  IN --> IB
  AL --> IB
  LB --> REL
  IB --> REL
  PF --> AL
  PRR --> PR
  REL --> SDK
  LR --> SDK
  MO --> SDK
  AL --> SDK
  PR --> SDK
  SDK --> APPS
  SDK --> WEB
  SDK --> CLI
```

- The builders run at release time only. They use the Morphology engine to generate every form and the Alphabet engine to check every spelling, so a bad rule fails a release instead of reaching users.
- The engines never read files or call the network. The SDK hands them packs and rule data as bytes.
- The SDK is the only part that combines the engines. Apps, the website and the CLI use the SDK, never an engine directly.
- Script, profile and paradigm files are compiled into the engines by default, and newer versions can be loaded at run time from a release.

## Alphabet engine

Writes, transliterates and reads historical scripts. Depends on nothing; ranking of readings uses the `Lexicon` interface when the caller supplies one.

### Scripts

- One file per script. Each letter has a stable ID (`elder.fehu`), its Unicode code point where one exists, its names per tradition with the language of each name (fehu, fé, feoh), sound values, the standard transliteration, a numeric value where the script has them (Gothic, Glagolitic), its group (ætt), period and known variant shapes.
- IDs instead of code points, because Unicode uses one code point for the same rune across rows with different names and values, and some shapes have no code point.
- v1 outputs Unicode text; variant shapes travel as IDs in the glyph list, so apps can draw them later without an engine change.

### Profiles

- Writing runs in two stages through a shared sound layer: a phonology profile turns a language's notation into sounds, and an orthography profile turns sounds into the letters of one script in one period. A pairing joins one of each, for example Proto-Germanic in Elder Futhark, and carries the basis.
- Sounds come from one shared inventory, each with features (length, nasality, place, manner, voice), so a rule such as "vowel length is not written" is stated once for every language that uses the script.
- Phonology profile, one per language and notation: input normalisation (Wiktionary and handbook notations of Proto-Germanic), segmentation (þ, hw, long and nasal vowels, doubled consonants) and the sound rules the scripts need, such as n before a velar becoming ŋ.
- Orthography profile, one per script and period: ordered rules from sounds to letters, with word separator and direction defaults, reused by every language written in that script.
- Transliteration profile, one per script: one letter to one Latin letter, reversible, the scholarly convention.
- Basis states what a pairing rests on: the inscriptions and the period, or a modern convention. It is returned with every result.
- Each rule has an ID, a short note in English, a mode (always, default or variant) and source references, usually inscriptions.

### Rule engine

- Applies the rules in order over the unit sequence, keeping input spans, and logs every rule that fired.
- Deterministic. The same input and profile version give the same output and the same trace everywhere.

### Writer and reader

- Writer: units to letter IDs, then Unicode text plus a glyph list with spans, the trace, warnings and the profile reference.
- Reader: runes to transliteration through the script table, then expansion into candidate spellings by inverting the spelling rules (one Elder Futhark consonant can stand for a single or a doubled consonant; vowel length is not written), capped in number, ranked through the `Lexicon` interface when supplied.

## Morphology engine

Inflects and analyses words and builds compound names. Depends on nothing; the inflection class arrives as input.

### Paradigm tables

- One set of files per language: stem classes, endings per slot (case, number and gender; person, number, tense, mood and voice) and sound rules applied where stem meets ending.
- Irregular lemmas carry overrides in the lexicon data, not in the tables.
- Tags follow Universal Dependencies features (decided; mapped in `wurda-morphology/data/tags.toml`), so forms can be exchanged with other tools.
- v1: Proto-Germanic nouns, adjectives, verbs and pronouns, ported from the ProtoGermanicDictionary app into tables.

### Generator and analyser

- Generator: lemma, class and overrides in, every form with its tags out.
- Analyser: an inflected form in, candidate lemma, class and tags out, by matching endings against the tables. Known forms are answered faster from the pack's form index.

### Name builder

- Builds a dithematic name from two elements in their correct compounding forms, with the gender and inflection set by the second element. Lives in Morphology.
- Element data (which elements occur first or second in attested names) lives in the lexicon data.

## Lexicon

Four parts joined by the pack format: format, reader, builder and data.

### Entry model

- ID, language, lemma in the canonical notation (Wiktionary's; Ringe and Kroonen spellings accepted as search input), part of speech, inflection class, overrides.
- Glosses per language, each with its source.
- Etymology: ancestor, cognates and descendants, linked by ID where the entry exists and by text where it does not.
- Forms, generated or overridden, stored in the pack; the Morphology engine still generates at run time for names and new words.
- Name data: whether the entry is a name or a name element, and the elements of a name.
- Sources: Wiktionary page and revision for imported facts, citations for curated ones.
- Review: status (imported, reviewed, verified), reviewer and date.

### Stable IDs

- Format `<language>/<slug>-<n>`, for example `gem-pro/hildiz-1` (decided in `wurda-lexicon/docs/decisions.md`).
- Assigned on first import and stored in the ID map in the data repo. Never reused. A merged or renamed entry keeps a redirect.
- Inscriptions, apps and web links refer to entries only by ID.

### Builder

Takes a pinned kaikki dump, maps it to stable IDs, applies the curated layer, validates, generates forms with Morphology, compares them with Wiktionary's own tables, spells every lemma with Alphabet, writes the pack and the exports (SQLite and JSONL), and produces the diff report for review.

### Pack

- Header: magic, schema version, data version, source list, licence and attribution text.
- Sections: entry records, a string table, an FST of folded headwords, an FST of forms to entries, a gloss word index, the name element index and the etymology edges.
- Read-only and memory-mappable. The same file serves the server, the browser and phones.

### Reader

Opens a pack, looks entries up by ID, searches (folded prefix, up to two typos, gloss words), walks etymology links and lists names and name elements.

### Data

The curated layer: corrections and additions, name element data, review records and the ID map. Builder config and release notes. CC BY-SA.

## Prosody engine

Shipped in v0.1 (see [docs/prosody.md](prosody.md)) for computing stressed syllables, alliterative staves, and syllable rimes for skaldic internal rhyme. Lives in its own repository (`wurda-prosody`) next to Alphabet, Morphology, and Lexicon, with zero dependencies on the other engines.

- **Pure functions and per-language rule data:** Normalisation tables, vowels, diphthongs, vowel length maps, `h`/`kw` and `sp`/`st`/`sk` cluster rules, verb and non-verb unstressed prefixes, and Norse initial-`j` behaviour live in `data/<lang>.toml` and compile into a `WURDAPP\0` built-in rule pack via `build.rs`, following the `wurda-alphabet` pattern.
- **Unstressed prefix lookup via callback:** Because lexicon lemmas do not store morpheme boundaries, `Prosody::stressed_part` accepts an `is_lemma` closure. The SDK passes a lookup backed by `Pack::by_lemma` so prefixes are stripped only when the remainder is at least 3 base letters long and is itself a lemma in the pack.
- **No Lexicon pack format change:** `Core::alliterate` and `Core::rhyme` scan the loaded Lexicon pack's lemmas linearly using `Pack::entry_count` and `Pack::entry_by_index`, filtering out affixes, non-matching parts of speech, and (by default) same-root entries before formatting returned hits.
- **Verse metre checking (rule pack format 2.0):** `data/non.toml` and `data/metres/*.toml` define Old Norse prosody rules and six poetic metres (`germanic_long_line`, `fornyrdislag`, `malahattr`, `ljodahattr`, `galdralag`, `drottkvaett`). `Core::metre` and `Core::metres` accept plain text, an ordered word list with optional entry IDs, or an inscription reading, returning `fits`, `close`, `does_not_fit`, or `cannot_tell` with per-line rule outcomes and no numeric score. Proto-Germanic checks report the long line first as a period form and label the five later Norse metres `modern_use`.

## Inscriptions

Real inscriptions as data, as test material for Alphabet and as app content.

- Object: type (rune stone, bracteate, fibula, weapon, comb), find place, current location, date range and its basis.
- Inscription: sides and lines, runes as carved with letter IDs for variant shapes, direction per line, lost and uncertain runes marked, the standard transliteration.
- Readings: normalised text, English translation, the language label the source gives, the scholar and the source.
- Tokens: spans of a reading linked to lexicon IDs, with their analysis. This is what makes a word attested.
- Stable IDs, with the Rundata signum or the edition number as an alias.
- The builder validates every transliteration against Alphabet, checks every lexicon ID, and writes the inscriptions pack.
- v1 corpus sources: Rundata (open for MS2, see [Open points](#open-points)), whose terms require naming and linking it and forbid calling a modified version by its name. (Rundata is already cited in `wurda-alphabet` for Elder Futhark rule provenance.)

## SDK

The single entry point for apps and websites.

- A `Core` object opened from the packs and rule data, with search, entry, paradigm, analyse, write, read, inscriptions for an entry, and the name builder.
- Joins the parts: connects Alphabet's `Lexicon` interface to the reader, and sets the attested or reconstructed label from the inscription tokens.
- Pack updates without network code: the app fetches the manifest and pack bytes with its own networking; the SDK checks the signature, schema compatibility and hash, and installs the pack for the next start (stubbed with `NotAvailable` in v0.1 per [docs/spec.md](spec.md); deferred to MS3).
- Immutable after opening and safe to share across threads.
- Bindings: the native Rust crate in the first build, plus the open `wurda-wasm` package under `wasm/` (`wasm-bindgen`, JSON envelopes matching `wurda --json`, release verification via `wurda::verify_release_pack`). After it: Swift package with an XCFramework for iOS, macOS and watchOS, Kotlin library for Android.
- One typed error set, mapped to each language's error style.

### WebAssembly bindings

The standalone `wasm/` crate (`wurda-wasm`, MPL-2.0, `publish = false`) wraps `wurda::Core` (`default-features = false`) for browsers, Web Workers, and Node.js. It exposes the `Wurda` class (constructed from `.wpk` byte buffers with verification enabled) mirroring `Core`'s query, morphology, runic, prosody, and metadata methods, plus `verifyRelease` backed by `wurda::verify_release_pack` and the embedded Ed25519 release public key. Every method returns the canonical JSON envelope from `wurda::JsonEnvelope`, matching `wurda --json` output and `schemas/cli/envelope.schema.json`. See [`wasm/README.md`](../wasm/README.md) for build and usage instructions.

Note on verse metre checking in wasm: `Core::metre` and `Core::metres` are exposed through `wurda::bindings` (used by the CLI and UniFFI), while `wurda-wasm` omits `metre` and `metres` because adding `wurda_prosody::verse` and the metre serializers pushes `wurda_wasm_bg.wasm` to `574,834 B` `gzip -9`, exceeding the `550,000 B` ceiling. Without those exports, `wurda_wasm_bg.wasm` measures `545,358 B` `gzip -9` locally (with the updated `wurda-prosody` format `2.0` rule pack). See [docs/budgets.md](budgets.md) for the `twiggy` breakdown.

## CLI

The first surface of the core, and the authoring tool for you and the experts. The command is `wurda`, for example `wurda search sword`. Every command prints human-readable output by default and JSON with `--json`, so the CLI also generates conformance vectors.

- Writing and reading: `write` (text or entry ID with a profile, with the trace), `read` (runes to ranked readings), `translit`, `scripts`, `profiles`.
- Dictionary and prosody: `search`, `entry`, `forms`, `analyse`, `alliterate`, `rhyme`, `name` (build a name from two elements, MS2).
- Inscriptions: `inscription` (one record), `attests` (inscriptions for an entry).
- Data: `build lexicon`, `build inscriptions`, `validate` (profiles, paradigms, curated layer, corpus), `diff` (two releases), `sign` and `verify` (packs and manifests).

# Interfaces

## Pack format

- Schema version major.minor. A minor adds optional sections; a major changes records. The SDK refuses a pack with an unsupported major.
- Data version is the release date plus a counter.

## Release manifest

Per release: schema version, data version, minimum SDK version, and for each pack its name, URL, size, SHA-256 and signature. Signed with the release key; the SDK ships with the public key and the manifest can name the next key for rotation.

## Rule files

Script, profile and paradigm files each have a JSON Schema and a format version. The engines reject files that fail the schema.

## Lexicon interface

How Alphabet asks for help ranking readings: given candidate spellings, return the ones that exist as entries or forms, with their IDs and a weight. Implemented by the SDK over the reader and the inscriptions.

## SDK API

The same operations and types in Rust, TypeScript, Swift and Kotlin: open, search, entry, paradigm, analyse, write, read, transliterate, scripts, profiles, inscriptions, build name, check manifest, install pack.

## Conformance vectors

JSON files per engine: input, profile or class, expected output and trace. Versioned with the engine, run in CI on Rust from the first build and on each binding as it ships.

# Flows

The first build runs these flows from the CLI. Apps and the website make the same SDK calls once the bindings ship.

## Data release

```mermaid
sequenceDiagram
  autonumber
  actor M as You and experts
  participant D as wurda-lexicon-data repo
  participant CI as CI
  participant B as Lexicon builder
  participant MO as Morphology
  participant AL as Alphabet
  participant R as Releases
  M->>D: Pin a kaikki dump, merge reviewed curated changes
  M->>CI: Start a release build
  CI->>B: Build from the pinned dump and the curated layer
  B->>B: Map to stable IDs, apply curated layer, check sources and review status
  B->>MO: Generate every paradigm
  MO-->>B: Forms
  B->>B: Compare with Wiktionary tables
  B->>AL: Write every lemma with each profile
  AL-->>B: Renderings or rule errors
  B-->>CI: Pack, exports, diff report
  CI-->>M: Diff report for review
  CI->>R: Draft release with pack, exports and manifest
  M->>R: Sign offline and publish
```

1. You pin a kaikki dump in the data repo and merge curated changes that have passed review.
2. You start a release build.
3. CI runs the builder on the pinned dump and the curated layer, so the release is reproducible.
4. The builder maps entries to stable IDs, applies corrections and additions, and stops on any fact without a source.
5. Morphology generates every paradigm.
6. The forms come back.
7. The builder compares them with Wiktionary's own tables and lists every difference.
8. Alphabet writes every lemma with each profile.
9. A rule error stops the build.
10. CI collects the pack, the exports and the diff report.
11. The report goes to you and the experts: new and changed entries, form differences, spelling changes.
12. CI opens a draft release with every asset.
13. You sign the pack and the manifest on your own machine and publish; no CI job or agent holds the private key.

## Spelling rule change

```mermaid
sequenceDiagram
  autonumber
  actor E as Expert or you
  participant A as wurda-alphabet repo
  participant CI as CI
  participant R as Releases
  participant S as wurda repo
  E->>A: Pull request changing a profile, with source references
  A->>CI: Run checks
  CI->>CI: Schema, unit tests, inscription golden tests both ways
  CI->>CI: Conformance vectors on every shipped platform
  CI-->>E: Diff of every changed rendering
  E->>A: Review and merge
  A->>R: Alphabet release with a new profile version
  R->>S: SDK bumps the engine and the profile pack
```

1. You or an expert open a pull request that changes a profile, citing the inscriptions the change rests on.
2. CI runs the checks.
3. The file is checked against the schema, and the unit tests and the inscription golden tests run in both directions.
4. The conformance vectors run on every shipped platform.
5. CI posts the list of renderings that change, so the effect of the rule is visible before merge.
6. Review and merge.
7. Alphabet is released with a new profile version.
8. The SDK takes the new engine and profile pack; apps get it with the next pack update.

## Look up a word and write it in runes

```mermaid
sequenceDiagram
  autonumber
  actor U as User
  participant APP as App or website
  participant SDK as SDK
  participant LR as Lexicon reader
  participant IN as Inscriptions pack
  participant AL as Alphabet
  U->>APP: Types hild
  APP->>SDK: Search
  SDK->>LR: Folded prefix and typo search
  LR-->>SDK: Matching entries
  SDK-->>APP: Results
  U->>APP: Opens *hildiz
  APP->>SDK: Entry and forms
  SDK->>LR: Entry by ID, forms from the pack
  SDK->>IN: Inscriptions that attest it
  SDK-->>APP: Entry, forms, attestations, label
  U->>APP: Write in runes
  APP->>SDK: Write the entry with the Elder Futhark profile
  SDK->>AL: Render
  AL-->>SDK: Runes, glyphs, trace, basis
  SDK-->>APP: Runes with explanation and label
```

1. The user types "hild".
2. The app asks the SDK to search.
3. The reader searches folded headwords and glosses, ignoring accents, the asterisk and small typos.
4. Matching entries come back.
5. The app shows them.
6. The user opens \*hildiz.
7. The app asks for the entry and its forms.
8. The reader returns the entry and the forms stored in the pack.
9. The SDK looks up inscriptions whose tokens point to this ID.
10. The app gets the entry, the forms, any attestations and the label: attested if an inscription carries the word, reconstructed otherwise.
11. The user asks to see it in runes.
12. The app asks the SDK to write the entry with the Elder Futhark profile.
13. Alphabet renders it.
14. Runes, glyphs with spans, the trace and the profile's basis come back.
15. The app shows the runes, the step-by-step explanation and the label.

## Build a name

```mermaid
sequenceDiagram
  autonumber
  actor U as User
  participant APP as App
  participant SDK as SDK
  participant LR as Lexicon reader
  participant MO as Morphology
  participant IN as Inscriptions pack
  participant AL as Alphabet
  U->>APP: Picks first and second element
  APP->>SDK: Build name
  SDK->>LR: Elements and their stems
  SDK->>MO: Compound
  MO-->>SDK: Name in nominative, gender, paradigm
  SDK->>IN: Is the name attested?
  IN-->>SDK: Inscription or none
  SDK->>AL: Write in Elder Futhark
  AL-->>SDK: Runes and trace
  SDK-->>APP: Name, label, runes, explanation
```

1. The user picks a first element and a second element from the attested element lists, for example \*hlewa- and \*gastiz.
2. The app asks the SDK to build the name.
3. The reader returns both elements with their stems and classes.
4. Morphology joins them in the correct compounding form.
5. It returns the name in the nominative, its gender and its paradigm.
6. The SDK checks the inscriptions for the same name.
7. Hlewagastiz is on the Gallehus horn, so the name is attested; an unknown combination is reconstructed.
8. Alphabet writes the name in Elder Futhark.
9. Runes and the trace come back.
10. The app shows the name, the label with the inscription if there is one, the runes and the explanation.

## Read runes

```mermaid
sequenceDiagram
  autonumber
  actor U as User
  participant APP as App
  participant SDK as SDK
  participant AL as Alphabet
  participant LR as Lexicon reader
  participant IN as Inscriptions pack
  U->>APP: Enters or types runes
  APP->>SDK: Read with the Elder Futhark profile
  SDK->>AL: Transliterate and expand
  AL-->>SDK: Transliteration and candidate spellings
  AL->>SDK: Lexicon interface: which candidates exist?
  SDK->>LR: Entries and forms
  SDK->>IN: Matching inscription readings
  SDK-->>AL: Known candidates with weights
  AL-->>SDK: Ranked readings
  SDK-->>APP: Transliteration, readings, inscriptions
```

1. The user enters runes from the keyboard or pastes them.
2. The app asks the SDK to read them with the Elder Futhark profile.
3. Alphabet transliterates them and expands every ambiguity into candidate spellings.
4. The transliteration and the candidates come back.
5. Alphabet asks, through the Lexicon interface, which candidates exist.
6. The SDK checks the dictionary entries and forms.
7. It checks the inscription readings too.
8. Known candidates return with weights.
9. Alphabet ranks the readings.
10. The app shows the transliteration, the ranked readings and any inscription with the same text.

## Data update on a device

```mermaid
sequenceDiagram
  autonumber
  participant APP as App
  participant SDK as SDK
  participant CDN as Release CDN
  APP->>SDK: Open with the bundled pack
  APP->>CDN: Fetch the latest manifest
  CDN-->>APP: Manifest
  APP->>SDK: Check manifest
  SDK-->>APP: Newer compatible pack, URL and hash
  APP->>CDN: Download the pack
  CDN-->>APP: Pack bytes
  APP->>SDK: Install pack
  SDK->>SDK: Verify signature, hash, schema
  SDK-->>APP: Installed for the next start
```

1. The app opens with the pack it shipped with, so it works offline from the first start.
2. The app fetches the latest manifest with its own networking.
3. The manifest arrives.
4. The SDK checks it.
5. It reports whether a newer pack fits this SDK version.
6. The app downloads the pack.
7. The bytes arrive.
8. The app hands them to the SDK.
9. The SDK verifies the signature, the hash and the schema version, and rejects anything that fails.
10. The new pack is used from the next start.

## Correction

1. Someone reports an error as an issue, with a source.
2. You or an expert decide and change the curated layer, keeping the source.
3. The correction ships with the next data release. Community reviewers join this step later.

# Infrastructure

## Repositories

Multi-repo (decided) in the GitHub organization `wurdanet` (on the personal account `andskur` until 2 January 2027), because every component except the SDK lives on its own. Each Rust repo publishes a crate of the same name; the SDK and the CLI are the `wurda` crate:

| Repo | Contains | Licence | Lives on its own |
| --- | --- | --- | --- |
| `wurda-alphabet` | Engine, script and profile files, golden tests | MPL-2.0 | Yes |
| `wurda-morphology` | Engine, paradigm tables | MPL-2.0 | Yes |
| `wurda-lexicon` | Pack format, reader, builder | MPL-2.0 | Yes |
| `wurda-prosody` | Alliteration and rhyme (prosody) engine, per-language rule data | MPL-2.0 | Yes |
| `wurda-lexicon-data` | Curated layer, ID map, builder config, release notes | CC BY-SA 4.0 | Yes |
| `wurda-inscriptions` | Corpus, inscriptions builder (deferred to MS2) | ODbL (open for MS2 corpus) | Yes |
| `wurda` | Facade and CLI now; bindings and the Swift package manifest later | MPL-2.0 | No, integration |
| `wurda-ci` | Shared CI workflows and templates | MPL-2.0 | Yes |

The cost for a solo project is maintaining six active CI setups (seven once `wurda-inscriptions` starts) and coordinated releases when an interface changes; the shared workflows and release automation keep it to one place.

## Delivery

- First build: engines and the SDK crate to [crates.io](http://crates.io), CLI binaries for macOS, Linux and Windows as GitHub release assets.
- With the bindings: the wasm build to npm, the XCFramework as a GitHub release asset referenced by the Swift package, Kotlin to Maven Central.
- Data packs and manifests as GitHub release assets, mirrored to a CDN by the hosted side.
- Version bumps and changelogs by release-plz.

## Hosting

The CDN that mirrors data releases is run privately, defined in Terraform, outside the open core. An HTTP API is out of scope until a server-side consumer needs one.

# Security

- Packs and manifests are signed; the SDK installs nothing that fails the signature, the hash or the schema.
- Rule files and packs are data only; nothing loaded at run time can execute code.
- Supply chain: pinned toolchain (`rust-toolchain.toml`), `cargo-deny` (covering advisories, licenses, bans, and sources) in CI, and reproducible `wasm32` builds (decided in `wurda-ci/docs/decisions.md` and [docs/budgets.md](budgets.md)).
- No personal data anywhere in the core.
- Input limits on text length for write and read in the SDK.

# Testing and acceptance

- Unit tests in every crate.
- Conformance vectors on Rust from the first build; wasm in Node, Swift and Kotlin as each binding ships. A wasm32 compile check runs from day one.
- Morphology against Wiktionary's tables on every release, every difference listed and either fixed or accepted with a reason.
- Alphabet golden tests from real inscriptions in both directions: Vimose comb, Gallehus horn, Kylver futhark row first.
- Property tests: transliteration round trips; reading a rendering returns the original among the candidates.
- Pack round trip: build, read back, compare with the source.
- Size and speed budgets checked in CI.

# Timeline

Milestones in order, with no fixed calendar dates (decided). MS0 and MS1 are complete for v0.1 pre-release; MS2 onward remain queued:

- Specifications: one per component ([docs/spec.md](spec.md) and each sibling repo's `docs/spec.md`).
- Alphabet v0.1: Elder Futhark, the Proto-Germanic profile, the CLI.
- Lexicon v0.1: Proto-Germanic import, pack, reader and search.
- Morphology v0.1: Proto-Germanic tables ported from the Swift app, checked against Wiktionary.
- Inscriptions v0.1: the oldest Elder Futhark inscriptions from Rundata, linked to entries.
- Name builder.
- Bindings: wasm on npm, Swift package, then Kotlin.
- Old Norse and Younger Futhark.
- After the core: the closed apps and services, built on the SDK.

# Open points

Decided on 17 December 2026 and implemented for v0.1 (see [docs/decisions.md](decisions.md) and sibling `docs/decisions.md` files): own pack format (`WURDAPK\0`), forms in the pack and the engine, Wiktionary's notation, the shared sound layer, curated data as YAML in git, Unicode output with variant shapes as data, the name builder living in Morphology, multi-repo layout under `andskur`, Universal Dependencies feature tags, `<language>/<slug>-<n>` stable IDs, `minisign` Ed25519 signing, `mdBook` docs, JSON Schema validation for TOML rules, and milestone ordering without calendar dates.

Still open for MS2+ and v0.1 release wrap-up:

- MS2 inscription sources beyond Rundata, `wurda-inscriptions` repository details, and corpus licensing (ODbL).
- Rune meanings scope: names and rune poem sources only, or broader annotations.
- MS3 in-app pack update flow (`check_manifest` and `install_pack`) and cross-platform binding ergonomics.
- Expert reviewer onboarding and opening outside pull requests for curated lexicon data.
- Finalizing Elder Futhark spelling rule sign-off and embedding `BUILTIN_RELEASE_PUBKEY` ahead of the signed `2026.10.01-1` data release.
