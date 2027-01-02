# Changelog

All notable changes to `wurda` are documented in this file.

The format follows Keep a Changelog (`https://keepachangelog.com/en/1.1.0/`), and this project adheres to Semantic Versioning (`https://semver.org/spec/v2.0.0.html`).

## [0.17.0] - 2027-01-02

Updates `wurda-speak` to `0.2.0`. Core crates remain at `wurda-alphabet 0.6.0`, `wurda-morphology 0.6.0`, `wurda-lexicon 0.9.0`, `wurda-lexicon-builder 0.9.0`, `wurda-prosody 0.3.0`, and `wurda-pronounce 0.1.0`.

### Added

- Saved spoken audio cache in the system cache folder under `wurda/speak` (override with `WURDA_CACHE`), capped at 50 MB with oldest-unused eviction, strict WAV checks, atomic temp-plus-rename writes, and silent fallback if the folder cannot be written.
- `--no-cache` option on `wurda speak`.
- `wurda data verify-voice` command to always run a full signature, size, and SHA-256 check on the installed voice pack and refresh its verification record.
- `wurda data clear-voice-cache` command to delete saved audio files from the system cache folder.
- Sidecar `<pack>.verified.json` record written next to the voice pack after full verification during `data install-voice`, `data verify-voice`, and `speak` fallback. Packs installed with 0.15.0 or 0.16.0 work without downloading again.

### Changed

- `wurda speak` uses `wurda-speak 0.2.0` (`PackVerification::SkipSha256`) when the sidecar verification record matches, loading the three ONNX models and speaker pool in parallel while keeping the sound bit-identical. On Windows, `wurda speak` always runs the full file check on a cache miss.
- `wurda speak` skips loading `.wpk` lexicon packs (it only needs pronunciation rules and optional pronunciation JSON files).
- `wurda speak` prints one short line (`text   /ipa/   reconstructed, computer voice`), `Wrote ...` with `--out`, and nothing with `-q`. The full synthetic-voice notice stays in `wurda data install-voice`, `wurda speak --help`, `--json` output, the guide, and the voice pack files.
- When `speak` is not enabled in a build, the error now says to run `cargo install wurda --features speak` and notes that Intel Macs need their own ONNX Runtime via `ORT_LIB_PATH`.
- The voice pack install lock file is kept in place when dropped instead of being unlinked, avoiding a small concurrent-install race.

## [0.16.0] - 2026-12-31

Core crates remain at `wurda-alphabet 0.6.0`, `wurda-morphology 0.6.0`, `wurda-lexicon 0.9.0`, `wurda-lexicon-builder 0.9.0`, `wurda-prosody 0.3.0`, `wurda-pronounce 0.1.0`, and `wurda-speak 0.1.0`.

### Added

- Bindrune support on finds, writing, spans, input normalisation, JSON schemas, WebAssembly bindings, Swift bindings, and the CLI.
- `data/bindrunes.tsv` and `data/ATTRIBUTION.md` containing own counts from Samnordisk runtextdatabas (Rundata, Uppsala University, 2014 text file), licensed under ODbL 1.0 and excluded from the MPL-2.0 code licence. Packed at build time via `build.rs` into a compact columnar binary.
- `Core::bindrunes`, `bindings::bindrunes`, `Wurda.bindrunes` (WebAssembly), and `wurda bindrunes <SCRIPT>` (CLI) returning `{ script, combinations: [{ runes, letters, finds, drawn }], source }`.
- `WriteRequest.bindrunes` (default `false`) and `--bindrunes` CLI flag to join non-overlapping adjacent `auto` rune pairs left to right within each word (including under `Separator::None`, across alternatives and variants). Supported for Elder Futhark, Younger Futhark long-branch and short-twig, and medieval runes; refuses staveless, futhorc, and Gothic with `invalid_input`.
- `expand_span_to_bindrunes` public helper ensuring `runes_span`, `token_runes_span`, `find_rune_seq_span`, and CLI `highlight_span` never split a bindrune.

### Changed

- `src/rundata_runes.rs` emits `U+200D` (zero width joiner) for `^` strictly between rune letters in output (never next to spaces, dividers, brackets, gaps, or Latin letters, and never in staveless finds). Stripping `U+200D` matches `v0.15.0` byte-for-byte across all 6,597 finds in the five released inscription packs (906 finds now show bindrunes; 2,402 total occurrences; 350 distinct combinations, 225 without a drawn shape yet).
- Rune inputs strip `U+200D` across `search`, `entry`, `analyse`, `write`, `read`, `transliterate`, `latin_query`, `rune`, and `kennings`.
- Joined runes in written text are labelled `reconstructed` (never `attested`).
- WebAssembly bindings size gate stepped from `695,000 B` to `700,000 B` after enabling `--low-memory-unused --strip-debug --strip-producers --strip-dwarf` in `budgets.yml` (Linux CI measured `699,575 B` gzip `-9`; probe `580,368 B` gzip `-9`).

## [0.15.0] - 2026-12-30

This release adds `wurda-pronounce 0.1.0` (which uses `wurda-alphabet 0.7.0`) and `wurda-speak 0.1.0`. `wurda`'s own core crates stay at `wurda-alphabet 0.6.0`, `wurda-morphology 0.6.0`, `wurda-lexicon 0.9.0`, `wurda-lexicon-builder 0.9.0`, and `wurda-prosody 0.3.0`.

### Added

- `wurda pronounce TEXT [--lang]` returning reconstructed phonetic spelling (IPA), rule traces, and Wiktionary attribution when `pronunciation-<lang>.json` is installed (all 5 languages: Proto-Germanic, Old Norse, Gothic, Old English, Old Frisian).
- `wurda speak TEXT [--lang] [--out FILE]` and `--ipa` behind the optional `speak` cargo feature (not included in the normal prebuilt downloads or WebAssembly/Swift builds).
- `wurda data install-voice` for HTTPS-only, signature-verified, SHA-256-checked, resumable installation of the flat FP32 reference voice pack (`2026.12.3`, about 834 MB).
- `wurda data install` support for `pronunciation-<lang>.json` and `pronunciation-hints-<lang>.json`.
- `docs/book/src/voice.md` documenting pronunciation, speech, licences, and limits.

