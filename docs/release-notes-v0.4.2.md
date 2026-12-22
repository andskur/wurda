# Wurda v0.4.2 Release Notes

Wurda `0.4.2` is a patch release adding side-by-side word comparison across the SDK (`Core::compare`), the CLI (`wurda compare`), shared JSON bindings (`bindings::compare` and `bindings::call`), and the wasm bindings (`Wurda.compare`).

Engine crates remain at `wurda-alphabet 0.1.0`, `wurda-morphology 0.2.0`, `wurda-lexicon 0.2.0`, `wurda-lexicon-builder 0.2.0`, and `wurda-prosody 0.1.0`. The signed Proto-Germanic lexicon pack remains [`2026.10.01-2`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-2) (format `2.1`, `4,733,478 B`), and the signed inscriptions pack remains [`2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1) (both signed with key ID `92C302CDDA0F3753`). Both `wurda/wasm` (`wurda-wasm`) and `wurda/swift` (`wurda-ffi`) remain `publish = false` and unpublished on crates.io.

## What Changed

- **`Core::compare` and `wurda compare WORD WORD [WORD...] [--json]`:** Compares 2 to 8 words (lemmas or stable entry IDs) using existing `entry`, `paradigm`, `write`, `attestations`, and `wurda-prosody` operations with no new linguistic rules. Shows the word-level label only (never per-form attested labels on case forms), Elder Futhark runes and glyph count, meaning, gender and class, stave, full rhyme and total count, accepted attestations (including compound forms), singular case forms (strong masculine singular for adjectives, empty cells for verbs and adverbs, never synthesizing missing forms), alliteration and rhyme groups, and the Rundata attribution line.
- **Ambiguity and validation:** Returns candidate choices naming the ambiguous word, reports unknown words in errors, and rejects duplicate entries. Wide tables wrap into stacked blocks when `COLUMNS` is set.
- **Bindings, schemas, and vectors:** Added `bindings::compare`, `bindings::call` dispatch for `"compare"`, `Wurda.compare` in wasm (gzip `-9` size `536,550 B`, under the `540,000 B` gate), Draft 2020-12 request/envelope schemas, regenerated `wasm/types.d.ts`, and SDK/CLI conformance vectors (`80` total cases).

## Compatibility

`cargo semver-checks` confirmed zero breaking changes against `0.4.1` for both default features and `--features cli` (`208/208` checks passing). Conformance vectors update only the `"wurda"` / `"sdk_version"` fields from `"0.4.1"` to `"0.4.2"`.

## Example Output (`2026.10.01-2` and `2026.12.20-1`)

```
$ wurda compare harjaz hrabnaz wulfaz hurną
                harjaz              hrabnaz            *wulfaz            hurną
label           attested            attested           reconstructed      attested
runes           ᚺᚨᚱᛃᚨᛉ 6            ᚺᚱᚨᛒᚾᚨᛉ 7          ᚹᚢᛚᚠᚨᛉ 6           ᚺᚢᚱᚾᚨ 5
meaning         army                raven              wolf               horn
class           masculine, ja-stem  masculine, a-stem  masculine, a-stem  neuter, a-stem
alliterates on  h                   h                  w                  h
rhymes on       -arj- (18)          -abn- (6)          -ulf- (0)          -urn- (12)
attested in     DR 207, Bo KJ73     Vr 1               -                  DR 12, N KJ50
nominative      harjaz              hrabnaz            wulfaz             hurną
accusative      harją               hrabną             wulfą              hurną
genitive        harjas, haris       hrabnas, hrabnis   wulfas, wulfis     hurnas, hurnis
dative          harjai              hrabnai            wulfai             hurnai

Alliterate together on h: harjaz, hrabnaz, hurną

Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

## Install and Verify

```sh
cargo install wurda --version 0.4.2 --features cli --locked

curl -fLO https://github.com/andskur/wurda-lexicon-data/releases/download/2026.10.01-2/wurda-lexicon-gem-pro-2026.10.01-2.wpk
curl -fLO https://github.com/andskur/wurda-lexicon-data/releases/download/2026.10.01-2/wurda-lexicon-gem-pro-2026.10.01-2.wpk.minisig
curl -fLO https://github.com/andskur/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk
curl -fLO https://github.com/andskur/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk.minisig

wurda data install wurda-lexicon-gem-pro-2026.10.01-2.wpk
wurda data install wurda-inscriptions-2026.12.20-1.wpk

wurda compare harjaz hrabnaz wulfaz hurną
```
