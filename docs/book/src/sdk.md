# SDK Reference (`Core`)

The `wurda` library exposes a single immutable, thread-safe (`Send + Sync`) facade type, `Core`, backed by `Arc<CoreInner>` and plain serde-serializable request and response types.

## Opening `Core`

- `Core::open(config: CoreConfig) -> Result<Core, WurdaError>`: opens `Core` from caller-supplied lexicon pack byte buffers (`Vec<Arc<[u8]>>`), optional custom `alphabet_rules` (`WURDARP\0`), `morphology_tables` (`WURDATP\0`), and `prosody_rules` (`WURDAPP\0`) bytes, and `verify_packs: bool` (defaults to `true` via `CoreConfig::new(packs)`).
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

Milestone 2 and Milestone 3 placeholders (`attestations`, `build_name`, `check_manifest`, `install_pack`) currently return `ErrorCode::NotAvailable`.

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

Every `SearchHit`, `EntryDetail`, `EntrySummary`, `ParadigmForm`, `ParadigmResponse`, `AnalysisHit`, `WriteResponse`, `ReadCandidate`, and `ReadResponse` includes a `Label`:

```json
{
  "kind": "reconstructed",
  "inscriptions": [],
  "checked_against": null
}
```

## Typed Error Codes (`ErrorCode`)

Errors carry a snake_case `ErrorCode`, a plain-English `message`, and structured `ErrorDetails` (with explicit `null` for unused fields):

- Input and lookup (`exit 3` in CLI): `invalid_input`, `input_too_long`, `not_found`, `retired`, `unknown_language`, `unknown_pairing`, `unknown_script`, `unmapped_input`, `unmapped_sound`, `unknown_character`, `lemma_class_mismatch`, `missing_stems`.
- Data and availability (`exit 4` in CLI): `pack`, `rule_pack`, `table_pack`, `duplicate_language`, `not_available`.
- Authoring (`exit 5` in CLI): `build_failed`, `validation_failed`.
- Signatures and hashes (`exit 6` in CLI): `signature`, `manifest`, `incompatible`, `pack_hash` (and `pack` when `details.pack_code == "pack_hash"`).

See [CLI Guide](cli-guide.md) and [envelope.schema.json](https://github.com/andskur/wurda/blob/main/schemas/cli/envelope.schema.json) for JSON serialization details.