### Changed

- Voice pack downloads configure `native-tls` with `RootCerts::PlatformVerifier` on `ureq` 3.6 and use an OS-backed `File::try_lock()` install lock so interrupted downloads resume without manual lock cleanup.
- Building with `--features speak` fetches prebuilt ONNX Runtime binaries via `ort-sys` and does not work on Intel Macs without `ORT_LIB_PATH`. On Linux, building with `--features speak` requires GCC 13 or newer (`libstdc++` symbols such as `_M_replace_cold` and `__cxa_call_terminate`); Ubuntu 24.04 works while Debian bookworm (GCC 12) does not.
- Removed staged git dependencies and the release-workflow staged dependency guards now that `wurda-alphabet 0.7.0`, `wurda-pronounce 0.1.0`, and `wurda-speak 0.1.0` are published on crates.io (`wurda` keeps `wurda-alphabet 0.6.0` directly to match `wurda-lexicon-builder 0.9.0`, while `wurda-pronounce 0.1.0` uses `wurda-alphabet 0.7.0`).

## [0.14.0] - 2026-12-27

Engine crates remain unchanged (`wurda-alphabet 0.6.0`, `wurda-morphology 0.6.0`, `wurda-lexicon 0.9.0`, `wurda-lexicon-builder 0.9.0`, `wurda-prosody 0.3.0`).

### Added

- Additive optional `runes_reason` field on `InscriptionDetail`, `InscriptionDetailWithSpans`, `InscriptionSummary`, and `AttestationContext` (and corresponding JSON schema and TypeScript bindings) explaining when `runes` is omitted (such as `no_certain_runes` or `contains_latin_letters`).
- CLI `wurda inscription` prints `Runes: not rendered (...)` when `runes` is absent and `runes_reason` is set.

### Changed

- Unified Rundata inscription rune rendering (`scandinavia`, `viking-age`, `medieval`, `gotland-medieval`) draws from section lines instead of tokens across `inscription`, `inscription_full`, `inscriptions`, and `attestations`, keeping carved word dividers (`·` as `᛫`, `:` as `᛬`, `+` as `᛭`, and `×`/`¤`/`'`/`÷` verbatim), damage (`…`, `-`), brackets, cipher runes inside `< >`, and Latin capitals inside `{ }`, while taking only the first reading for `a/b` and `§P`/`§Q`/`§R` variants.
- Viking Age inscriptions render dotted and extra runes from Rundata's key (`bskr_rdm.pdf` pp. 4-5) for display only without changing the 16-rune Younger Futhark rows in `wurda-alphabet`. Letters without a Viking Age sign (`p`, `æ`, `c` from medieval standard; `w` from early) and unmapped medieval letters (`q`, `x`, `z` as `…`) are explicitly noted in `runes_note`.
- Early (`scandinavia`) inscriptions draw `ñ` as `ᛜ` and capital `A` as `ᛡ` with a note that the source does not distinguish the two early shapes, while preserving exact token highlight spans.
- Continental and Old English inscriptions remain byte-for-byte unchanged.

## [0.13.0] - 2026-12-27

Engine crates are updated to `wurda-alphabet 0.6.0`, `wurda-morphology 0.6.0`, `wurda-lexicon 0.9.0`, and `wurda-lexicon-builder 0.9.0`. `wurda-prosody` remains at `0.3.0`.

### Added

- Rune-lore pack format (`WURDARL\0`, v1.1, zstd-compressed uniform tagged record table, `<= 250,000 B`) and `rune`, `poem`, `kennings`, and `wurda build rune-lore` commands across the SDK, CLI, WebAssembly bindings, and Swift bindings.
- `LetterSummary.names` (with `name`, `language`, `source`, `uncertain`, and `description`), cross-alphabet `related_runes` links, `CoreConfig.rune_lore_pack`, and `CoreInfo.rune_lore_pack`.

### Changed

- Public structs `CoreConfig`, `LetterSummary`, and `CoreInfo` gain additive fields without `#[non_exhaustive]`.
- Approved WebAssembly size checks: `wurda_wasm_bg.wasm` (`wasm-opt -O1 --converge`) rises from `685,000 B` to `695,000 B` (ceiling `700,000 B`), and `wurda-wasm-probe` in `examples/budget_bench.rs` rises from `575,000 B` to `585,000 B` (ceiling `600,000 B`).

## [0.12.0] - 2026-12-27

Engine crates are updated to `wurda-alphabet 0.5.0`, `wurda-morphology 0.6.0`, `wurda-lexicon 0.8.0`, and `wurda-lexicon-builder 0.8.0`. `wurda-prosody` remains at `0.3.0`.

### Added

- Old Frisian (`ofs`) in the Anglo-Frisian futhorc, marked as a convention: `search`, `entry`, `forms`, `analyse`, `write`, `read`, `translit`, and `compare`. Packs combine Wiktionary with Richthofen's dictionary of 1840.
- `labels::work_name`, the readable name of a dictionary that packs cite.
- `other_spellings` on Old Frisian entries.
- Show photo credits, licences and source links in `wurda inscription` from an optional photo index (`--photos FILE`, or `inscription-photos.json` in the data directory), with an optional `photos` object in the JSON response.

### Changed

- Previews show the first English meaning of a word, or else the first meaning with its language name (`German: …`).
- `wurda entry` prints `Richthofen (1840)` instead of the work key `richthofen-1840` in its `Sources:` line (existing languages keep their `0.11.0` `Sources:` output).

## [0.11.0] - 2026-12-27

Engine crates are updated to `wurda-alphabet 0.4.0`, `wurda-morphology 0.5.0`, `wurda-prosody 0.3.0`, `wurda-lexicon 0.7.0`, and `wurda-lexicon-builder 0.7.0`.

### Added

- Old English (`ang`) in the Anglo-Saxon futhorc: `search`, `entry`, `forms`, `analyse`, `write`, `read`, `translit`, `alliterate`, `rhyme`, `metre`, and `compare`. Packs combine Wiktionary with Clark Hall's dictionary of 1916 (`wurda build lexicon --clark-hall`).
- `other_spellings` on Old English entries, `ð` and `ƿ` as input for `þ` and `w`, and verb table rows without a person.
- `metre` takes the stave of a word with an unstressed prefix from the syllable after it when the dictionary knows the parts (Old English only), and its suggested commands name the language.
- `wurda build inscriptions` reads `script`, `orthography`, and `letters` from the `config/source.json` of a corpus, so a corpus can be in the Anglo-Saxon futhorc. Without them it stays with the Elder Futhark.

