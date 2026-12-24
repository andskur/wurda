# wurda v0.6.0

This release adds optional verbatim Wiktionary `roman` spellings on descendants across the library, CLI, JSON schemas, WebAssembly bindings, and Swift FFI, and moves the language-name table and variant-merging tree helpers into the library.

Engine crates `wurda-lexicon` and `wurda-lexicon-builder` are updated to `0.3.0`. Signed data packs are [`2026.10.01-3`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-3) (format `2.2`, `4,766,611 B`) and [`2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1).

## Added

- Optional `roman: Option<String>` field on `DescendantInfo` carried from pack format `2.2` section `18` (`DESCENDANT_ROMANS`). Spellings come verbatim from Wiktionary without runtime transliteration. Wiktionary writes Proto-Norse `ᛉ` as `ʀ` (so `*ᚺᛚᛖᚹᚨᛉ` appears as `*hlewaʀ`), while Wurda's own transliteration uses `z`.
- New `wurda::descendants` module with `language_names`, `language_name` (405 Wiktionary codes), `DescendantTerm`, `MergedDescendant`, `DescendantsResponse`, `merge_descendants`, `count_merged_nodes`, and `count_merged_languages`.
- New `Core::descendants`, `bindings::descendants`, `bindings::language_names`, and `wurda-wasm` `descendants` / `languageNames` bindings, with updated JSON Schemas and regenerated `wasm/types.d.ts`.
- `wurda entry --tree` and flat `Descendants:` lines now show `term (roman)` when a `roman` spelling is stored.

## Breaking changes

- `DescendantInfo` gained the public field `roman: Option<String>` (`cargo semver-checks`: `constructible_struct_adds_field`). Update struct literals that construct `DescendantInfo` directly to set `roman`. JSON output stays backwards-compatible because `roman` is omitted when absent.

## Budgets

- `wurda-wasm-probe.wasm`: `1,277,332 B` raw / `472,216 B` gzip `-9` (gate `< 500,000 B`).
- `wurda_wasm_bg.wasm`: `1,886,193 B` raw / `589,840 B` gzip `-9` on Linux CI (gate raised from `585,000 B` to `595,000 B`, within the approved `600,000 B` ceiling).
- `WurdaFFI.xcframework.zip`: `16,320,168 B` locally (gate `<= 16,873,117 B`).

## Example (`2026.10.01-3` pack)

Excerpt from `wurda --pack wurda-lexicon-gem-pro-2026.10.01-3.wpk entry hurną --tree`:

```txt
├─ gmw-pro  Proto-West Germanic  *horn
...
│     └─ gmh  Middle High German  horn
│        ├─ cim  Cimbrian  hòrn
│        ├─ de  German  Horn
│        └─ yi  Yiddish  האָרן (horn)
├─ gmq-pro  Proto-Norse  ᚺᛟᚱᚾᚨ (horna)
...
└─ got  Gothic  𐌷𐌰𐌿𐍂𐌽 (haurn)
```

## Attribution

Dictionary data: English Wiktionary contributors via kaikki.org (wiktextract; Tatu Ylonen, LREC 2022) and Wurda contributors, CC BY-SA 4.0.
Inscriptions data: Based on the Scandinavian Runic-text Database, Uppsala University (ODbL).
