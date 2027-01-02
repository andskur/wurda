# Attribution and Licences

Wurda keeps source code licensing separate from linguistic dataset licensing and carries upstream attribution inside built `.wpk` packs, exports, and `wurda info`.

## Software Code (`MPL-2.0`)

All Rust source code, schemas, and tooling in `wurda`, `wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, `wurda-prosody`, `wurda-ci`, and `wurda-inscriptions` (scripts and schemas, see `LICENSE-MPL-2.0`) are licensed under the **Mozilla Public License, version 2.0** ([LICENSE](https://github.com/wurdanet/wurda/blob/main/LICENSE)).

## Lexicon Data and Fixture Subset (`CC BY-SA 4.0`)

Lexicon packs built from `wurda-lexicon-data` and the verification fixture in `tests/fixture/` are derived from:

- **English Wiktionary** (`https://en.wiktionary.org/`) by Wiktionary contributors, extracted via pinned **[kaikki.org](https://kaikki.org/dictionary/)** JSONL dumps using **`wiktextract`** (Tatu Ylonen, LREC 2022).
- The committed test fixture (`tests/fixture/gem-pro-subset.jsonl` and `tests/fixture/ids/gem-pro.tsv`) is a small 29-entry verbatim subset from the pinned `2026-10-01` extract, licensed under **CC BY-SA 4.0** (see [tests/fixture/LICENSE](https://github.com/wurdanet/wurda/blob/main/tests/fixture/LICENSE) and [tests/fixture/ATTRIBUTION.md](https://github.com/wurdanet/wurda/blob/main/tests/fixture/ATTRIBUTION.md)).
- Full `wurda-lexicon-data` releases combine the pinned Wiktionary extract with a reviewed YAML curated layer under CC BY-SA 4.0.

Because Wiktionary material is licensed under **CC BY-SA 4.0**, modified or redistributed lexicon packs and derived dataset files must retain attribution and ShareAlike terms under CC BY-SA 4.0, while the surrounding `wurda` code remains `MPL-2.0`.

## Old Norse Dictionary Sources

Old Norse (`non`) lexicon packs combine:

- **English Wiktionary** (`https://en.wiktionary.org/`) via pinned `kaikki.org` extracts (`wiktextract`), licensed under **CC BY-SA 4.0**. The built Old Norse pack carries `CC BY-SA 4.0`.
- **Geir T. Zoëga**, *A Concise Dictionary of Old Icelandic* (Oxford: Clarendon Press, 1910): the 1910 book is in the public domain. Scans by **Sean Crist** and the **Germanic Lexicon Project**; digital text via **Northvegr**, **Tim Stridmann**, and the npm package `old-icelandic-zoega` 1.2.5 (`https://github.com/stscoundrel/old-icelandic-zoega`, code under MIT). No licence is stated for the digital text.
- No Rundata content is included in the Old Norse lexicon pack.

## Gothic Sources

Gothic (`got`) lexicon packs combine:

- **English Wiktionary** via pinned `kaikki.org` extracts (`wiktextract`), licensed under **CC BY-SA 4.0**.
- **The Gothic Bible**, only in packs with verses: spellings and verse numbers from Wilhelm Streitberg, *Die gotische Bibel* (2nd ed., Heidelberg 1919), in the digital edition of [Project Wulfila](https://www.wulfila.be/gothic/), University of Antwerp. A pack stores which spelling occurs, its first verse, and the number of verses. It holds neither the running text nor any word analysis. The first published pack has no verses. The build tool refuses a release build with verses until Project Wulfila has agreed to this use.

## Old English Sources

Old English (`ang`) lexicon packs combine:

- **English Wiktionary** via pinned `kaikki.org` extracts (`wiktextract`), licensed under **CC BY-SA 4.0**. The built pack carries `CC BY-SA 4.0`.
- **John R. Clark Hall**, *A Concise Anglo-Saxon Dictionary* (2nd ed., Cambridge 1916), public domain, in the text of Project Gutenberg eBook 31543. The builder removes the Project Gutenberg header and licence text.

The verse rules for Old English follow **Jakob Schipper**, *A History of English Versification* (Oxford: Clarendon Press, 1910), public domain.

## Old Frisian Dictionary Sources

Old Frisian (`ofs`) lexicon packs combine:

- **English Wiktionary** (`https://en.wiktionary.org/`) via a pinned `kaikki.org` extract, licensed under **CC BY-SA 4.0**. The built pack carries `CC BY-SA 4.0`.
- **Karl von Richthofen**, *Altfriesisches Wörterbuch* (Göttingen, 1840), public domain, transcribed from the scan at the Internet Archive (`https://archive.org/details/b22007787`). Its meanings are German.

## Old Gutnish Word List

The Old Gutnish (`gmq-ogt`) lexicon pack is built from a word list in `wurda-lexicon-data` and combines:

- **Hugo Pipping**, *Guta lag och Guta saga jämte ordbok* (Copenhagen, 1905-1907), public domain text ([scan](https://archive.org/details/gutalagochgutas00pippgoog)): headwords, forms, places, and Swedish meanings.
- English meanings translated from Pipping's Swedish by Wurda contributors, licensed under **CC BY-SA 4.0**.
- **Adolf Noreen**, *Altschwedische Grammatik* (Halle, 1904), public domain text ([scan](https://archive.org/details/altschwedischegr00noreuoft)), cited for the sound rules that link the words to Old Norse.

## Morphological Reference Material (`MIT`)

Morphological tables and curated lexicon entries incorporate forms and paradigm logic from **ProtoGermanicDictionary** by Andrey Skurlatov ([commit `6879580`](https://github.com/andskur/ProtoGermanicDictionary/tree/6879580a97fd882f0593ff50e8986458472231ce), `MIT` License, [LICENSE](https://github.com/andskur/ProtoGermanicDictionary/blob/6879580a97fd882f0593ff50e8986458472231ce/LICENSE)):

- **Compiled into the `wurda` library and CLI binary:** `wurda-morphology` tables embedded in `builtin.wurdatp` cite `ProtoGermanicDictionary@6879580` in `data/gem-pro/adjectives.toml` (8 citations), `data/gem-pro/pronouns.toml` (1 citation), and `data/gem-pro/verbs.toml` (1 citation).
- **Curated lexicon data:** `wurda-lexicon-data` entries citing source key `pgd` incorporate paradigm overrides from the same commit.

Downstream redistributors of the compiled `wurda` binary or tables must preserve the following MIT License notice:

```txt
MIT License

Copyright (c) 2024 Andrey Skurlatov

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Inscriptions Corpus (`ODbL-1.0` AND `DbCL-1.0`)

Optional inscriptions packs (`WURDAIP\0`) built from `wurda-inscriptions` are based on:

- **Samnordisk runtextdatabas (Scandinavian Runic-text Database)**, Uppsala University, <https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas>, archive `srd2014.zip` (Rundata 3.1, updated `2018-01-19`), released under **ODbL 1.0** with its contents under **DbCL 1.0**.
- Required attribution line emitted by every human CLI output displaying inscription data:
  `Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas`.
- The corpus data remains separate from the `MPL-2.0` Rust code and the `CC BY-SA 4.0` Wiktionary lexicon packs.
- Viking Age inscriptions packs follow the same separation and attribution rules under **ODbL 1.0** and **DbCL 1.0**. No corpus data is placed inside the Old Norse lexicon pack; links between dictionary headwords and stones are resolved only when both packs are open together. Always refer to the derived output as based on the Scandinavian Runic-text Database, never as Rundata itself.

## Runic Rule and Corpus Editions (`wurda-alphabet`)

Alphabet script, phonology, and orthography definitions in `wurda-alphabet` cite standard runological editions (`wurda-alphabet/data/sources.toml`), including:

- **[Scandinavian Runic-text Database (Rundata)](https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas)**, Uppsala University.
- **Wolfgang Krause and Herbert Jankuhn**, *Die Runeninschriften im älteren Futhark*, Vandenhoeck & Ruprecht, Göttingen, 1966.