### Changed

- `wurda build lexicon --preview` accepts `--clark-hall-sha256` for test packs.
- The `gzip -9` gate for `wurda_wasm_bg.wasm` rises from `675,000 B` to `685,000 B`, because Old English and the search order of Old Norse both add to the engine (`679,565 B` together, ceiling `700,000 B`).

## [0.10.0] - 2026-12-26

Engine crates are updated to `wurda-lexicon 0.6.0` and `wurda-lexicon-builder 0.6.0`. `wurda-alphabet` stays at `0.3.0`, `wurda-morphology` at `0.4.0`, and `wurda-prosody` at `0.2.0`.

### Added

- `SearchMatchKind::HeadwordVariant` (`"headword_variant"` in JSON) for headword matches found through a language spelling variant.
- Variant lookup fallbacks in `entry` and `analyse` when no exact match is found (using `Pack::by_lemma_variants` and `Pack::by_form_variants` for Old Norse packs).

### Changed

- Old Norse (`non`) and companion packs linked through `related_language` (such as Old Gutnish) use five-step English gloss ordering: strip brackets, split at semicolons and commas, skip leading `to`, `a`, `an`, `the`, and drop trailing full stops and Norse example clauses. Within a step, entries in both dictionaries (Wiktionary and Zoega) come before single-dictionary entries, non-poetic entries come before poetic, alternative, or reconstructed ones, larger entries come first, and Old Norse precedes Old Gutnish. Other languages can opt in via `RANKED_GLOSS_LANGUAGES` in `wurda-lexicon`. Proto-Germanic and Gothic search results and scores do not change.
- Old Norse queries try spelling variants at query time without changing `fold_term` or released packs: `œ`/`ø`/`ǿ`/`oe`, `ft`/`pt`, and initial negative prefix `ó-`/`ú-` (when length is at least 4, the raw query starts with accented `ó`/`ú`, and the target shares that initial). `ö` stays folded to `o` so it continues to match `ǫ`. Exact matches come first, then variants, then typos.
- Raise the `wurda_wasm_bg.wasm` `gzip -9` gate in `.github/workflows/budgets.yml` from `660,000 B` to `675,000 B` (local build `667,483 B` after `wasm-opt -O1`, below the `685,000 B` limit and `700,000 B` ceiling).

## [0.9.0] - 2026-12-26

Engine crates are updated to `wurda-alphabet 0.3.0`, `wurda-morphology 0.4.0`, `wurda-lexicon 0.5.0`, and `wurda-lexicon-builder 0.5.0`. `wurda-prosody` remains at `0.2.0`.

### Added

- Gothic (`got`): the Gothic alphabet and an Elder Futhark convention, input in Gothic letters or with `th` and `hw`, and forms that the source has outside the table (`other_forms`).
- Verses for Gothic packs that have them: a form is marked as attested with its verse in the Gothic Bible (`in_text`, `text`). The first published Gothic pack has no verses, so its table forms are reconstructed.
- `Core::pairing_for_text`, and the options `--text` and `--cross-pack` of `wurda build lexicon`.

### Changed

- The operations (`entry`, `write`, `search`, `analyse`, `read` and others) and the choice of a script in the command line take their rules for each language from one settings table (`src/languages.rs`). Results for Proto-Germanic, Old Norse and Old Gutnish do not change.
- `name`, `alliterate`, `rhyme` and `metre` answer `not_available` for Gothic, which has no verse rules or name elements.

## [0.8.0] - 2026-12-25

Engine crates are updated to `wurda-alphabet 0.2.0`, `wurda-morphology 0.3.0`, `wurda-lexicon 0.4.0`, and `wurda-lexicon-builder 0.4.0`. `wurda-prosody` remains at `0.2.0`.

### Added

- Support Old Norse (`non`) with four rune choices (long-branch, short-twig, staveless, and medieval), lexicon format `2.3`, and inscriptions format `2.1` (requiring `wurda 0.8.0` or newer).
- Open the optional Old Gutnish pack (`gmq-ogt`) beside Old Norse: `entry` lists the linked words from Gotland with their places in *Guta lag* and *Guta saga* (`regional`), Gutnish words have their own entries (`text_evidence`), and `search` and `analyse` with `--lang non` find Gutnish forms and meanings after the Old Norse ones.
- Show how a word was carved on Gotland: `regional[].carved_on` on the Old Norse entry and `carved_on` on the Gutnish one, from any open inscriptions pack.
- Medieval carvings, from Gotland or elsewhere, do not mark a Younger Futhark spelling as attested, and `R` (ᛦ) is no longer taken for `r` (ᚱ) when a spelling is compared with the stones.
- Write Gutnish headwords in medieval runes with the *s* and *y* of Gotland's own medieval inscriptions (ᛋ and ᚤ), and mark a headword in runes as attested when an inscription from Gotland carries that spelling.
- `attests` lists the inscriptions from Gotland that carry a Gutnish word, with the same filters as for Old Norse.
- Medieval inscriptions attest spellings in medieval runes. An inscription without a readable word no longer has a note about drawn runes.
- Glosses in the language of the edition are printed after the English meaning (`in the edition: ...`). A search that matches one shows the English meaning.

### Fixed

- Draw Maeshowe `o` as ᚮ and map only `ô` to `ø` (ᚯ), adding a note when a carved `ø` uses the three-stroke form.
- Document the unsettled regional convention for Faroes (`FR`), Shetland (`Sh`), Isle of Man (`IM`), Ireland (`IR`), Scotland (`Sc`), and England (`E`).
- Show country names for Faroes (`FR`) and Italy (`IT`), label Norwegian-only translations `[Norska]`, and use plain English labels for medieval rune alternatives in `wurda write` instead of codes like `med.g-k`.
- Show year ranges beside Rundata dating wording for Viking Age and medieval inscriptions without changing Proto-Norse or continental records.

### Changed

