# SDK Reference (`Core`)

The `wurda` library exposes a single immutable, thread-safe (`Send + Sync`) facade type, `Core`, backed by `Arc<CoreInner>` and plain serde-serializable request and response types.

## Opening `Core`

- `Core::open(config: CoreConfig) -> Result<Core, WurdaError>`: opens `Core` from caller-supplied lexicon pack byte buffers (`Vec<Arc<[u8]>>`), optional custom `alphabet_rules` (`WURDARP\0`), `morphology_tables` (`WURDATP\0`), `prosody_rules` (`WURDAPP\0`), and `inscriptions_pack` (`WURDAIP\0`) bytes, and `verify_packs: bool` (defaults to `true` via `CoreConfig::new(packs)`). Use `CoreConfig::with_inscriptions_pack` to attach an inscriptions pack cleanly.
- `Core::open_builtin(packs: Vec<Arc<[u8]>>, verify_packs: bool) -> Result<Core, WurdaError>`: convenience constructor using compiled-in Alphabet, Morphology, and Prosody packs.

Every operation returns deterministic integer scores and fixed ordering with no floats, I/O, clock access, or `unsafe` code.

## Operations

| Method | Request / Args | Response |
| --- | --- | --- |
| `info(&self)` | none | `CoreInfo` |
| `search(&self, req)` | `&SearchRequest` | `Result<SearchResponse, WurdaError>` |
| `entry(&self, req)` | `&EntryRequest` | `Result<EntryResponse, WurdaError>` |
| `etymology(&self, id, max_depth)` | `&str, u8` | `Result<EtymologyResponse, WurdaError>` |
| `paradigm(&self, id)` | `&str` | `Result<ParadigmResponse, WurdaError>` |
| `analyse(&self, req)` | `&AnalyseRequest` | `Result<AnalyseResponse, WurdaError>` |
| `alliterate(&self, req)` | `&AlliterateRequest` | `Result<AlliterateResponse, WurdaError>` |
| `rhyme(&self, req)` | `&RhymeRequest` | `Result<RhymeResponse, WurdaError>` |
| `write(&self, req)` | `&WriteRequest` | `Result<WriteResponse, WurdaError>` |
| `read(&self, req)` | `&ReadRequest` | `Result<ReadResponse, WurdaError>` |
| `transliterate(&self, req)` | `&TranslitRequest` | `Result<TranslitResponse, WurdaError>` |
| `scripts(&self)` | none | `Vec<ScriptSummary>` |
| `pairings(&self)` | none | `Vec<PairingSummary>` |
| `profiles(&self)` | none | `ProfilesResponse` |
| `attestations(&self, id)` | `&str` | `Result<Vec<Attestation>, WurdaError>` |
| `attests(&self, id_or_lemma, language)` | `&str, Option<&str>` | `Result<AttestsResponse, WurdaError>` |
| `attests_full(&self, id_or_lemma, language)` | `&str, Option<&str>` | `Result<AttestsDetailResponse, WurdaError>` |
| `entry_full(&self, req)` | `&EntryRequest` | `Result<EntryResponseWithContext, WurdaError>` |
| `inscription(&self, id_or_signum)` | `&str` | `Result<InscriptionDetail, WurdaError>` |
| `inscription_full(&self, id_or_signum)` | `&str` | `Result<InscriptionDetailWithSpans, WurdaError>` |
| `inscriptions(&self)` | none | `Result<InscriptionsListResponse, WurdaError>` |

`attestations`, `attests`, `attests_full`, `inscription`, `inscription_full`, and `inscriptions` return `ErrorCode::NotAvailable` when no inscriptions pack is loaded. Remaining placeholders (`build_name`, `check_manifest`, `install_pack`) currently return `ErrorCode::NotAvailable`.

## Input Limits

All input limits are enforced before calling the underlying engines (`src/limits.rs`):

