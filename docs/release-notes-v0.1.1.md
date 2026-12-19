# Wurda v0.1.1 Release Notes

Wurda `0.1.1` is a patch release containing everything merged on `main` since `v0.1.0`. No breaking changes were found by `cargo-semver-checks` against `0.1.0`, and the CLI `--json` envelope (`format: 1`) is unchanged.

Engine crates (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, `wurda-lexicon-builder`, `wurda-prosody`) stay at `0.1.0`, the signed Proto-Germanic data pack stays `2026.10.01-1` (key ID `92C302CDDA0F3753`), and `wurda/wasm` (`wurda-wasm`) remains `publish = false` and unpublished.

## What Changed

- **`wurda entry --tree` and `--depth <N>`:** Replaces the flat first-level `Descendants:` line with a merged box-drawing descendant tree showing language code, English name (from the vendored `src/cli/language-names.tsv` table from `wurda-lexicon-data` PR 18), terms in their original script without transliteration, and ` (uncertain)` markers. Identical sibling branches are merged bottom-up and cut branches print `… N more`. Output without `--tree` and `--json` output are unchanged.
- **Paradigm tables for every word type in `wurda forms`:** Renders verbs as a non-finite summary line plus `Present active`, `Past active`, and `Present passive` tables; adjectives and `Strength`-marked determiners/numerals/pronouns as `Comparative`/`Superlative` plus `Strong` and `Weak` tables; gendered determiners/pronouns without `Strength` as one `Masculine`/`Feminine`/`Neuter` table; and `Case`-only entries as a two-column table. Combining marks take zero display width for alignment, empty rows and blocks are dropped, and `--json` output is unchanged.
- **Shared SDK helpers and WebAssembly bindings scaffolding:** Moves the JSON envelope (`wurda::envelope`) and release verification (`wurda::release`) out of the CLI module for `wurda/wasm`, adds `schemas/cli/requests.schema.json` and schema-generated TypeScript definitions (`wasm/types.d.ts`), and adds the `wasm-bindings` CI job with a Node.js smoke test.

## Example Output (`2026.10.01-1` Pack)

### `wurda entry wulfaz --tree --depth 2`

```txt
*wulfaz (gem-pro/wulfaz-1)  noun, masculine, a-stem  reconstructed, no inscriptions checked yet
Runes: ᚹᚢᛚᚠᚨᛉ (wulfaz)
1. wolf
Etymology: From Pre-Germanic *wúlpos, from Proto-Indo-European *wĺ̥kʷos (“wolf”). In detail, the development can be reconstructed as *wúlkʷos > *wúlpos > *wulfaz (which is comparable to *pénkʷe > *pémpe > *fimf). If *wúlkʷos hadn't changed to *wúlpos, it would look like **wulhwaz in Proto-Germanic. The relevant sound change, a kind of assimilation at a distance, is known in German as artikulatorischer Sprung.
Links: ine-pro: *wĺ̥kʷos
Descendants
├─ gmw-pro  Proto-West Germanic  *wulf
│  ├─ ang  Old English  wulf
│  │  └─ … 6 more
│  ├─ ofs  Old Frisian  wolf
│  │  └─ … 2 more
│  ├─ osx  Old Saxon  wulf
│  │  └─ … 2 more
│  ├─ odt  Old Dutch  *wulf
│  │  └─ … 7 more
│  └─ goh  Old High German  wolf
│     └─ … 9 more
├─ gmq-pro  Proto-Norse  *ᚹᚢᛚᚠᚨᛉ
│  └─ non  Old Norse  ulfr, úlfr
│     └─ … 10 more
└─ got  Gothic  𐍅𐌿𐌻𐍆𐍃
Sources: Wiktionary: Reconstruction:Proto-Germanic/wulfaz (https://en.wiktionary.org/wiki/Reconstruction:Proto-Germanic/wulfaz, dump 2026-10-01) (imported)
```

### `wurda forms farnōną`

```txt
*farnōną, verb, weak class 2 (gem-pro/farnona-1)

Infinitive farnōną   Present participle farnōndz   Past participle farnōdaz

Present active
        Indicative  Subjunctive  Imperative
1st sg  farnō       farnǭ        –
2nd sg  farnōsi     farnōs       farnō
3rd sg  farnōþi     farnō        farnōþau
1st du  farnōs      farnōw       –
2nd du  farnōþiz    farnōþiz     farnōþiz
1st pl  farnōmaz    farnōm       –
2nd pl  farnōþ      farnōþ       farnōþ
3rd pl  farnōnþi    farnōn       farnōnþau

Past active
        Indicative    Subjunctive
1st sg  farnōdǭ       farnōdēdį̄
2nd sg  farnōdēz      farnōdēdīz
3rd sg  farnōdē       farnōdēdī
1st du  farnōdēdū     farnōdēdīw
2nd du  farnōdēdudiz  farnōdēdīdiz
1st pl  farnōdēdum    farnōdēdīm
2nd pl  farnōdēdud    farnōdēdīd
3rd pl  farnōdēdun    farnōdēdīn

Present passive
        Indicative  Subjunctive
1st sg  farnōi      –
2nd sg  farnōsai    farnōsau
3rd sg  farnōþai    farnōþau
1st pl  farnōnþai   farnōnþau
2nd pl  farnōnþai   farnōnþau
3rd pl  farnōnþai   farnōnþau
```

### `wurda forms sa`

```txt
*sa, determiner, full (gem-pro/sa-1)

                 Masculine  Feminine  Neuter
Nominative sg    sa         sō        þat
Accusative sg    þanǭ       þǭ        þat
Genitive sg      þas        þaizōz    þas
Dative sg        þammai     þaizōi    þammai
Instrumental sg  þanō       þaizō     þanō
Nominative pl    þai        þôz       þō
Accusative pl    þanz       þōz       þō
Genitive pl      þaizǫ̂      þaizǫ̂     þaizǫ̂
Dative pl        þaimaz     þaimaz    þaimaz
Instrumental pl  þaimiz     þaimiz    þaimiz
```

## Install

From crates.io:

```sh
cargo install wurda --version 0.1.1 --features cli
```

Include `--features authoring` for `data install`, `build lexicon`, `validate`, `diff`, `sign`, `verify`, and `vectors`.

Or install prebuilt binaries (built with `cli` and `authoring` features) using the GitHub Release installers (`wurda-installer.sh` or `wurda-installer.ps1`) for `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, and `x86_64-pc-windows-msvc`.

Data pack: download `wurda-lexicon-gem-pro-2026.10.01-1.wpk` and its `.minisig` from [`wurda-lexicon-data` `2026.10.01-1`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-1).