- Pin `binaryen` `version_134.a` with SHA-256 verification in CI workflows.
- Build the Swift library with link-time optimisation, which Cargo had skipped because the crate was built as two library types at once. The library is much smaller, with no change in its interface.
- Build the WebAssembly and Swift libraries with a copy of `unicode-normalization` that leaves out the compatibility tables (`vendor/unicode-normalization`). `wurda_wasm_bg.wasm` stays well under the `660,000 B` CI gate and `700,000 B` ceiling, with no change in results.

## [0.7.0] - 2026-12-24

Engine crates remain at `wurda-alphabet 0.1.0`, `wurda-morphology 0.2.0`, `wurda-lexicon 0.3.0`, `wurda-lexicon-builder 0.3.0`, and `wurda-prosody 0.2.0`. Signed data packs are [`2026.10.01-3`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-3) (format `2.2`), [`2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1) (Scandinavia, format `1.0`), and [`2026.12.24-2`](https://github.com/andskur/wurda-inscriptions-continental/releases/tag/2026.12.24-2) (Germany and neighbours, format `2.0`, `146,436 B`). `wurda/wasm` (`wurda-wasm`) and `wurda/swift` (`wurda-ffi`) remain `publish = false` and unpublished on crates.io.

### Added

- Support opening multiple inscriptions packs (`WURDAIP`) at once in `Core`, the CLI, WebAssembly (`Wurda.withInscriptionsPacks`), and Swift FFI (`WurdaCore::open_multi`), keeping each corpus separate under its own `corpus_id`, source metadata, and licence.
- Add `WURDAIP` format `2.0` with per-record `corpus`, `corpus_label`, `region_label`, `source_id`, `source_url`, `title_en`, `title_de`, `certainty_note`, coordinates (`lat_e6`/`lon_e6`), line-level damage and pre-rendered runes fields (`cleaned`, `runes`, `runes_basis`, `runes_reason`, `damage`), `PackedLinkSource::Corpus`, and multi-match `find_all` for shared signa (with `additional_matches` in inscription responses).
- Keep a lossless format `1.0` decoder that defaults `corpus_id` to `scandinavia` so released `2026.12.20-1` remains readable without changes.
- Add strictly additive JSON fields across `info`, `entry`, `attests`, `inscription`, `inscriptions`, and `compare` responses and update `schemas/cli/envelope.schema.json`.

### Changed

- Update `wurda build inscriptions` to derive manifest `url` (`release_repo`), `name` (`manifest_name`), and `language` from `config/source.json` (defaulting to Rundata values only for `scandinavia`, failing cleanly if a non-Scandinavian corpus omits `release_repo`, and defaulting non-Scandinavian `language` to `und`) and to set `min_sdk` from the pack format major version (`0.7.0` for format `2.0`).
- Update `wurda data install` to replace only an older pack with the same `corpus_id`, preserving other corpora and unreadable newer pack formats.
- Update CLI output to print per-record source and licence lines, coordinates, source URL, both translations, notes, runes basis/reason, and numbered matches for shared signa.
- Raise the `wurda_wasm_bg.wasm` `gzip -9` gate in `.github/workflows/budgets.yml` from `595,000 B` to `614,518 B` (within the approved `700,000 B` ceiling; Linux CI measured `604,512 B`).
- Bump intra-repo `wurda` dependency version specs in `wasm/Cargo.toml`, `swift/Cargo.toml`, and `benches/wasm-probe/Cargo.toml` to `0.7.0`.

### Upgrade note

- Once a `WURDAIP` format `2.0` pack (such as continental `2026.12.24-2`) is installed in a data folder alongside `2026.12.20-1`, `wurda 0.6.0` run against that same folder exits with status `4` (`multiple inscriptions packs found`) without deleting any files. Upgrade every tool sharing that data folder to `0.7.0` or newer.

## [0.6.0] - 2026-12-24

Engine crates `wurda-lexicon` and `wurda-lexicon-builder` are updated to `0.3.0` on crates.io. Other engine crates remain at `wurda-alphabet 0.1.0`, `wurda-morphology 0.2.0`, and `wurda-prosody 0.2.0`. Signed data packs are [`2026.10.01-3`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-3) (format `2.2`) and [`2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1). `wurda/wasm` (`wurda-wasm`) and `wurda/swift` (`wurda-ffi`) remain `publish = false` and unpublished on crates.io.

### Added

- Carry Wiktionary's optional verbatim `roman` spelling on `DescendantInfo.roman` across the library, CLI, JSON envelope, schemas, generated TypeScript types, and Swift FFI without runtime transliteration.
- Move `src/language-names.tsv` (405 Wiktionary language codes) and bottom-up spelling-variant subtree merging into `wurda::descendants` (`language_names`, `language_name`, `DescendantTerm`, `MergedDescendant`, `DescendantsResponse`, `merge_descendants`, `count_merged_nodes`, `count_merged_languages`).
- Add `Core::descendants`, `bindings::descendants`, `bindings::language_names`, `wurda-wasm` `descendants` and `languageNames` wrappers, and corresponding JSON Schema definitions.
- Display `term (roman)` in `wurda entry --tree` and flat `Descendants:` lines when a descendant carries a `roman` spelling.

### Changed

- Pass `roman: node.roman` through `src/cli/authoring.rs` `map_descendant` so curated pack rebuilds keep descendant spellings.
- Raise the `wurda_wasm_bg.wasm` `gzip -9` gate in `.github/workflows/budgets.yml` from `585,000 B` to `595,000 B` (within the approved `600,000 B` ceiling; Linux CI measured `589,840 B`).
- Bump intra-repo `wurda` dependency version specs in `wasm/Cargo.toml`, `swift/Cargo.toml`, and `benches/wasm-probe/Cargo.toml` to `0.6.0`.

### Breaking changes

- `DescendantInfo` gained the public field `roman: Option<String>` (`cargo semver-checks` reports `constructible_struct_adds_field`). The JSON representation remains backwards-compatible because `roman` is omitted when `None`.

## [0.5.0] - 2026-12-23

