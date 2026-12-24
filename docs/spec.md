# Wurda: SDK layer and CLI specification

- Source: https://app.notion.com/p/439a0a73ae6181a78e2eef6cf372d2cb
- Last edited in Notion: `2026-12-17T01:18:06.216Z`

---

Wurda SDK layer and the `wurda` CLI specification. Parent: [Wurda: high-level architecture](architecture.md).

# Summary

The `wurda` crate is the only part of Wurda that combines the engines, and the only part apps, the website and the CLI talk to. Its `Core` object opens from packs and rule data given as bytes, so it stays free of I/O and runs the same way natively and in wasm. `Core` answers search, entry, paradigm, analyse, write, read and transliterate, and later attestations, names and pack updates. It wires Alphabet's `Lexicon` interface to the Lexicon reader, uses the pack's form index before the Morphology analyser, adds the attested or reconstructed label, enforces input limits and turns every engine error into one typed error set with stable codes. Its request and response types are plain data and are the contract: the CLI prints them as JSON with `--json`, the conformance vectors store them, and the bindings in MS3 expose the same shapes in TypeScript, Swift and Kotlin. The `wurda` CLI is the first surface: dictionary and runes commands for everyone, data commands for the maintainer and the experts (extract, build, validate, diff, sign, verify) and the conformance vector tools. Items marked *proposed* are not yet agreed.

# Requirements

## Functional

- Open a `Core` from lexicon packs and optional newer Alphabet rule packs and Morphology table packs, all as bytes.
- Search, entry by ID or lemma, paradigm, analyse, write (text or entry ID), read, transliterate both ways, list scripts and pairings, report versions, licences and attribution.
- Label every entry, form, rendering and reading attested or reconstructed, and say whether an inscriptions pack was checked.
- One typed error set with stable string codes; no panics across the API.
- Enforce input limits before any engine work.
- From MS2: attestations for an entry and the name builder. From MS3: check a release manifest and install a pack.
- CLI: every SDK operation as a command, human output by default, JSON with `--json`, and the data and vector commands.

## Non-functional

- No I/O, network, clock or randomness in the library; builds for `wasm32-unknown-unknown` from day one.
- `Core` is immutable, cheap to clone and safe to share across threads.
- The same request gives the same response, byte for byte as JSON, on every platform.
- Overhead over the engines under 10 percent of each operation's budget (*proposed*).
- CLI start to first output under 100 ms with the Proto-Germanic pack (*proposed*).

# Architecture

```mermaid
flowchart LR
  subgraph Callers
    CLI[wurda CLI]
    APP[Apps, later]
    WEB[Website, later]
  end
  subgraph wurda crate
    CORE[Core]
    LIM[Limits and validation]
    LAB[Labels]
    ERR[Error mapping]
    LXA[Lexicon adapter]
  end
  subgraph Engines
    AL[Alphabet]
    MO[Morphology]
    LR[Lexicon reader]
  end
  CLI --> CORE
  APP --> CORE
  WEB --> CORE
  CORE --> LIM
  CORE --> LAB
  CORE --> ERR
  CORE --> AL
  CORE --> MO
  CORE --> LR
  LXA --> LR
  AL --> LXA
```

## Core

- `Core::open(config)` takes lexicon packs, and optionally an Alphabet rule pack and a Morphology table pack to replace the built-in ones. Each pack is opened and its metadata read; two packs for the same language is an error.
- It checks that each pack's rune keys were built with an orthography major the loaded rule pack has; if not, reading falls back to expansion for that pack and `info()` says so.
- It holds everything behind one `Arc`, so a clone is a pointer copy and every method takes `&self`.
- No caches in v0.1. If profiling asks for one later, it must not change any output.

## Operations