| Constant | Value | Meaning |
| --- | --- | --- |
| `MAX_SEARCH_QUERY_CHARS` | `64` | Maximum characters in a search query |
| `DEFAULT_SEARCH_LIMIT` / `MAX_SEARCH_LIMIT` | `20` / `100` | Default and maximum search hits |
| `MAX_ID_OR_LEMMA_CHARS` | `128` | Maximum characters in an entry ID or lemma |
| `MAX_WRITE_CHARS` / `MAX_WRITE_WORDS` | `256` / `32` | Maximum characters and space-delimited words for `write` |
| `MAX_ALTERNATIVES` | `16` | Maximum alternative spellings for `write` |
| `MAX_READ_WORDS` / `MAX_RUNES_PER_WORD` | `16` / `64` | Maximum runic words and runes per word for `read` |
| `DEFAULT_READ_CANDIDATES` / `MAX_READ_CANDIDATES` | `20` / `50` | Default and maximum candidate readings per word |
| `MAX_ANALYSE_CHARS` | `48` | Maximum surface form characters for `analyse` |
| `MAX_TRANSLIT_CHARS` | `1088` | Maximum characters for `transliterate` (`MAX_READ_WORDS * (MAX_RUNES_PER_WORD + 4)`) |

## Epistemic Labels

When no inscriptions pack is loaded, every `Label` stays `reconstructed` with `checked_against: null`. When an inscriptions pack is loaded:

- **Word labels** (search hits, entry header, paradigm header, analysis lemmas, alliteration, rhyme, compare, etymology): entries with at least one accepted link (direct or compound) return `kind: "attested"`, unique direct-first `InscriptionRef`s, and `checked_against` set to the pack version; unattested entries stay `reconstructed` with `checked_against` set.
- **Spelling labels** (`entry` runes, `write` by entry ID, `read` lemma candidates): return `kind: "attested"` only when the rendered transliteration matches the normalised carved form of a `direct` link for that entry (case-insensitive), listing only the inscriptions that carry that spelling. Words attested only in compounds never qualify. Free-text `write` always stays `reconstructed`.
- **Paradigm forms** (including name builder tables): always return `kind: "reconstructed"` with `inscriptions: []` and `checked_against` set.
- **`read` candidates**: inscription readings stay `attested`, lemma candidates follow the spelling rule, and form or unknown candidates stay `reconstructed`.

## Old Norse and Younger Futhark