Engine crate `wurda-prosody` is updated to `0.2.0` on crates.io (no git dependencies remain, and `allow-git` is cleared in `deny.toml`). Other engine crates remain at `wurda-alphabet 0.1.0`, `wurda-morphology 0.2.0`, `wurda-lexicon 0.2.0`, and `wurda-lexicon-builder 0.2.0`. Signed data packs remain [`2026.10.01-2`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-2) (format `2.1`) and [`2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1). `wurda/wasm` (`wurda-wasm`) and `wurda/swift` (`wurda-ffi`) remain `publish = false` and unpublished on crates.io.

### Added

- Add `Core::metre`, `Core::metres`, `wurda metre [TEXT] [--file PATH] [--inscription ID] [--section LABEL] [--metre NAME] [--json]`, `wurda metre --list`, and `bindings::metre` / `bindings::metres` (also dispatched via `bindings::call`) backed by `wurda-prosody 0.2.0` rule pack format `2.0` (content version `2026.12.5`) with all six metres released (`germanic_long_line`, `fornyrdislag`, `malahattr`, `ljodahattr`, `galdralag`, `drottkvaett`).
- Export `metre` and `metres` from `wurda-wasm` under the `585,000 B` gzip `-9` gate (within the `600,000 B` ceiling approved by the maintainer on 22 December 2026).
- Add strict JSON Schemas for `metre` and `metres`, regenerated `wasm/types.d.ts`, conformance vectors, `tests/metre_golden.rs`, and `docs/book/src/metre.md`.

### Changed

- Keep cited Proto-Germanic unstressed words unstressed when no entry ID, accepted inscription link, or explicit stress mark is supplied, emitting an `unstressed_word_clash` note when the dictionary also has a stressed homograph.
- Show incomplete passing verse checks as `Fits so far (N of M lines)` / `Close so far (N of M lines)` in human CLI output while keeping JSON verdicts (`fits`, `close`, `does_not_fit`, `cannot_tell`) and `fragment` unchanged.
- Print CLI verdicts in plain wording (`Fits`, `Close`, `Does not fit`, `Cannot tell`) and print missing odd-line dróttkvætt half rhyme (`missing_odd_line_rhyme`) as `[allowed (missing)]` instead of `[pass]`. JSON values are unchanged.
- Remove metre review status types and fields (`MetreReviewStatus`, `review`, `review_note`) from metre responses, schemas, generated TypeScript types, vectors, CLI output, tests, and docs per the maintainer's decision on 23 December 2026. Dictionary review status (`ReviewStatus`, `ReviewInfo`) is unchanged.
- Bump intra-repo `wurda` dependency version specs in `wasm/Cargo.toml`, `swift/Cargo.toml`, and `benches/wasm-probe/Cargo.toml` to `0.5.0`.

## [0.4.3] - 2026-12-22

Released from `release/0.4.3` (branched from `v0.4.2`; does not include the unreleased verse metre checker above). Engine crates remain at `wurda-alphabet 0.1.0`, `wurda-morphology 0.2.0`, `wurda-lexicon 0.2.0`, `wurda-lexicon-builder 0.2.0`, and `wurda-prosody 0.1.0` (all from crates.io, no git dependencies). Signed data packs remain [`2026.10.01-2`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-2) (format `2.1`) and [`2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1). `wurda/wasm` (`wurda-wasm`) and `wurda/swift` (`wurda-ffi`) remain `publish = false` and unpublished on crates.io.

### Changed

- **Stop calling generated word forms attested.** No public Rust types or JSON fields changed, but programs reading `--json` output will see different `label` values:
  - Paradigm forms (including name builder tables) are now always labelled `reconstructed` with `inscriptions: []` and `checked_against` set, dropping attested paradigm forms on the released packs from `1,800` to `0` across the `75` attested words.
  - Rune renderings (`entry` runes and `write` by entry ID) and `read` lemma candidates are now labelled `attested` only when the transliteration matches the normalised carved form of a `direct` link for that entry (case-insensitive), listing only the inscriptions with that spelling. On the released packs, attested headword rune lines drop from `75` to `18` (`after`, `aljamarkiz`, `alu`, `an`, `arbiją`, `ek`, `hagustaldaz`, `hlaiwą`, `hrōzaz`, `laukaz`, `līną`, `rūnō`, `stainaz`, `wakraz`, `was`, `þar`, `þat`, `þewaz`). Compound-only words never qualify. Free-text `write` stays `reconstructed`.
  - In `read`, `rune_key_inscription` candidates stay `attested`, lemma candidates follow the spelling rule, and `rune_key_form` and `unknown` candidates are now labelled `reconstructed`.
  - Word labels (`search`, `entry`, paradigm header, `analyse`, `alliterate`, `rhyme`, `compare`, `etymology`), the leading asterisk rule, and `--attested-only` are unchanged.
- `wurda forms` prints a `Carved:` line under the heading listing each distinct carved form and its signums (prefixing compounds with `in `, capping at three signums followed by `and N more`), and ends the output with the Rundata attribution line when shown.
- `wurda entry` prints `attested` or `reconstructed` on the `Runes:` line.

## [0.4.2] - 2026-12-22

Engine crates remain at `wurda-alphabet 0.1.0`, `wurda-morphology 0.2.0`, `wurda-lexicon 0.2.0`, `wurda-lexicon-builder 0.2.0`, and `wurda-prosody 0.1.0`. Signed data packs remain [`2026.10.01-2`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-2) (format `2.1`) and [`2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1). `wurda/swift` (`wurda-ffi`) and `wurda/wasm` (`wurda-wasm`) remain `publish = false` and unpublished on crates.io.

### Added

- Add `Core::compare`, `wurda compare WORD WORD [WORD...] [--json]`, `bindings::compare` (also dispatched via `bindings::call`), and `Wurda.compare` in the wasm bindings to compare 2 to 8 words side by side (label, runes and rune count, meaning, class, stave, rhyme and total count, accepted attestations, singular case forms without per-form labels, and alliteration/rhyme groups).

## [0.4.1] - 2026-12-21

Engine crates remain at `wurda-alphabet 0.1.0`, `wurda-morphology 0.2.0`, `wurda-lexicon 0.2.0`, `wurda-lexicon-builder 0.2.0`, and `wurda-prosody 0.1.0`. Signed data packs remain [`2026.10.01-2`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-2) (format `2.1`) and [`2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1). `wurda/swift` (`wurda-ffi`) and `wurda/wasm` (`wurda-wasm`) remain `publish = false` and unpublished on crates.io.

