# Wurda v0.4.3 Release Notes

Wurda `0.4.3` is a patch release built from `v0.4.2` that stops calling generated word forms, non-matching headword rune renderings, and unattested `read` form candidates `attested`.

Engine crates remain at `wurda-alphabet 0.1.0`, `wurda-morphology 0.2.0`, `wurda-lexicon 0.2.0`, `wurda-lexicon-builder 0.2.0`, and `wurda-prosody 0.1.0` (all from crates.io, no git dependencies). The signed Proto-Germanic lexicon pack remains [`2026.10.01-2`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-2) (format `2.1`, `4,733,478 B`), and the signed inscriptions pack remains [`2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1) (both signed with key ID `92C302CDDA0F3753`). Both `wurda/wasm` (`wurda-wasm`) and `wurda/swift` (`wurda-ffi`) remain `publish = false` and unpublished on crates.io.

This release does not include the unreleased verse metre checker from `main`.

## What Changed

- **Only the word is attested.** No form in a paradigm table (including name builder tables) is ever labelled `attested`, even when its spelling matches a carving, because a shared spelling does not prove the grammatical case. Every paradigm form carries `kind: "reconstructed"`, `inscriptions: []`, and `checked_against` set to the loaded inscriptions pack version. On the released packs, attested paradigm forms drop from `1,800` to `0` across the `75` attested words.
- **Spelling labels for rune renderings.** `entry` runes, `write` by entry ID, and `read` lemma candidates stay `attested` only when the transliteration matches the normalised carved form of a `direct` link for that entry (case-insensitive), listing only the inscriptions that have that spelling. Words attested only in compounds never qualify. Free-text `write` stays `reconstructed`. On the released packs, attested headword rune lines drop from `75` to `18`: `after`, `aljamarkiz`, `alu`, `an`, `arbiją`, `ek`, `hagustaldaz`, `hlaiwą`, `hrōzaz`, `laukaz`, `līną`, `rūnō`, `stainaz`, `wakraz`, `was`, `þar`, `þat`, and `þewaz`.
- **`read` candidates.** `rune_key_inscription` candidates stay `attested`, lemma candidates follow the spelling rule, and `rune_key_form` and `unknown` candidates are now labelled `reconstructed`.
- **Word labels unchanged.** Word labels (`search`, `entry`, paradigm header, `analyse`, `alliterate`, `rhyme`, `compare`, `etymology`), the leading asterisk rule, and `--attested-only` do not change.
- **`Carved:` line in `wurda forms`.** Prints each distinct carved form once in stable order with its signums (prefixing compounds with `in `, capping at three signums followed by `and N more`), and ends the output with the Rundata attribution line when shown. Words with no inscription get no line.
- **Runes line label in `wurda entry`.** Prints `attested` or `reconstructed` at the end of the `Runes:` line.

## Compatibility

No public Rust types changed and no JSON fields were added or removed. `cargo semver-checks` confirmed zero breaking changes against `0.4.2` for both default features and `--features cli` (`208/208` checks passing). Programs that read `--json` output will see different `label` values for paradigm forms, non-matching rune renderings, and `read` form and lemma candidates.

`wurda_wasm_bg.wasm` measures `1,718,209 B` raw and `536,815 B` gzip `-9` (under the `540,000 B` gate). Conformance vectors update only version strings from `0.4.2` to `0.4.3`.

## Example Output (`2026.10.01-2` and `2026.12.20-1`)

```txt
$ wurda forms harjaz
harjaz, noun, masculine, ja-stem (gem-pro/harjaz-1)
Carved: harja (DR 207), in swabaharjaz (Bo KJ73)

               Singular        Plural
Nominative     harjaz          harjōz, harjōs
Vocative       hari            harjōz, harjōs
Accusative     harją           harjanz
Genitive       harjas, haris   harjǫ̂
Dative         harjai          harjamaz
Instrumental   harjō           harjamiz

Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

```txt
$ wurda entry hurną
hurną (gem-pro/hurna-1)  noun, neuter, a-stem  attested
Runes: ᚺᚢᚱᚾᚨ (hurna)  reconstructed
1. horn
...
```

```txt
$ wurda write gem-pro/laukaz-1
ᛚᚨᚢᚲᚨᛉ (gem-pro/laukaz-1)   laukaz   attested

Trace
  l a u k a z     sounds from laukaz
  eld.diphthong   a u -> elder.ansuz elder.uruz (Diphthongs ai, au, eu, and iu (matched as [a, e, i] + [i, u]; PGmc has no ei or ii diphthongs) are written with two runes)
  eld.z           z is written ᛉ; it never starts a word
  ᛚ ᚨ ᚢ ᚲ ᚨ ᛉ     letters

Basis: Proto-Germanic in Elder Futhark, a convention based on inscriptions of the 2nd to 5th century. Pairing gem-pro.elder-futhark, profiles 1.0.0.
```

```txt
$ wurda read ᚺᚨᚱᛃᚨᛗᛁᛉ
harjamiz
  *harjamiz   gem-pro/harjaz-1   instrumental plural   rune key
  (19 unverified expansions hidden; pass --all to show)
```

## Install and Verify

```sh
cargo install wurda --version 0.4.3 --features cli --locked

curl -fLO https://github.com/andskur/wurda-lexicon-data/releases/download/2026.10.01-2/wurda-lexicon-gem-pro-2026.10.01-2.wpk
curl -fLO https://github.com/andskur/wurda-lexicon-data/releases/download/2026.10.01-2/wurda-lexicon-gem-pro-2026.10.01-2.wpk.minisig
curl -fLO https://github.com/andskur/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk
curl -fLO https://github.com/andskur/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk.minisig

wurda data install wurda-lexicon-gem-pro-2026.10.01-2.wpk
wurda data install wurda-inscriptions-2026.12.20-1.wpk

wurda forms harjaz
wurda entry hurną
wurda write gem-pro/laukaz-1
wurda --json forms harjaz
```