| Operation | Engines used | Notes |
| --- | --- | --- |
| `search` | Lexicon | modes auto, headword, gloss; limit and typo switch |
| `entry` | Lexicon, Alphabet | by ID (redirects followed) or by lemma; an ambiguous lemma returns the choices; includes the main rune rendering for the language's default pairing |
| `paradigm` | Lexicon | forms stored in the pack, in slot order, with origin |
| `analyse` | Lexicon, Morphology | pack form index first; the analyser for unknown forms, keeping candidates whose lemma exists and marking the rest as guesses |
| `write` | Lexicon, Alphabet | text, or an entry ID whose lemma and language are used |
| `read` | Alphabet, Lexicon | Alphabet's reader with the Lexicon adapter |
| `transliterate` | Alphabet | runes to Latin, or Latin to runes |
| `scripts`, `pairings` | Alphabet | with versions and sources |
| `info` | all | versions, packs, licences, attribution, warnings |
| `attestations` | Inscriptions, MS2 | returns `not_available` before MS2 |
| `build_name` | Lexicon (2.1), Morphology, Alphabet, Inscriptions (optional) | build a two-element name with label (`attested`, `known`, `new`, `guessed`), warnings, runes, and paradigm |
| `name_elements` | Lexicon (2.1) | list attested first and second name elements and their evidence |
| `metre` | Prosody (2.0), Lexicon (optional), Inscriptions (optional) | check verse metre against six Eddic, skaldic, and Germanic metres with per-line reasons and no numeric score |
| `metres` | Prosody (2.0) | list all poetic metres, periods, native languages, sources, and review status |
| `check_manifest`, `install_pack` | MS3 | return `not_available` before MS3 |

## Lexicon adapter

Implements Alphabet's `Lexicon` trait over the loaded packs:

- `by_rune_key`: the pack's rune key index, giving lemma hits and form hits with the slot as detail.
- `known`: folds each candidate and looks it up in the lemma and form indexes.
- Weights: lemma 300, form 200; inscription readings 400 from MS2 (*proposed*).

## Labels

```rs
pub struct Label {
    pub kind: LabelKind,                    // Attested or Reconstructed
    pub inscriptions: Vec<InscriptionRef>,  // empty unless attested
    pub checked_against: Option<String>,    // inscriptions pack version; None before MS2
}
```

- Attested (word): an inscription token points to the entry (direct or compound link). Word labels appear on search hits, entries, paradigm headers, analysis lemmas, alliteration and rhyme hits, compare rows, and etymology.
- Descendant `roman` spellings: when Wiktionary includes a `roman` value for a non-Latin descendant term, `DescendantInfo.roman` and `DescendantTerm.roman` carry that spelling verbatim without runtime transliteration. Wiktionary writes Proto-Norse `ᛉ` as `ʀ` (so `*ᚺᛚᛖᚹᚨᛉ` is `*hlewaʀ`), while Wurda's own transliteration uses `z`. When Wiktionary has no `roman` value, the field is omitted. The `descendants` binding operation returns the merged tree with full English language names (`MergedDescendant`), total node count, and distinct language count; `language_names` returns the bundled Wiktionary code-to-name table.
- Attested (spelling): a rune rendering (`entry` runes, `write` by entry ID) or a `read` lemma candidate is attested only when its transliteration matches the normalised carved form of a `direct` link for that entry (case-insensitive), listing only the inscriptions with that spelling. A word found only in a compound never qualifies. Free-text `write` always stays reconstructed.
- Paradigm forms (including name builder tables) are always `reconstructed`, with `inscriptions` empty and `checked_against` set to the loaded inscriptions pack version.
- In `read`, `RuneKeyInscription` candidates stay `attested`, lemma candidates follow the spelling rule, and form or unknown candidates stay `reconstructed`.
- Reconstructed: otherwise. When no inscriptions pack is loaded, everything is reconstructed with `checked_against` empty, and the CLI says "reconstructed, no inscriptions checked yet".
- The engines never set labels; only the SDK does.

## Errors

One enum, serialised as a stable code, a message in English and structured details.

| Code | Raised when |
| --- | --- |
| `invalid_input` | a request field is empty or malformed |
| `input_too_long` | a limit below is exceeded |
| `not_found` | no entry for an ID or lemma |
| `retired` | the ID is retired, with no redirect |
| `unknown_language` | no pack or tables for the language |
| `unknown_pairing`, `unknown_script` | not in the rule pack |
| `unmapped_input`, `unmapped_sound`, `unknown_character` | from Alphabet, with spans |
| `lemma_class_mismatch`, `missing_stems` | from Morphology |
| `pack` | a pack failed to open or verify, with the pack's own code (`pack_magic`, `pack_major`, `pack_hash` and so on) |
| `rule_pack`, `table_pack` | an engine pack failed to load |
| `duplicate_language` | two packs for one language |
| `not_available` | the operation arrives in a later milestone |
| `signature`, `manifest`, `incompatible` | pack update checks, MS3 |