- `elder-futhark` and `gem-pro.elder-futhark` remain first in `scripts()`, `pairings()`, and `profiles()`.
- Old Norse (`non`) adds `non.younger-futhark.long-branch` (default display choice), `non.younger-futhark.short-twig`, and `non.younger-futhark.staveless`. All three orthographies share `key_family: "younger-futhark"` (optional on `ProfileSummary`), so rune keys use `younger-futhark@1:<transliteration>`.
- `younger-futhark.staveless` sets optional `font_note` on `ScriptSummary` and emits a `font_required` warning because Unicode has no separate code points for staveless runes (L2/24-129).
- Calling `read` with an Old Norse pairing when no `non` lexicon pack is loaded succeeds and adds a `rule_note` warning (`"No Old Norse words are installed; showing transliteration and unverified expansions."`).
- **Dictionary-attested labels:** `Label` carries optional additive `dictionary_sources: Vec<String>` (omitted when empty). Old Norse words attested in a dictionary return `kind: "attested"` with `dictionary_sources` (for example `["English Wiktionary"]` or `["Zoega (1910)"]`), while table forms and Wiktionary senses marked as reconstructions remain `reconstructed`. Senses whose label differs from the entry carry optional additive `EntrySense.label`.
- **On-demand forms and `no_table_reason`:** Entries without stored forms but with a safe `class` (such as Zoega-only nouns, verbs, and adjectives) are inflected on demand in `paradigm`, `search`, `analyse`, and `read`. Entries without a safe class carry optional additive `no_table_reason` on `EntryDetail`, `EntryDetailWithContext`, and `ParadigmResponse`.
- **Bidirectional cross-language links:** When both `gem-pro` and `non` packs are open, `entry` populates optional additive `cross_links: Vec<CrossLinkInfo>` (`direction: "outgoing" | "incoming"`) using the Old Norse pack's `CROSS_LINKS` section (`20`), so Proto-Germanic packs need no new release to display incoming Old Norse links. With only one pack open, `cross_links` is omitted.
- **Script variants on `write`:** Writing an Old Norse entry ID without an explicit `--pairing` carries etymological `ʀ` from morphology or rune keys and populates optional additive `variants: Vec<VariantRendering>` with `long-branch`, `short-twig`, and `staveless`.
- **Words from Gotland:** The optional Old Gutnish pack (`gmq-ogt`) belongs beside Old Norse. When both are open, an Old Norse `EntryDetail` lists the linked Gutnish words in the optional additive field `regional: Vec<RegionalEvidence>`: the word, its own meanings, why it was linked, and every form with its places in *Guta lag* and *Guta saga*. With inscriptions packs open, `regional[].carved_on` counts the inscriptions from Gotland that carry the word and lists their carved spellings; the `carved_on` of a Gutnish entry shows the same. A medieval inscription has its `runes` in medieval runes, drawn from the transliteration, and `runes_note` says so. `attests` with the ID of a Gutnish word returns these inscriptions. A Gutnish word also has its own entry with `text_evidence: TextEvidence`. A lookup with `language: "non"` tries the Old Norse headwords first and then the Gutnish ones; `search` and `analyse` return both, with the Old Norse hit first when the scores are equal. Runes of a Gutnish headword follow the Old Norse rules. They are labelled `attested` when an inscription from Gotland carries the word in the same spelling, and `reconstructed` otherwise; in medieval runes *s* and *y* are ᛋ and ᚤ, as on Gotland. When a sound has no sourced rule (*oy*, *ie*, *z*), `runes` is omitted and `write` returns `invalid_input`. Without the pack nothing changes.
- **`name` is Proto-Germanic only:** Calling `build_name` or `name_elements` with a language other than `gem-pro` returns `ErrorCode::NotAvailable`.
- **Old Norse English gloss order and spelling variants:** For Old Norse (`non`) and companion packs linked through `related_language` (such as Old Gutnish), English gloss search ranks results in five steps (exact first meaning, exact early meaning, short meaning containing the query, rest of the English text, and Norse examples or bracketed text), ignoring brackets, leading `to`/`a`/`an`/`the`, and trailing full stops. Inside one step, Old Norse comes before Old Gutnish, entries in both Wiktionary and Zoega come before single-dictionary entries, non-poetic entries come before poetic/alternative/reconstructed ones, and larger entries come higher. Other languages can opt into this order by adding their code to `RANKED_GLOSS_LANGUAGES` in `wurda-lexicon/src/search.rs`. Old Norse headword and form lookups also expand query-time spelling variants without altering `fold_term` (`œ`/`ø`/`ǿ`/`oe`, `ft`/`pt`, and initial `ó-`/`ú-` negative prefix for folded queries of length >= 4 starting with accented `ó`/`ú`; `ö` stays folded to `o` to match `ǫ`). Variant headword hits carry `SearchMatchKind::HeadwordVariant`. Proto-Germanic results and scores stay unchanged.

## Gothic and Verses

- Gothic (`got`) adds the pairings `got.gothic` (the default) and `got.elder-futhark` (`basis.kind: "convention"`). `Core::pairing_for_text(language, text)` returns the pairing whose script a text is written in.
- `search`, `entry`, `analyse`, and `write` take Gothic letters as well as Latin ones. `write` with a Gothic pairing reads `th` and `hw` as `þ` and `ƕ`, unless a word of the open pack has the two letters side by side.
- **Verses:** The first published Gothic pack has none. With a pack that has them, `ParadigmForm`, `AnalysisHit`, `ReadCandidate`, `EntryDetail`, and `EntryDetailWithContext` carry an optional `in_text: TextOccurrence` with the name of the text, the first verses, the number of verses (`places`), and `fit`. With `fit: "exact"` or `"several_cells"`, the label of the form is `attested`, except in `AnalysisHit`, which keeps the label of the entry. With `"several_words"`, other words have the same spelling, and the label does not change. `ParadigmResponse.text` names the edition.
- `ParadigmResponse.other_forms` lists forms that the source has without a place in the table.
- `entry` fills `runes.variants` with both scripts.
- `alliterate`, `rhyme`, `metre`, and `build_name` return `ErrorCode::NotAvailable` for Gothic.

## Old English

