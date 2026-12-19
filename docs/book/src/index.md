# Wurda Documentation

Wurda is an open-core toolkit for working with old Germanic languages and historical runic scripts. It combines four pure-Rust engines (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, and `wurda-prosody`) behind a single SDK facade (`Core`) and the `wurda` command-line tool.

In v0.1, Wurda supports Proto-Germanic (`gem-pro`) paired with Elder Futhark (`elder-futhark`).

## Attested vs. Reconstructed Labels

Proto-Germanic itself is a linguistic reconstruction and was never written directly in runes; the earliest runic inscriptions are early Northwest Germanic. Every dictionary entry, inflected form, runic rendering, and reading candidate returned by Wurda carries a structured `Label`:

- `reconstructed`: No corpus inscription attestation has been checked against this item (`inscriptions: []`, `checked_against: null`). All v0.1 outputs carry `reconstructed`.
- `attested`: Linked to one or more reviewed inscription readings (planned for Milestone 2 when the inscriptions engine and corpus land).

Because Proto-Germanic words have no direct runic attestations, `wurda write` applies a transparent spelling convention based on Elder Futhark inscriptions of the 2nd to 5th centuries and prints the exact `Basis:` alongside every step in its rule `Trace`.

## Source and Review Policy

Every lexicon fact carries an explicit source citation (`wiktionary`, scholarly `work`, or `inscription`) and a review status (`imported`, `reviewed`, or `verified`). Unsigned preview packs may contain `imported` records, while release builds (`wurda build lexicon --release`) enforce full sourcing and reviewer sign-off for curated entries.

## Where to Start

- [Installation and Data Packs](install.md): compile `wurda`, verify `wasm32`, and load or build a `.wpk` lexicon pack.
- [CLI Guide](cli-guide.md): examples and exit codes for all 21 commands plus `--json`.
- [SDK Reference](sdk.md): embedding `Core` directly from Rust.
