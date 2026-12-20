# Wurda v0.2.0 Release Notes

Wurda `0.2.0` is a minor release adding optional Proto-Norse inscriptions pack (`WURDAIP`) support, the `attests` and `inscription` CLI commands, plain-English labels for inscriptions output, and release manifest support for signed inscriptions packs.

Engine crates (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, `wurda-lexicon-builder`, `wurda-prosody`) stay at `0.1.0`. The signed Proto-Germanic lexicon pack stays at [`2026.10.01-1`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-1), and the first signed inscriptions pack is [`wurda-inscriptions` `2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1) (both signed with key ID `92C302CDDA0F3753`). `wurda/wasm` (`wurda-wasm`) remains `publish = false` and unpublished.

## What Changed

- **Optional inscriptions pack (`WURDAIP`) support in SDK and CLI:** Load an inscriptions pack alongside the lexicon pack via `CoreConfig.inscriptions_pack` / `CoreConfig::with_inscriptions_pack` or automatically from `--data`. Without an inscriptions pack, all behaviour remains unchanged (`Label { kind: Reconstructed, checked_against: None }`).
- **Attestation queries:** Adds `wurda attests <LEMMA|ID>`, `wurda inscription <SIGNUM|ID>`, `Core::attestations`, `Core::inscription`, and an `Attested in:` line on `wurda entry` when an entry has accepted attestations (direct hits first, then compounds as `in <compound>`).
- **Real `Label` computation and rune-key readings:** Marks entries with accepted inscription links as `attested` (and others as `reconstructed`, with `checked_against` naming the inscriptions pack version) across `search`, `entry`, `etymology`, `paradigm`, `analyse`, `write`, `read`, `alliterate`, and `rhyme`. Adds weight-400 `HitKind::InscriptionReading` hits in `PackLexiconAdapter::by_rune_key`.
- **Plain-English inscriptions output:** Translates object types and materials into English from the corpus vocabulary table (keeping Swedish `*_sv` and English `*_en` values in JSON), spells out Rundata dating period codes (`U`, `U/V`, `U?`, `V`, `M`, `SENTIDA`), prints all entry glosses joined with `; ` in the `attests` header, prints full country names (`Denmark`, `Sweden`, `Norway`, `Germany`), shows Swedish provinces/Danish regions from Rundata signa and districts, and uses plain-English normalisation labels (`Normalisation (National Old Nordic)`, `Normalisation (Old West Norse)`, `Translation (English)`).
- **Inscriptions build and signed release manifest support:** `wurda build inscriptions` emits `exempt_tokens_by_reason` counts in `report.json`, `report.md`, and `--json`, and emits `manifest.json` (listed in `SHA256SUMS`) for `YYYY.MM.DD-N` versions. `wurda verify` validates `kind: "inscriptions"` manifest entries.

## Breaking changes

`cargo-semver-checks` against `0.1.1` (default features and `--features cli`) reported 1 failing check (`constructible_struct_adds_field`, 234 of 235 checks passing) for new public fields on four exhaustively constructible structs:

- `CoreConfig` (`src/types.rs`): added `inscriptions_pack`
- `CoreInfo` (`src/types.rs`): added `inscriptions_pack`
- `EntryDetail` (`src/types.rs`): added `attestations`
- `Attestation` (`src/types.rs`): added `signum`, `object_type`, `object_type_sv`, `object_type_en`, `find_place`, `dating`, `token_raw`, `token_normalised`, `kind`, `matched_form`, `reading`, `translation`, `basis`, `sources`

The CLI `--json` envelope (`format: 1`) stays backwards-compatible. Comparing `0.1.1` and `0.2.0` on the `2026.10.01-1` lexicon pack (no inscriptions pack) for `wulfaz`, `farnōną`, `gōdaz`, and `sa` shows only `"wurda": "0.1.1"` -> `"0.2.0"` and the additive `"attestations": []` field on `entry` (`forms` and `Core::etymology` are identical).

## Example Output (`2026.10.01-1` + `2026.12.20-1` Packs)

### `wurda attests harjaz`

```txt
harjaz  noun, "army; army leader; commander; warrior"  attested
  DR 207    comb, Vimose, Fyn, Denmark        Proto-Norse period, ca 160 (Imer 2007)        harja
  Bo KJ73   runestone, Rö, Bohuslän, Sweden   Proto-Norse period, 160–375/400 (Imer 2007)   in swabaharjaz
Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

### `wurda inscription "DR 207"`

```txt
DR 207 (DR 207 U)  [KJ 26, DK Fyn 19]
Object: comb, bone
Find place: Vimose, Næsbyhoved Broby sn, Odense hd, Fyn, Denmark
Location: Nationalmuseet (22657)
Dating: Proto-Norse period, ca 160 (Imer 2007)
Transliteration: harja
Runes: ᚺᚨᚱᛃᚨ
Normalisation (National Old Nordic): "Harja.
Normalisation (Old West Norse): "Harja.
Translation (English): Harja.
Linked tokens
  harja -> gem-pro/harjaz-1 (direct, sources_agree)
Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

### `wurda entry harjaz`

```txt
harjaz (gem-pro/harjaz-1)  noun, masculine, ja-stem  attested
Runes: ᚺᚨᚱᛃᚨᛉ (harjaz)
1. army
2. army leader; commander; warrior
Etymology: From Proto-Indo-European *kóryos (“war, troops”), from *ker- (“army”). Cognate with Old Irish cuire (“troop, host, company; muster”), Lithuanian kãras, kãrias (“war”), Ancient Greek κοίρανος (koíranos, “ruler, commander, military leader”), Old Persian 𐎣𐎠𐎼 (k-a-r /⁠kāra⁠/, “people of war, army”).
Possibly attested as a vocative or combining form hari on Negau B, a helmet dated to 450–350 BCE (although the inscription may have been added much later with a terminus ante quem of 50 BCE, when the hoard was buried). First attested with certainty as runic harja (2nd century, Vimose), although the latter inscription may be considered to postdate Proto-Germanic.
Links: ine-pro: *kóryos, sga: cuire, lt: kãras, grc: κοίρανος, peo: 𐎣𐎠𐎼
Descendants: gmw-pro: *hari, gmq-pro: *ᚺᚨᚱᛃᚨᛉ, gmq-pro: ᚺᚨᚱᛃᚨ, gmq-pro: ᛊᚹᚨᛒᚨᚺᚨᚱᛃᚨᛉ, got: 𐌷𐌰𐍂𐌾𐌹𐍃, xvn: *haris, urj-fin-pro: *karja
Sources: Wiktionary: Reconstruction:Proto-Germanic/harjaz (https://en.wiktionary.org/wiki/Reconstruction:Proto-Germanic/harjaz, dump 2026-10-01) (imported)
Attested in: DR 207, Bo KJ73 (in swabaharjaz)
Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

## Install

From crates.io:

```sh
cargo install wurda --version 0.2.0 --features cli
```

Include `--features authoring` for `data install`, `build lexicon`, `build inscriptions`, `validate`, `diff`, `sign`, `verify`, and `vectors`.

Or install prebuilt binaries (built with `cli` and `authoring` features) using the GitHub Release installers (`wurda-installer.sh` or `wurda-installer.ps1`) for `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, and `x86_64-pc-windows-msvc`.

Data packs:

- Lexicon pack: download `wurda-lexicon-gem-pro-2026.10.01-1.wpk` and its `.minisig` from [`wurda-lexicon-data` `2026.10.01-1`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-1).
- Inscriptions pack: download `wurda-inscriptions-2026.12.20-1.wpk` and its `.minisig` from [`wurda-inscriptions` `2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1).

```sh
wurda data install wurda-lexicon-gem-pro-2026.10.01-1.wpk
wurda data install wurda-inscriptions-2026.12.20-1.wpk
```