- Old English (`ang`) adds the script `anglo-frisian-futhorc` and the pairing `ang.futhorc`.
- `search`, `entry`, and `analyse` take `ð` for `þ` and `ƿ` for `w`. Hits for the respelled query come first when scores are equal.
- `EntryDetail` and `EntryDetailWithContext` carry an optional `other_spellings: Vec<String>` with the spellings that the sources give for the same Old English or Old Frisian word. It is left out when empty.
- `Label.dictionary_sources` may hold `"English Wiktionary"` and `"Clark Hall (1916)"`.
- A compound without a stored table gets its forms on demand from the class of its last part or its ending. `paradigm`, `search`, `analyse`, and `read` find these forms. Entries without a safe class carry `no_table_reason`.
- Verb slots can have a number without a person (`Number=Sing` or `Number=Plur` with `VerbForm=Fin`), because the subjunctive and the plural have one form for all persons.
- `metre` looks each word up, so that the stave falls after an unstressed prefix (`for-bærnan`). The assumption `verb_before_head_stave` marks a finite verb that stands before the head stave.
- `name_elements` and `build_name` return `ErrorCode::NotAvailable` for Old English.

## Old Frisian

- Old Frisian (`ofs`) uses the pairing `ofs.anglo-frisian-futhorc`, whose `basis` is `convention`: the manuscripts are in Latin letters, and the Frisian runic finds are centuries older.
- **Meanings in another language:** `EntryGloss.lang` can be `de`. Previews in `search`, `compare`, and lists show the first English meaning, or else the first meaning with its language name (`German: schwert`).
- **Spellings:** `other_spellings` holds the further spellings of both dictionaries, and `search` finds them.
- **Dictionary names:** `labels::work_name` turns a work key such as `richthofen-1840` into `Richthofen (1840)`. `Label.dictionary_sources` already holds the readable name.
- `alliterate`, `rhyme`, `metre`, `name_elements`, and `build_name` return `ErrorCode::NotAvailable` for Old Frisian.

## Viking Age Inscriptions Packs (`WURDAIP` v2.1)

- `CoreConfig::with_inscriptions_packs` opens multiple inscriptions packs simultaneously (for example Proto-Norse, continental, and Viking Age corpora).
- Format 2.1 adds optional zstd framing (`min_sdk: "0.8.0"`) while remaining compatible with format 1.x and format 2.0 packs.
- For Old Norse entries, the word label stays dictionary-attested (`dictionary_sources`). Linked carvings appear separately on `EntryDetailWithContext.carved_on` (`CarvedOnSummary`: `count`, `count_note`, `sample`, `carved_spellings`, and `computed_spelling`).
- `Core::attests_full_query(id_or_lemma, language, &AttestsQuery)` adds fixed-order pagination (`limit`, `offset`), `country` and `region` filters, and carved-vs-computed spelling summaries.
- `InscriptionDetailWithSpans` carries optional `rune_variant`, `rune_types_raw`, and `runes_note`. When the source does not name a rune variant, `runes` is rendered from the transliteration in long-branch Younger Futhark and `runes_note` explains that it is not a drawing of the stone.

## Typed Error Codes (`ErrorCode`)

Errors carry a snake_case `ErrorCode`, a plain-English `message`, and structured `ErrorDetails` (with explicit `null` for unused fields):

- Input and lookup (`exit 3` in CLI): `invalid_input`, `input_too_long`, `not_found`, `retired`, `unknown_language`, `unknown_pairing`, `unknown_script`, `unmapped_input`, `unmapped_sound`, `unknown_character`, `lemma_class_mismatch`, `missing_stems`.
- Data and availability (`exit 4` in CLI): `pack`, `rule_pack`, `table_pack`, `duplicate_language`, `not_available`.
- Authoring (`exit 5` in CLI): `build_failed`, `validation_failed`.
- Signatures and hashes (`exit 6` in CLI): `signature`, `manifest`, `incompatible`, `pack_hash` (and `pack` when `details.pack_code == "pack_hash"`).

See [CLI Guide](cli-guide.md) and [envelope.schema.json](https://github.com/wurdanet/wurda/blob/main/schemas/cli/envelope.schema.json) for JSON serialization details.