### Added

- Unpublished UniFFI `0.33.0` Apple FFI crate `wurda-ffi` under `swift/` (proc-macros, no UDL) wrapping `wurda::bindings::call`, `verify_release_pack`, and `verify_pack_signature`, plus `morphology.*` conformance operations.
- `swift/scripts/build-xcframework.sh` building `WurdaFFI.xcframework.zip` across five stripped slices (`ios-arm64`, `ios-arm64_x86_64-simulator`, `macos-arm64_x86_64`, `watchos-arm64`, `watchos-arm64-simulator`) with `xcrun --find strip -S` and printing byte sizes and SwiftPM SHA-256 checksum.
- `swift/generated/wurda_ffi.swift` freshness check, `swift/tests/` conformance runner (`45` cases across `sdk.json`, `alphabet.json`, and `morphology.json`), and `.github/workflows/swift.yml` on `xcode-27` with a `<= 16,873,117 B` zip size gate.
- Tag-triggered `.github/workflows/release-xcframework.yml` attaching `WurdaFFI.xcframework.zip` and `WurdaFFI.xcframework.zip.sha256` to each `wurda` GitHub Release.
- Swift package documentation at `docs/book/src/swift.md` (linked from `docs/book/src/SUMMARY.md`).

### Changed

- Removed now-unused `allow-git` entries from `deny.toml` (all Rust dependencies resolve from crates.io) and added `"Apache-2.0 WITH LLVM-exception"` for the UniFFI toolchain dependency tree.

## [0.4.0] - 2026-12-21

