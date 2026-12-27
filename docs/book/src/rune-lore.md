# Runes, Rune Poems, and Kennings

The `rune`, `poem`, and `kennings` commands expose cross-alphabet rune metadata from `wurda-alphabet` together with sourced poems, kennings, descriptions, and rune meanings from an optional `wurda-rune-lore` pack (`WURDARL\0`).

## Installing the rune-lore pack

Install the signed pack with `wurda data install`, alongside any lexicon or inscription packs:

```sh
wurda data install wurda-rune-lore-<version>.wpk
```

`wurda data install` verifies the pack signature (when a `.minisig` file is present), SHA-256 hash, bounds, and record table before placing it in the data directory. Installing a newer `wurda-rune-lore-*.wpk` replaces older rune-lore packs without touching lexicon or inscription packs.

`rune`, `poem`, and `kennings` work without any lexicon pack installed. Without a rune-lore pack:

- `wurda rune` still returns script metadata, historical names, forms, transliteration, sounds, and cross-alphabet links, along with a notice explaining how to install the pack.
- `wurda poem` and `wurda kennings` return a `not_available` error explaining how to install the pack.

## Looking up a rune

```sh
wurda rune ᚠ
wurda rune ᚨ --script elder-futhark
wurda rune feoh
wurda rune ᛈ
```

Queries match a rune sign, a `letter_id`, an exact historical name, or a plain Latin name folded without diacritics or asterisks (`fe` matches `fé`, `fehu` matches `*fehu`). Blocks are returned in canonical script order: Elder Futhark, Younger Futhark (long-branch, short-twig, staveless), medieval runes, and Anglo-Saxon futhorc.

Every answer names its cited sources and preserves scholarly status labels (`attested`, `reconstructed`, `disputed`, or `uncertain`). Modern descriptions stored on letters without a historical name carry `description: true`.

## Reading rune poems

```sh
wurda poem
wurda poem old-english
wurda poem norwegian
wurda poem icelandic
wurda poem swedish
wurda poem abecedarium
```

Without an argument, `wurda poem` lists all five texts with stanza counts. With an ID, it returns the full poem including edition text, normalised text where available, translations, draft/review status, stanza notes, manuscript variants, edition metadata, and cited bibliography works.

Third-party translations under permission (such as the English translation of the Swedish rune poem, © Nordic Animism) keep their credit, rights statement, and source URL directly on the translation record and are excluded from CC BY-SA 4.0.

## Kennings

```sh
wurda kennings fé
wurda kennings fé --all
```

By default, `wurda kennings` returns only items with `kind: "kenning"`. Pass `--all` to also include entries with `kind: "description"`.

## Building a `WURDARL\0` pack (`authoring`)

```text
wurda build rune-lore \
  --corpus /path/to/wurda-rune-lore \
  --lexicon /path/to/wurda-lexicon-non.wpk \
  --lexicon /path/to/wurda-lexicon-gem-pro.wpk \
  --data-version 2026.12.27-1 \
  --out ./dist
```

The builder checks every `letter_id` against the built-in `wurda-alphabet`, checks `non/` and `gem-pro/` word IDs against the supplied `--lexicon` packs, emits only `accepted` word links, enforces that third-party translation files include non-empty `credit`, `rights`, and `source_url`, and writes a deterministic zstd-compressed `WURDARL\0` pack (`<= 250,000 B`), `manifest.json`, and `SHA256SUMS`.

## Container format (`WURDARL\0`)

All header integers are little-endian:

- `0..8`: magic `WURDARL\0`
- `8..10`: format major (`1`)
- `10..12`: format minor (`1`)
- `12..14`: `data_version` byte length (`1..=64`)
- `14..(14 + len)`: UTF-8 `data_version`
- next 32 bytes: SHA-256 of the compressed payload
- next 4 bytes: compressed payload length (`u32` LE)
- remaining bytes: zstd-compressed payload (capped at `2 MiB` decompressed, `250,000 B` compressed), containing pack metadata and a uniform tagged record table `(tag: u8, id, aux, keys, works, json)`.