An ambiguous lemma is not an error: `entry` returns the candidates.

## Limits

| Input | Limit |
| --- | --- |
| Search query | 64 characters |
| Search results | default 20, at most 100 |
| Text to write | 256 characters, 32 words |
| Runes to read | 64 runes per word, 16 words |
| Form to analyse | 48 characters |
| Alternatives | at most 16 |
| Reading candidates | at most 50 per word |
| Verse metre text | 8,192 characters |
| Verse metre words | 512 words |
| Verse metre lines | 64 lines |

# Interfaces

## Rust API

```rs
#[derive(Clone)]
pub struct Core { /* Arc<Inner>, Send + Sync */ }

pub struct CoreConfig {
    pub packs: Vec<Arc<[u8]>>,
    pub alphabet_rules: Option<Arc<[u8]>>,
    pub morphology_tables: Option<Arc<[u8]>>,
    pub verify_packs: bool,               // run Pack::verify on open
}

impl Core {
    pub fn open(config: CoreConfig) -> Result<Core, WurdaError>;
    pub fn info(&self) -> CoreInfo;
    pub fn search(&self, req: &SearchRequest) -> Result<SearchResponse, WurdaError>;
    pub fn entry(&self, req: &EntryRequest) -> Result<EntryResponse, WurdaError>;
    pub fn paradigm(&self, id: &str) -> Result<ParadigmResponse, WurdaError>;
    pub fn analyse(&self, req: &AnalyseRequest) -> Result<AnalyseResponse, WurdaError>;
    pub fn compare(&self, req: &CompareRequest) -> Result<CompareResponse, WurdaError>;
    pub fn write(&self, req: &WriteRequest) -> Result<WriteResponse, WurdaError>;
    pub fn read(&self, req: &ReadRequest) -> Result<ReadResponse, WurdaError>;
    pub fn transliterate(&self, req: &TranslitRequest) -> Result<TranslitResponse, WurdaError>;
    pub fn scripts(&self) -> Vec<ScriptSummary>;
    pub fn pairings(&self) -> Vec<PairingSummary>;
    // MS2
    pub fn attestations(&self, id: &str) -> Result<Vec<Attestation>, WurdaError>;
    pub fn build_name(&self, req: &NameRequest) -> Result<NameResponse, WurdaError>;
    pub fn name_elements(&self, language: Option<&str>) -> Result<NameElementsResponse, WurdaError>;
    pub fn metre(&self, req: &MetreRequest) -> Result<MetreResponse, WurdaError>;
    pub fn metres(&self) -> MetreListResponse;
    // MS3
    pub fn check_manifest(&self, manifest: &[u8], signature: &[u8]) -> Result<UpdatePlan, WurdaError>;
    pub fn install_pack(&self, plan: &UpdatePlan, pack: &[u8]) -> Result<InstalledPack, WurdaError>;
}

pub struct SearchRequest { pub query: String, pub language: Option<String>, pub mode: SearchMode, pub limit: u16, pub typos: bool }
pub struct EntryRequest { pub id_or_lemma: String, pub language: Option<String>, pub with_runes: bool }
pub enum EntryResponse { Found(EntryDetail), Ambiguous(Vec<EntrySummary>) }
pub struct AnalyseRequest { pub form: String, pub language: Option<String> }
pub struct WriteRequest { pub text_or_id: String, pub pairing: Option<String>, pub separator: Option<Separator>, pub direction: Option<Direction>, pub max_alternatives: u8, pub trace: bool }
pub struct ReadRequest { pub runes: String, pub pairing: Option<String>, pub max_candidates: u8 }
pub struct TranslitRequest { pub text: String, pub script: Option<String>, pub reverse: bool }

pub struct WurdaError { pub code: ErrorCode, pub message: String, pub details: ErrorDetails }
```

- Every request and response type is plain data with serde. Field order is fixed by the struct, there are no floats, and optional fields are always present as null, so JSON output is canonical.
- JSON Schemas for the CLI output are generated from these types (*proposed*: schemars), and TypeScript types the same way in MS3 (*proposed*: ts-rs).

## CLI

Global options:

| Option | Meaning |
| --- | --- |
| `--json` | print the JSON envelope instead of human output |
| `--data DIR` | data directory; default `WURDA_DATA`, then the platform data folder (`~/.local/share/wurda`, `~/Library/Application Support/wurda`, `%APPDATA%\wurda`) |
| `--pack FILE` | use this pack; repeatable; replaces the data directory |
| `--lang CODE` | default `gem-pro` |
| `--pairing ID` | default from the language: `gem-pro.elder-futhark` |
| `--color auto,always,never` | default auto |
| `-q` | errors only |

Packs in the data directory are verified against their `.minisig` files with the public key built into the CLI; an unsigned pack loads with a warning, so development builds work.

Dictionary and runes commands:

| Command | Does |
| --- | --- |
| `wurda search QUERY [--mode auto,headword,gloss] [--limit N] [--no-typos]` | search |
| `wurda entry ID-OR-LEMMA [--no-runes]` | entry, or the choices for an ambiguous lemma |
| `wurda forms ID-OR-LEMMA` | the paradigm as a table |
| `wurda analyse FORM` | entries and slots behind a form |
| `wurda compare WORD WORD [WORD...]` | compare 2 to 8 words side by side (label, runes, meaning, class, stave, rhyme, attestations, singular cases, alliteration and rhyme groups) |
| `wurda metre [TEXT] [--file PATH] [--inscription ID] [--section LABEL] [--metre NAME]` | check verse metre for plain text, a file, or an inscription reading (`composition` vs `inscription` provenance, `modern_use` label on later Norse metres checked on Proto-Germanic, `review: pending` on dróttkvætt) |
| `wurda metre --list` | list available poetic metres and review status |
| `wurda write TEXT-OR-ID [--separator none,space,dot,double,cross] [--direction ltr,rtl,boustrophedon] [--alternatives N] [--no-trace]` | runes with trace, alternatives, basis and label |
| `wurda read RUNES [--max N]` | transliteration and ranked readings |
| `wurda translit TEXT [--reverse]` | runes to Latin, or Latin to runes |
| `wurda scripts`, `wurda profiles` | what is available, with versions and sources |
| `wurda info` | versions, packs, licences and attribution |

Data and maintenance commands (built with the `authoring` feature, shipped in the release binaries):

| Command | Does |
| --- | --- |
| `wurda data extract --dump FILE --lang gem-pro --out FILE` | filter the raw wiktextract dump; prints the SHA-256 for the config |
| `wurda data install FILE` | verify a pack and copy it into the data directory |
| `wurda build lexicon [--config FILE] [--release or --preview] --out DIR` | run the Lexicon builder |
| `wurda validate [rules,tables,curated,config,all] [PATH]` | check data files against their schemas and rules |
| `wurda diff OLD.wpk NEW.wpk [--format md,json]` | the diff report between two packs |
| `wurda sign FILE... --key FILE` | sign with minisign; asks for the key password; refuses to run when the `CI` variable is set (*proposed*) |
| `wurda verify FILE [--pubkey FILE]` | check a signature and, for packs, the section hashes |
| `wurda vectors generate CASES --out DIR` | run the cases and write expected responses |
| `wurda vectors check DIR` | run the vectors and compare |

Name builder: `wurda name FIRST SECOND [--female] [--json]` and `wurda name --elements [--json]`. Inscriptions: `wurda inscription ID`, `wurda attests ID-OR-LEMMA`.

Exit codes:

| Code | Meaning |
| --- | --- |
| 0 | success, including empty results |
| 2 | usage error |
| 3 | input error: `invalid_input`, `input_too_long`, `not_found` and the Alphabet input errors |
| 4 | data error: a pack, rule pack or table pack failed |
| 5 | build or validation failed |
| 6 | signature or hash check failed |

## Human output

Examples from the target build. The entries shown are real Proto-Germanic entries; exact results depend on the data release.

```txt
$ wurda search sword
*swerdą     gem-pro/swerda-1    noun, neuter, a-stem    sword    reconstructed
*mēkijaz    gem-pro/mekijaz-1   noun, masculine         sword    reconstructed
*heruz      gem-pro/heruz-1     noun, masculine         sword    reconstructed
3 results. Data: Wiktionary via kaikki.org, CC BY-SA 4.0
```