Engine crates `wurda-morphology`, `wurda-lexicon`, and `wurda-lexicon-builder` are updated to `0.2.0` on crates.io (no git dependencies remain). The signed Proto-Germanic lexicon pack is updated to format `2.1` release [`2026.10.01-2`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-2) (`4,733,478 B`, key ID `92C302CDDA0F3753`), and the inscriptions pack remains [`2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1). `wurda/wasm` (`wurda-wasm`) remains `publish = false` and unpublished.

### Added

- Dithematic Proto-Germanic name builder in `Core` (`Core::build_name`, `Core::name_elements`) and CLI (`wurda name FIRST SECOND [--female]` and `wurda name --elements`), backed by format `2.1` lexicon `NAME_ELEMENTS` data and `wurda-morphology` `0.2.0` rule tables.
- Four-label output (`attested`, `known`, `new`, `guessed`), accepted inscription citations with Rundata attribution, carved form and carved runes, rule warnings with supporting names and counter-examples, full paradigms, and Elder Futhark spelling traces.
- WebAssembly bindings `buildName(first, second, female?)`, `nameElements()`, and `verifyPack` in `wasm/` with updated `schemas/cli/envelope.schema.json`, `schemas/cli/requests.schema.json`, `wasm/types.d.ts`, conformance vectors, and `docs/book/src/names.md`.
- Shared JSON request parsing and envelope dispatch module (`wurda::bindings`, behind the new `bindings` feature, enabled by `cli`) and pure pack-only signature verification (`wurda::verify_pack_signature`, `verify_pack_signature_with_key`, `PackVerification`).

### Changed

- Replaced the placeholder `NameRequest` and `NameResponse` types (previously returning `not_available`) with full request and response structs for the name builder. This is a breaking change to placeholder types only.
- Switched `wurda-morphology`, `wurda-lexicon`, and `wurda-lexicon-builder` from git dependencies to published crates.io `0.2.0` versions.
- When `wurda name` runs against a format `2.0` pack without `NAME_ELEMENTS`, non-JSON CLI output now states that the installed pack has no name data and gives the exact `wurda data install` command to update to `2026.10.01-2`.
- Removed the temporary git-dependency note from `docs/release-checklist.md`.

## [0.3.1] - 2026-12-21

### Added

- Full-inscription attestation context in `Core` (`entry_full`, `attests_full`, `inscription_full`, `inscriptions`) with `#[non_exhaustive]` types (`AttestationContext`, `AttestsDetailResponse`, `EntryDetailWithContext`, `EntryResponseWithContext`, `InscriptionTokenWithSpan`, `InscriptionDetailWithSpans`, `InscriptionSummary`, `InscriptionsListResponse`) so existing `0.3.0` structs remain unchanged for semver compatibility.
- Full-inscription CLI rendering in `wurda attests` (with `--short` for the compact one-line layout) and `wurda entry` (showing up to 3 full inscriptions or a count summary pointing to `wurda attests <lemma>`), highlighting the attesting token (`\x1b[1;7m...\x1b[0m` on a TTY without `NO_COLOR`, `[[...]]` otherwise) and wrapping long lines with a hanging indent.
- Additive JSON fields (`transliteration`, `runes`, `token_span`, `token_runes_span` on attestations; `span`, `runes_span` on inscription tokens) and the `inscriptions()` WebAssembly method in `wurda-wasm` with updated `schemas/cli/envelope.schema.json` and `wasm/types.d.ts`.
- Added `.github/workflows/docs.yml` to build `docs/book/` with `mdbook@0.5.4`, run an offline internal link check (`lychee`), and deploy to `gh-pages` on `v*` tags and `workflow_dispatch`.

### Fixed

- `wurda data install` is now part of the normal CLI.

### Changed

- Updated `docs/book/` after `v0.3.0` with the `0.3.0` overview, attested `search --attested-only`, `entry` (`Attested in:`), `attests`, `inscription`, and `info` outputs from signed packs `2026.10.01-1` and `2026.12.20-1`, and sibling/licence listings (`wurda-prosody`, `wurda-inscriptions`), and published from `main`.
- Isolated `tests/docs_examples.rs` from packs installed in the user's platform data directory using a temporary `HOME`/`XDG_DATA_HOME`.

## [0.3.0] - 2026-12-20

### Added

- `SearchRequest.attested_only` (`#[serde(default)]`) and CLI `wurda search --attested-only` (query optional when `--attested-only` is passed) to restrict search results to entries attested in the loaded inscriptions pack.
- `Core::attests(id_or_lemma, language)` returning the full `AttestsResponse` (entry metadata, label, accepted attestations, and attribution source). `wurda attests` now calls `Core::attests`.
- Inscriptions pack support in `wurda::release::verify_release_pack`, verifying both lexicon (`WURDAPK\0`) and inscriptions (`WURDAIP\0`) releases against `BUILTIN_RELEASE_PUBKEY` and rejecting manifest `kind` mismatches.
- WebAssembly inscriptions support in the unpublished `wasm/` (`wurda-wasm`, `publish = false`) crate: optional `inscriptions_pack` on `new Wurda(packs, inscriptions_pack)`, `Wurda.withInscriptions(packs, inscriptions_pack)`, `attestations(id_or_lemma)`, `inscription(id_or_signum)`, and `attested_only` in `SearchRequest` (`schemas/cli/requests.schema.json` and `wasm/types.d.ts`).

### Changed

- Replaced `exclude` with an explicit `include` list in `Cargo.toml` (`/src/**`, `/docs/wurda-release.pub`, `/README.md`, `/LICENSE`, `/CHANGELOG.md`), cutting the packaged `.crate` archive from 288,037 B in `0.2.0` to about 137 KB (33 files, excluding tests, mdBook docs, benches, examples, and `wasm/`).
- Bumped `wurda` to `0.3.0` because adding `SearchRequest.attested_only` is a breaking change on an exhaustively constructible struct (`cargo semver-checks` `constructible_struct_adds_field`). Engine crates (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, `wurda-lexicon-builder`, `wurda-prosody`) stay at `0.1.0`, the signed lexicon pack stays `2026.10.01-1`, and the signed inscriptions pack stays `2026.12.20-1`.

## [0.2.0] - 2026-12-20

### Added

- Optional inscriptions pack (`WURDAIP\0`) support in `Core` (`CoreConfig.inscriptions_pack`, `CoreConfig::with_inscriptions_pack`, `CoreInfo.inscriptions_pack`, `InscriptionsPackSummary`, `InscriptionsCountsSummary`). Without an inscriptions pack, all behaviour stays identical with `Label { kind: Reconstructed, checked_against: None }`.
- Filled-in `Attestation` (with `AttestationKind`, `AttestationSource`, `InscriptionSourceInfo`, plus `object_type_sv` and `object_type_en`), `AttestsResponse`, `InscriptionDetail` (with `*_sv` and `*_en` object and material fields), `Core::attestations`, `Core::inscription`, and `EntryDetail.attestations`.
- Real `Label` computation (`Attested` with unique direct-first `InscriptionRef`s and `checked_against: Some(<pack version>)`, or `Reconstructed` with `checked_against`) across `search`, `entry`, `etymology`, `paradigm`, `analyse`, `write`, `read`, `alliterate`, and `rhyme` when an inscriptions pack is loaded.
- Weight-400 `HitKind::InscriptionReading` readings in `PackLexiconAdapter::by_rune_key` when an inscriptions pack is loaded.
- CLI commands `wurda attests <LEMMA|ID>` (direct hits first, then compounds as `in <compound>`) and `wurda inscription <SIGNUM|ID>` (object, place, dating, transliteration, runes from Alphabet, Rundata normalisations and English translation, linked tokens).
- `wurda entry` now displays an `Attested in:` line (direct, then `in <compound>`) and the required Rundata attribution line when an entry has accepted attestations; `wurda info` displays the loaded inscriptions pack summary.
- `src/cli/loader.rs` detects `WURDAPK\0` vs `WURDAIP\0` packs by 8-byte magic, verifying `.minisig` for both from data directories.
- `build inscriptions` now reports `exempt_tokens_by_reason` counts in `report.json`, `report.md`, and `--json` output, and emits `manifest.json` (included in `SHA256SUMS`) for `YYYY.MM.DD-N` release versions; `wurda verify` validates `kind: "inscriptions"` manifest entries.

### Changed

- Plain-English inscriptions output: `wurda attests` and `wurda inscription` display English object types and materials from the corpus vocabulary table, full country names (`Denmark`, `Sweden`, `Norway`, `Germany`), Swedish provinces/Danish regions from Rundata signa and districts, spelled-out Rundata dating period codes (`U`, `U/V`, `U?`, `V`, `M`), all entry glosses joined with `; ` in the `attests` header, and plain-English normalisation labels (`Normalisation (National Old Nordic)`, `Normalisation (Old West Norse)`, `Translation (English)`). JSON output preserves every existing verbatim field and adds `*_sv` and `*_en` properties.
- Bumped `wurda` to `0.2.0` for additive fields on `CoreConfig`, `CoreInfo`, `EntryDetail`, and the expanded `Attestation` struct. Engine crates remain at `0.1.0`.

## [0.1.1] - 2026-12-19

Engine crates (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, `wurda-lexicon-builder`, `wurda-prosody`) remain at `0.1.0`, and the signed Proto-Germanic data pack remains `2026.10.01-1` (key ID `92C302CDDA0F3753`). The `wasm/` (`wurda-wasm`) crate is `publish = false` and stays unpublished.

### Added

- `wurda entry --tree` and `--depth <N>` (`N >= 1`, requires `--tree`): replace the flat first-level `Descendants:` line with a merged box-drawing descendant tree showing language code, English name (from the vendored `src/cli/language-names.tsv` table copied from `wurda-lexicon-data` PR 18 / `2026-10-01` Wiktionary extract, falling back to the code alone when unknown), terms in their stored script without transliteration, and ` (uncertain)` markers. Siblings with identical language, uncertainty flag, and merged subtrees are combined bottom-up with duplicate terms removed in data order. Cut branches show `… N more` with the hidden merged line count. Non-`--tree` output and `--json` output are unchanged.
- Extracted shared JSON envelope (`wurda::envelope`, `ENVELOPE_FORMAT`, `JsonEnvelope`) and release verification (`wurda::release`, `BUILTIN_RELEASE_PUBKEY`, `ReleaseVerification`, `verify_release_pack`) out of the CLI module for WebAssembly bindings, added the unpublished `wasm/` (`wurda-wasm`) crate (`publish = false`), added `schemas/cli/requests.schema.json` and schema-generated TypeScript definitions (`wasm/types.d.ts`), and added the `wasm-bindings` CI job with a Node.js smoke test.

### Changed

- `wurda forms` now renders verb paradigms as a non-finite summary line (`Infinitive`, `Present participle`, `Past participle`) followed by `Present active`, `Past active`, and `Present passive` tables, adjective paradigms (and `Strength`-marked determiners/numerals/pronouns) as a `Comparative` / `Superlative` line followed by `Strong` and `Weak` tables (`Masculine`, `Feminine`, `Neuter`), `Case+Gender+Number` determiners/pronouns without `Strength` as one headingless `Masculine` / `Feminine` / `Neuter` table, and `Case`-only entries (such as `se-`) as a two-column case and `Form` table. Empty rows and blocks are dropped, empty cells render as `U+2013`, combining marks have zero display width for visual column alignment, and any unmatched slot falls back to the list format below the tables. Noun and `Case+Number` pronoun tables and `--json` output are unchanged.

## [0.1.0] - 2026-12-19

Status: Initial `0.1.0` release. Engine crates (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, `wurda-lexicon-builder`, `wurda-prosody`) are published at `0.1.0` on `crates.io`, `BUILTIN_RELEASE_PUBKEY` embeds the production Ed25519 signing key (`92C302CDDA0F3753`), and the signed Proto-Germanic data release `2026.10.01-1` is live at `https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-1`.

### Added

- **Core SDK Facade (`src/core.rs`, `src/ops.rs`, `src/adapter.rs`, `src/labels.rs`, `src/errors.rs`, `src/limits.rs`, `src/types.rs`):**
  - Thread-safe (`Send + Sync`), immutable `Core` opened via `Core::open` and `Core::open_builtin` from `.wpk` pack buffers and optional `WURDARP\0` / `WURDATP\0` rule/table buffers with `#![forbid(unsafe_code)]`, zero runtime I/O, zero clocks, and `wasm32-unknown-unknown` compatibility (`default = []`).
  - Operations: `search`, `entry`, `etymology`, `paradigm`, `analyse`, `alliterate`, `rhyme`, `write`, `read`, `transliterate`, `scripts`, `pairings`, `profiles`, `info`, plus Milestone 2/3 placeholder stubs (`attestations`, `build_name`, `check_manifest`, `install_pack`) returning `ErrorCode::NotAvailable`.
  - `PackLexiconAdapter` wiring `wurda_alphabet::Lexicon` to `wurda_lexicon::Pack` (folded lookup, rune-key weights, merged syncretic morphological slots).
  - Pre-engine input limits, reconstructed `Label` enforcement, and 23 typed `ErrorCode` variants.
- **Prosody Integration (`src/prosody_ops.rs`, `src/cli/prosody.rs`):**
  - Integrated `wurda-prosody` (`WURDAPP\0` rule packs) for `Core::alliterate` / `Core::rhyme` and `wurda alliterate` / `wurda rhyme` with unstressed prefix skipping backed by `Pack::by_lemma` and default same-root hiding (`--same-root` to show).
- **Pack Format 2.0 Support:**
  - Adapted SDK and CLI to `wurda-lexicon` format 2.0 owned views, compact varint records, hash-consed shared descendant DAG, and 32 KiB zstd block compression (`4,713,081 B` full Proto-Germanic pack, `5,764` entries, under the `5 MB` budget).
- **Command-Line Interface (`src/main.rs`, `src/cli/`):**
  - User commands (`--features cli`): `search`, `entry`, `forms`, `analyse`, `alliterate`, `rhyme`, `write`, `read`, `translit`, `scripts`, `profiles`, `info`, pack discovery across `--pack`, `--data`, `WURDA_DATA`, and platform data folders, packless fallback for runic/metadata commands, canonical `--json` envelope (`format: 1`), color control, `-q`, and documented exit codes (`0`, `2`, `3`, `4`, `5`, `6`).
  - Authoring, signing, and conformance commands (`--features authoring`): `data extract`, `data install`, `build lexicon`, `validate`, `diff`, `sign`, `verify`, `vectors generate`, and `vectors check`.
- **Schemas, Fixtures, and Conformance Vectors (`schemas/cli/`, `tests/fixture/`, `tests/vectors/`):**
  - JSON Schema Draft 2020-12 envelope schema (`schemas/cli/envelope.schema.json`) validated with positive and negative tests.
  - Deterministic 29-entry Proto-Germanic Wiktionary fixture subset (`CC BY-SA 4.0`) and 4 full-response conformance suites (`alphabet`, `morphology`, `sdk`, `cli`, 66 cases) verified byte-for-byte in CI.
- **Documentation (`README.md`, `docs/book/`, `docs/budgets.md`, `docs/release-notes-v0.1.md`, `docs/release-checklist.md`):**
  - `mdBook` documentation covering installation, SDK API, attribution/licences (`MPL-2.0`, `CC BY-SA 4.0`, `MIT` `ProtoGermanicDictionary`, Krause & Jankuhn 1966, Rundata), and all 21 CLI commands verified live by `tests/docs_examples.rs`.
- **Release Automation and CI Budgets (`.github/workflows/ci.yml`, `.github/workflows/budgets.yml`, `benches/wasm-probe/`, `examples/budget_bench.rs`):**
  - Linked `wasm32` size gate (`< 500,000 B` gzip `-9`), deterministic fixture `.wpk` regression gate (`<= 8 MiB`), CLI startup gate (`< 100 ms`), per-operation latency gates, and 4,000-entry synthetic scale search/entry gate (`< 10 ms`).
  - `release-plz.toml` and `dist-workspace.toml` configured for 5 release targets (`aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`) with `publish = false`, `git_tag_enable = false`, `git_release_enable = false`, `pr-run-mode = "skip"`, and `publish-jobs = []`.

[Unreleased]: https://github.com/andskur/wurda/compare/v0.6.0...HEAD
[0.6.0]: https://github.com/andskur/wurda/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/andskur/wurda/compare/v0.4.3...v0.5.0
[0.4.3]: https://github.com/andskur/wurda/compare/v0.4.2...v0.4.3
[0.4.2]: https://github.com/andskur/wurda/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/andskur/wurda/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/andskur/wurda/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/andskur/wurda/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/andskur/wurda/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/andskur/wurda/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/andskur/wurda/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/andskur/wurda/releases/tag/v0.1.0
