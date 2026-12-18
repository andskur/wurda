# Attribution and Licences

Wurda keeps source code licensing separate from linguistic dataset licensing and carries upstream attribution inside built `.wpk` packs, exports, and `wurda info`.

## Software Code (`MPL-2.0`)

All Rust source code, schemas, and tooling in `wurda`, `wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, and `wurda-ci` are licensed under the **Mozilla Public License, version 2.0** ([LICENSE](../../../LICENSE)).

## Lexicon Data and Fixture Subset (`CC BY-SA 4.0`)

Lexicon packs built from `wurda-lexicon-data` and the verification fixture in `tests/fixture/` are derived from:

- **English Wiktionary** (`https://en.wiktionary.org/`) by Wiktionary contributors, extracted via pinned **[kaikki.org](https://kaikki.org/dictionary/)** JSONL dumps using **`wiktextract`** (Tatu Ylonen, LREC 2022).
- The committed test fixture (`tests/fixture/gem-pro-subset.jsonl` and `tests/fixture/ids/gem-pro.tsv`) is a small 29-entry verbatim subset from the pinned `2026-10-01` extract, licensed under **CC BY-SA 4.0** (see [tests/fixture/LICENSE](../../../tests/fixture/LICENSE) and [tests/fixture/ATTRIBUTION.md](../../../tests/fixture/ATTRIBUTION.md)).
- Full `wurda-lexicon-data` releases combine the pinned Wiktionary extract with a reviewed YAML curated layer under CC BY-SA 4.0.

Because Wiktionary material is licensed under **CC BY-SA 4.0**, modified or redistributed lexicon packs and derived dataset files must retain attribution and ShareAlike terms under CC BY-SA 4.0, while the surrounding `wurda` code remains `MPL-2.0`.

## Morphological Reference Material (`MIT`)

Curated `wurda-lexicon-data` paradigm entries citing `pgd` incorporate forms from **ProtoGermanicDictionary** by Andrey Skurlatov (`MIT` License).

## Runic Rule and Corpus Editions (`wurda-alphabet`)

Alphabet script, phonology, and orthography definitions in `wurda-alphabet` cite standard runological editions (`wurda-alphabet/data/sources.toml`), including:

- **Scandinavian Runic-text Database (Rundata)**, Uppsala University.
- **Wolfgang Krause and Herbert Jankuhn**, *Die Runeninschriften im älteren Futhark*, Vandenhoeck & Ruprecht, Göttingen, 1966.

Future Milestone 2 inscription corpus packages from Rundata carry their own `ODbL` package licensing separately from code and Wiktionary lexicon data.