```txt
$ wurda forms swerdą
*swerdą, noun, neuter, a-stem (gem-pro/swerda-1)

               Singular           Plural
Nominative     swerdą             swerdō
Vocative       swerdą             swerdō
Accusative     swerdą             swerdō
Genitive       swerdas, swirdis   swerdǫ̂
Dative         swerdai            swerdamaz
Instrumental   swerdō             swerdamiz
```

```txt
$ wurda analyse swerdamaz
*swerdą   gem-pro/swerda-1   dative plural (Case=Dat|Number=Plur)   from the pack
```

```txt
$ wurda write hundaz
ᚺᚢᛞᚨᛉ   hudaz   reconstructed, no inscriptions checked yet

Trace
  x u n d a z        sounds from hundaz
  eld.nasal-stop     n before d is not written
  ᚺ ᚢ ᛞ ᚨ ᛉ          letters

Alternative
  ᚺᚢᚾᛞᚨᛉ   hundaz   with the nasal written (eld.nasal-stop-written)

Basis: Proto-Germanic in Elder Futhark, a convention based on inscriptions of the
2nd to 5th century. Pairing gem-pro.elder-futhark, profiles 1.0.0.
```

```txt
$ wurda read ᚺᛁᛚᛞᛁᛉ
hildiz
  *hildiz   gem-pro/hildiz-1   nominative singular                         rune key
  *hildīz   gem-pro/hildiz-1   nominative and vocative plural, genitive singular   rune key
```

## JSON output

Every command prints one envelope:

```json
{
  "format": 1,
  "wurda": "0.1.0",
  "command": "analyse",
  "ok": true,
  "result": {
    "form": "swerdamaz",
    "analyses": [
      {
        "entry_id": "gem-pro/swerda-1",
        "lemma": "swerdą",
        "slot": "Case=Dat|Number=Plur",
        "source": "pack",
        "label": { "kind": "reconstructed", "inscriptions": [], "checked_against": null }
      }
    ]
  },
  "error": null
}
```

On failure `ok` is false, `result` is null and `error` holds the code, message and details. `result` is always the SDK response type of that command, so the JSON output, the vectors and the bindings share one shape.

## Conformance vectors

- Engine vectors live in each engine repo and need no pack. SDK vectors live in the `wurda` repo and run on a small fixture pack built from a fixed subset of the extract (*proposed*: about 200 entries, with its own CC BY-SA licence file).
- A cases file lists operations and requests. `wurda vectors generate` runs them and writes the responses; the changed files are reviewed in the pull request. `wurda vectors check` runs them again and compares byte for byte.
- The bindings in MS3 read the same files with their own runners.

```json
{
  "vector_format": 1,
  "suite": "sdk",
  "wurda": "0.1.0",
  "inputs": { "alphabet_rules": "2026.12.1", "morphology_tables": "2026.12.1", "packs": ["fixture-gem-pro 2027.01.15-1"] },
  "cases": [
    {
      "id": "write/hundaz",
      "op": "write",
      "request": { "text_or_id": "hundaz", "pairing": null, "separator": null, "direction": null, "max_alternatives": 4, "trace": true },
      "response": { "ok": true, "result": { "text": "ᚺᚢᛞᚨᛉ", "transliteration": "hudaz" } }
    }
  ]
}
```

The response above is shortened for the page; stored vectors hold the whole response.

# Flows

## Open and search

```mermaid
sequenceDiagram
  autonumber
  actor U as User
  participant CLI as wurda CLI
  participant C as Core
  participant LR as Lexicon reader
  U->>CLI: wurda search sword
  CLI->>CLI: Find packs, verify signatures
  CLI->>C: open with pack bytes
  C->>LR: Open pack, read metadata
  C-->>CLI: Core
  CLI->>C: search sword
  C->>C: Check limits
  C->>LR: Gloss and headword search
  LR-->>C: Hits
  C->>C: Add labels
  C-->>CLI: SearchResponse
  CLI-->>U: Table, or JSON with --json
```

1. The user runs a search.
2. The CLI finds the packs in the data directory and verifies their signatures.
3. It opens a `Core` with the pack bytes.
4. The reader opens the pack and reads its metadata.
5. The `Core` is ready.
6. The CLI calls search.
7. The SDK checks the limits.
8. The reader searches glosses and headwords.
9. Hits come back.
10. The SDK adds labels.
11. The response comes back.
12. The CLI prints a table, or the JSON envelope.

