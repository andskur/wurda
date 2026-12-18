# Wurda v0.1.0 Launch Posts (Drafts)

> **Draft Notice:** These post drafts are for Andrew to edit and share by hand after `v0.1.0` is tagged (`SF-392`), the signed `2026.10.01-1` lexicon pack is published (`SF-384`), and the repositories are public. Replace `<REPO_URL>`, `<RELEASE_URL>`, and `<WRITEUP_URL>` before posting.

---

## 1. Andrew's Channels (General / Developer Announcement)

### Short Announcement

Wurda `v0.1.0` is out: an open-core Rust SDK and CLI for Proto-Germanic morphology, lexicon lookup, and Elder Futhark runic writing and reading.

- Pure Rust, `#![forbid(unsafe_code)]`, zero runtime I/O in the core (`374 KB` gzipped as `wasm32`)
- `wurda` CLI with human tables, `--json` schema envelope, and release signing/verification (`minisign`)
- Honest `reconstructed` labels, step-by-step rule traces, and source citations on dictionary entries

Write-up and install guide: `<WRITEUP_URL>`
Source (`MPL-2.0` code / `CC BY-SA 4.0` data): `<REPO_URL>`

### Developer Thread / Long Post

Today we are sharing `wurda v0.1.0` (`<REPO_URL>`), a deterministic open-core Rust SDK and CLI for old Germanic languages, starting with Proto-Germanic (`gem-pro`) and Elder Futhark.

Architecture across six small repositories:

- `wurda`: `Core` facade (`Send + Sync`, `default = []` for `wasm32-unknown-unknown`) + 19-command `wurda` CLI (`cli` and `authoring` features)
- `wurda-alphabet`: phonological parser, orthography rewrite rules with `Trace` steps and selectable alternatives, transliteration, and write-back-verified runic reading
- `wurda-morphology`: 46 Proto-Germanic inflection classes, junction rules, and reverse morphological analyser
- `wurda-lexicon` and `wurda-lexicon-data`: binary `.wpk` pack reader (`rkyv` + `fst`, verified under `#![forbid(unsafe_code)]`), builder, and curated overrides over pinned Wiktionary (`kaikki.org`) data

Key engineering details:
- Byte-for-byte JSON conformance across 56 vector cases (`tests/vectors/`, checked in CI on Linux `ubuntu-latest`) and `schemas/cli/envelope.schema.json`
- Linked `wasm32-unknown-unknown` `Core` probe measures `374,388 B` `gzip -9` in CI (budget `< 500,000 B`)
- Release search/entry latency `< 1 ms` (`5.02` to `358.03 us` mean on a 4,000-entry synthetic pack)
- Code is `MPL-2.0`; Wiktionary-derived lexicon packs are `CC BY-SA 4.0`

Full release write-up: `<WRITEUP_URL>`

---

## 2. Historical Linguistics and Runology Communities

**Subject / Title:** Wurda `v0.1.0`: Open-source Proto-Germanic morphology and rule-based Elder Futhark engine (seeking review of draft spelling rules)

We have just published `wurda v0.1.0` (`<REPO_URL>`), an open-source Rust library and CLI tool for Proto-Germanic dictionary lookup, paradigm generation, morphological analysis, and rule-based Elder Futhark rendering and reading.

Three design principles shaped `v0.1.0`, and we would especially welcome feedback and critique from specialists on our draft rule files:

1. **Explicit separation of `attested` vs `reconstructed`:** Every query response carries a structured status label (`reconstructed, no inscriptions checked yet` in v0.1 because Milestone 1 ships without an inscriptions corpus; linking physical objects from `Rundata` / Krause & Jankuhn is planned for Milestone 2). Dictionary entries carry per-fact source citations, while generated paradigms, analyses, and runic spellings carry the label and exact rule trace that produced them.
2. **Traceable, non-cipher Elder Futhark orthography:** `wurda write` parses normalized Proto-Germanic sounds and applies explicit historical spelling rules (`eld.nasal-stop`, `eld.nasal-vowel`, `eld.geminate`, `eld.ng`, `eld.diphthong`, `eld.length`, `eld.z`) rather than Latin letter substitution, printing each step and offering selectable draft rule alternatives (e.g. `*hundaz` -> `ᚺᚢᛞᚨᛉ` with nasal omission before stop, alongside `ᚺᚢᚾᛞᚨᛉ` from draft toggle `eld.nasal-stop-written`, `check = "pending"`).
3. **Transparent golden tests and documented deviations:** Our golden suite (`wurda-alphabet/tests/vectors/golden_inscriptions.toml`) tests against `DR 207` (Vimose comb), `DR 12` (Gallehus horn B), `G 88` (Kylver stone), and `N KJ72` (Tune stone), and records out-of-scope Northwest Germanic lowering (`horna` vs `*hurną`) and epenthetic vowels (`witadahalaiban`, `worahto`) explicitly rather than hiding mismatches.

All draft Elder Futhark rule files in `wurda-alphabet/data/` are currently marked `check = "pending"`, and we welcome runological review, corrections, and source citations (`SF-349`).

Write-up: `<WRITEUP_URL>`

---

## 3. Re-enactment and Living-History Communities

**Title:** Wurda `v0.1.0`: A historically grounded tool for Proto-Germanic words and Elder Futhark runes

If you work with early Germanic material culture and want to check Proto-Germanic vocabulary or how a word would be written under early Elder Futhark inscription conventions without modern English-to-rune guesswork, we have released `wurda v0.1.0` (`<REPO_URL>`).

What it does:

- **Shows why runes are written the way they are:** Run `wurda write hundaz` and it renders `ᚺᚢᛞᚨᛉ` (omitting `n` before `d`, as seen on inscriptions like Tune's `witadahalaiban` for `witandahlaiban`), shows the step-by-step rule trace, and lists a draft alternative spelling (`ᚺᚢᚾᛞᚨᛉ`) produced by a toggleable rule variant (`eld.nasal-stop-written`, pending expert review).
- **Avoids invented forms without warning:** Every word and paradigm form in `v0.1.0` is clearly labeled `reconstructed, no inscriptions checked yet`. Dictionary entries carry Wiktionary and scholarly source citations, while generated paradigm forms and runic spellings show the certainty label (`reconstructed`) and the exact rule trace that produced them.
- **Works in both directions:** Try `wurda read ᚺᛁᛚᛞᛁᛉ` to see possible Proto-Germanic readings ranked against the dictionary (`*hildiz` nominative singular; `*hildīz` nominative/vocative plural or genitive singular).
- **Runs offline:** Available as a standalone CLI binary for macOS, Linux, and Windows (`<RELEASE_URL>`).

Note: Our Elder Futhark spelling rule tables are marked draft pending expert review, and the Milestone 2 inscription database linking specific archaeological finds to dictionary entries is next on the roadmap.

Overview and installation: `<WRITEUP_URL>`
