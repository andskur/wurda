# Wurda Documentation

Wurda is an open-core toolkit for working with old Germanic languages and historical runic scripts. It combines four pure-Rust engines (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, and `wurda-prosody`) behind a single SDK facade (`Core`) and the `wurda` command-line tool.

Wurda supports Proto-Germanic (`gem-pro`) paired with Elder Futhark (`elder-futhark`) first, normalised Old Norse (`non`) paired with four rune choices (Younger Futhark `long-branch`, `short-twig`, `staveless`, and `medieval-runes`, with no Old Norse dictionary required for packless writing and transliteration), Old Gutnish (`gmq-ogt`), Gothic (`got`) in the Gothic alphabet or, as a convention of Wurda, in the Elder Futhark, Old English (`ang`) in the Anglo-Saxon futhorc, and Old Frisian (`ofs`) in the same runes as a convention. It also provides verse metre checking, side-by-side word comparison, a dithematic name builder, and optional runic inscriptions packs (Proto-Norse, continental, Viking Age, medieval, and Gotland medieval) based on the Scandinavian Runic-text Database (Rundata).

## Attested vs. Reconstructed Labels

Proto-Germanic itself is a linguistic reconstruction and was never written directly in runes; the earliest runic inscriptions are early Northwest Germanic. Every dictionary entry, inflected form, runic rendering, and reading candidate returned by Wurda carries a structured `Label`:

- `reconstructed`: No accepted corpus inscription attestation matches this item (`inscriptions: []`). Without an inscriptions pack, `checked_against` is `null`; with an inscriptions pack loaded, `checked_against` carries the pack version (for example `2026.12.20-1`).
- `attested`: Linked to one or more accepted inscription readings from a loaded inscriptions pack (`inscriptions` lists unique direct-first `InscriptionRef`s and `checked_against` carries the pack version).

Because Proto-Germanic words have no direct runic attestations, `wurda write` applies a transparent spelling convention based on Elder Futhark inscriptions of the 2nd to 5th centuries and prints the exact `Basis:` alongside every step in its rule `Trace`.

## Source and Review Policy

Every lexicon fact carries an explicit source citation (`wiktionary`, scholarly `work`, or `inscription`) and a review status (`imported`, `reviewed`, or `verified`). Unsigned preview packs may contain `imported` records, while release builds (`wurda build lexicon --release`) enforce full sourcing and reviewer sign-off for curated entries.

## Where to Start

- [Web app](https://app.wurda.net): search the dictionary, explore runic inscriptions, and write in Elder Futhark, Younger Futhark, and medieval runes in your browser.
- [Installation and Data Packs](install.md): compile `wurda`, verify `wasm32`, and install or build `.wpk` lexicon and inscriptions packs.
- [CLI Guide](cli-guide.md): examples and exit codes for all 26 commands plus `--json`.
- [Verse Metre Checker](metre.md): Eddic, skaldic, and Germanic verse metre checking.
- [SDK Reference](sdk.md): embedding `Core` directly from Rust.