## Write an entry in runes

1. `wurda write gem-pro/hundaz-1`: the SDK sees an ID, looks up the entry and takes its lemma and language.
2. It picks the language's default pairing, or the one given.
3. Alphabet renders the lemma with alternatives and the trace.
4. The SDK adds the label and the entry reference, and returns the response.

## Read runes

1. `wurda read ᚺᛁᛚᛞᛁᛉ`: the SDK checks the limits and passes the runes and the Lexicon adapter to Alphabet.
2. Alphabet asks the adapter for the rune key, then for any expanded candidates.
3. The adapter answers from the pack's indexes.
4. The SDK adds labels to the ranked candidates and returns them.

# Infrastructure

## Repository

```txt
wurda/
  Cargo.toml                 crate "wurda": library, and the CLI behind the "cli" feature
  src/
    lib.rs  core.rs  ops/  labels.rs  errors.rs  limits.rs  adapter.rs
    cli/                     commands, human output, JSON envelope, data dir, signing
  schemas/cli/               generated JSON Schemas
  tests/fixture/             fixture pack and its licence
  tests/vectors/             SDK conformance vectors
  bindings/                  MS3: wasm, Swift, Kotlin
```

Features: `cli` (clap, directories, minisign, terminal output), `authoring` (the Lexicon builder and the engines' authoring code). The library alone has neither.

## Delivery

- Crate `wurda` on [crates.io](http://crates.io); the maintainer publishes.
- CLI binaries for macOS (arm64 and x86\_64), Linux (x86\_64 and arm64) and Windows (x86\_64), built by cargo-dist on the v0.1 tag, with shell and PowerShell installers, as GitHub release assets. The maintainer pushes the tag.
- A Homebrew tap later, if people ask (*proposed*).
- The CLI makes no network calls in v0.1; packs are downloaded from the data repo's releases and installed with `wurda data install`.

# Security

- The library has no I/O. The CLI reads only the files and directories it is given or its data directory.
- Every limit is checked before any engine work.
- Packs from the data directory are verified against signatures and hashes; a failed check stops the command with exit code 6.
- `wurda sign` never reads a key from the repository, asks for the key password every time, and refuses to run in CI (*proposed*). The private key stays on the release signer's machine.
- No telemetry and no personal data.

# Testing and acceptance

| Component | Accepted when |
| --- | --- |
| Core | Opens with one or more packs; rejects duplicates and bad packs with the right codes; clones share data |
| Operations | Every operation has unit tests on the fixture pack, including limits and every error code |
| Labels | Before MS2 every label is reconstructed with `checked_against` null |
| Adapter | Reading any lemma's rendering finds the lemma by rune key |
| CLI | Every command has an integration test for human and JSON output and its exit codes |
| JSON | Output validates against the generated schemas |
| Vectors | `wurda vectors check` passes on Linux, macOS, Windows and in Node via wasm32 |
| wasm | The library builds for wasm32 in CI from the first commit |
| Release | The CLI installs from the release assets on macOS, Linux and Windows |

# Timeline

Milestones in order:

| Stage | Scope | Gate |
| --- | --- | --- |
| SDK core | Core, adapter, labels, errors, limits | Unit tests pass; wasm32 builds |
| User CLI (lookup) | CLI search, entry, forms, analyse | Examples above match on the real pack |
| User CLI (runic) | CLI write, read, translit, scripts, profiles | Same |
| Authoring CLI | CLI build, validate, diff, sign, verify, data extract and install | A release can be built, diffed, signed and verified from the CLI |
| Conformance | JSON envelope, schemas, conformance vectors | Vectors pass on every CI platform |
| Documentation | READMEs, docs site, CLI guide | Every command documented with an example |
| Budgets | Size and speed budgets in CI | Budgets measured and enforced |
| Release | v0.1 release-ready; the maintainer pushes the tag | CLI installs on three systems |
| Launch | Launch write-up and posts | Maintainer publishes release announcement |

# Open points

- The label wording before MS2, when no inscriptions have been checked.
- A `wurda data fetch` command that downloads the latest release, which would give the CLI network code.
- schemars and ts-rs for generated schemas and types.
- The size and licence of the fixture pack.
- Whether Windows binaries ship from v0.1.
