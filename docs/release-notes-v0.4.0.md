# Wurda v0.4.0 Release Notes

Wurda `0.4.0` ships the dithematic Proto-Germanic name builder across the Rust SDK, CLI, and WebAssembly bindings, moves all engine dependencies onto published crates.io `0.2.0` releases, and adopts the signed format `2.1` lexicon pack [`2026.10.01-2`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-2).

Engine crates: `wurda-alphabet 0.1.0`, `wurda-prosody 0.1.0`, [`wurda-morphology 0.2.0`](https://crates.io/crates/wurda-morphology/0.2.0), [`wurda-lexicon 0.2.0`](https://crates.io/crates/wurda-lexicon/0.2.0), and [`wurda-lexicon-builder 0.2.0`](https://crates.io/crates/wurda-lexicon-builder/0.2.0). Signed data packs: lexicon [`2026.10.01-2`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-2) (`4,733,478 B`, format `2.1`) and inscriptions [`2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1) (`213,032 B`, format `1.0`), both signed with key ID `92C302CDDA0F3753`. `wurda/wasm` (`wurda-wasm`) remains `publish = false` and unpublished.

## What Changed

- **Proto-Germanic name builder:** Added `Core::build_name`, `Core::name_elements`, CLI `wurda name FIRST SECOND [--female]` and `wurda name --elements`, and WebAssembly `buildName` and `nameElements`. Output shows one of four labels (`attested`, `known`, `new`, `guessed`), accepted inscription citations with Rundata attribution, carved form and carved runes, rule warnings with supporting names and counter-examples, full paradigms, and Elder Futhark spelling traces.
- **Format `2.1` lexicon pack support:** Reads the optional `NAME_ELEMENTS` section (`17`) in `2026.10.01-2`. On format `2.0` packs without name data, existing commands continue to work and `wurda name` clearly states that the installed pack has no name data and how to update it.
- **Shared bindings and pack verification:** Added the `bindings` feature (`wurda::bindings`) for shared JSON request parsing and envelope dispatch, added `wurda::verify_pack_signature`, `verify_pack_signature_with_key`, and `PackVerification`, and exposed `verifyPack` in `wurda-wasm`.
- **Published engine dependencies:** Switched `wurda-morphology`, `wurda-lexicon`, and `wurda-lexicon-builder` from git revisions to crates.io `0.2.0`. No git or external path dependencies remain.

## Breaking changes

`cargo-semver-checks` against `0.3.1` reports `constructible_struct_adds_field` (207 of 208 checks passing, 1 failed) under both default features and `--features cli` because the placeholder `NameRequest` and `NameResponse` structs (previously returning `not_available`) were replaced with full structs:

- `NameRequest`: added fields `female`, `language`, `pairing`.
- `NameResponse`: added fields `nominative`, `language`, `class`, `class_label`, `gender`, `label`, `wiktionary_entry_id`, `inscriptions`, `carved_form`, `carved_runes`, `first`, `second`, `warnings`, `runes`, `paradigm`, `inscriptions_attribution`.

No other public type, function, or JSON envelope command changed incompatibly. `--json` output for `entry`, `forms`, `attests`, and `inscription` matches `0.3.1` exactly (aside from the `"wurda"` version field).

## Real `wurda name` Output

Captured from the signed `2026.10.01-2` lexicon pack and `2026.12.20-1` inscriptions pack:

### Attested in an inscription (`hlewaz gastiz`)

```text
$ wurda name hlewaz gastiz
Hlewagastiz  masculine, i-stem (like *gastiz)
attested  DR 12, gold horn, Gallehus, Sønderjylland, Denmark, Proto-Norse period, 375/400–460/470 (Imer 2007), carved: hlewagastiz
hlewa-   *hlewaz "fame"   attested first-part form (DR 12)
-gastiz  *gastiz "stranger, guest"   attested name ending
runes    ᚺᛚᛖᚹᚨᚷᚨᛊᛏᛁᛉ

Trace
  x l e w a g a s t i z   sounds from hlewagastiz
  eld.z                   z is written ᛉ; it never starts a word
  ᚺ ᛚ ᛖ ᚹ ᚨ ᚷ ᚨ ᛊ ᛏ ᛁ ᛉ   letters

Paradigm
               Singular      Plural
Nominative     hlewagastiz   hlewagastīz
Vocative       hlewagasti    hlewagastīz
Accusative     hlewagastį    hlewagastinz
Genitive       hlewagastīz   hlewagastijǫ̂
Dative         hlewagastī    hlewagastimaz
Instrumental   hlewagastī    hlewagastimiz

Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

### Attested in an inscription and known in Wiktionary (`swebaz harjaz`)

```text
$ wurda name swebaz harjaz
Swēbaharjaz  masculine, ja-stem (like *harjaz)
attested  Bo KJ73, granite runestone, Rö, Bohuslän, Sweden, Proto-Norse period, 160–375/400 (Imer 2007), carved: swabaharjaz
known     gem-pro/swebaharjaz-1
swēba-   *swēbaz "someone of the Suebi (a Swabian, but this has a modern meaning)"   attested first-part form
-harjaz  *harjaz "army"   attested name ending
runes    ᛊᚹᛖᛒᚨᚺᚨᚱᛃᚨᛉ

Trace
  s w ɛ:long b a x a r j a z   sounds from swēbaharjaz
  eld.length                   ɛ:long -> ɛ (Long and overlong vowels are written like short ones)
  eld.e1                       ɛ -> elder.ehwaz (Long ē (ē₁) is written ᛖ; Northwest Germanic had ā here)
  eld.z                        z is written ᛉ; it never starts a word
  ᛊ ᚹ ᛖ ᛒ ᚨ ᚺ ᚨ ᚱ ᛃ ᚨ ᛉ        letters

Paradigm
               Singular                  Plural
Nominative     swēbaharjaz               swēbaharjōz, swēbaharjōs
Vocative       swēbahari                 swēbaharjōz, swēbaharjōs
Accusative     swēbaharją                swēbaharjanz
Genitive       swēbaharjas, swēbaharis   swēbaharjǫ̂
Dative         swēbaharjai               swēbaharjamaz
Instrumental   swēbaharjō                swēbaharjamiz

Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

### Known in Wiktionary (`harjaz gastiz`)

```text
$ wurda name harjaz gastiz
Harjagastiz  masculine, i-stem (like *gastiz)
known     gem-pro/harjagastiz-1
harja-   *harjaz "army"   attested first-part form
-gastiz  *gastiz "stranger, guest"   attested name ending
runes    ᚺᚨᚱᛃᚨᚷᚨᛊᛏᛁᛉ

Trace
  x a r j a g a s t i z   sounds from harjagastiz
  eld.z                   z is written ᛉ; it never starts a word
  ᚺ ᚨ ᚱ ᛃ ᚨ ᚷ ᚨ ᛊ ᛏ ᛁ ᛉ   letters

Paradigm
               Singular      Plural
Nominative     harjagastiz   harjagastīz
Vocative       harjagasti    harjagastīz
Accusative     harjagastį    harjagastinz
Genitive       harjagastīz   harjagastijǫ̂
Dative         harjagastī    harjagastimaz
Instrumental   harjagastī    harjagastimiz
```

### New combination from attested elements (`ansuz wulfaz`)

```text
$ wurda name ansuz wulfaz
Ansuwulfaz  masculine, a-stem (like *wulfaz)
new
ansu-    *ansuz "deity, god"   attested first-part form
-wulfaz  *wulfaz "wolf"   attested name ending
runes    ᚨᚾᛊᚢᚹᚢᛚᚠᚨᛉ

Trace
  a n s u w u l f a z   sounds from ansuwulfaz
  eld.z                 z is written ᛉ; it never starts a word
  ᚨ ᚾ ᛊ ᚢ ᚹ ᚢ ᛚ ᚠ ᚨ ᛉ   letters

Paradigm
               Singular                 Plural
Nominative     ansuwulfaz               ansuwulfōz, ansuwulfōs
Vocative       ansuwulf                 ansuwulfōz, ansuwulfōs
Accusative     ansuwulfą                ansuwulfanz
Genitive       ansuwulfas, ansuwulfis   ansuwulfǫ̂
Dative         ansuwulfai               ansuwulfamaz
Instrumental   ansuwulfō                ansuwulfamiz
```

### Guessed first element (`dagaz gastiz`)

```text
$ wurda name dagaz gastiz
Dagagastiz  masculine, i-stem (like *gastiz)
warning  guessed first-part form 'daga-' from '*dagaz' (noun.a.m) by rule 'gem.name.first.a' (16 of 18 attested); examples: gaiza-, auda-, aþala-, staina-; not: ala- (*allaz), þursa- (*þurisaz)
guessed
daga-    *dagaz "day (the period between sunrise and sunset)"   guessed by rule gem.name.first.a
-gastiz  *gastiz "stranger, guest"   attested name ending
runes    ᛞᚨᚷᚨᚷᚨᛊᛏᛁᛉ

Trace
  d a g a g a s t i z   sounds from dagagastiz
  eld.z                 z is written ᛉ; it never starts a word
  ᛞ ᚨ ᚷ ᚨ ᚷ ᚨ ᛊ ᛏ ᛁ ᛉ   letters

Paradigm
               Singular     Plural
Nominative     dagagastiz   dagagastīz
Vocative       dagagasti    dagagastīz
Accusative     dagagastį    dagagastinz
Genitive       dagagastīz   dagagastijǫ̂
Dative         dagagastī    dagagastimaz
Instrumental   dagagastī    dagagastimiz
```

### Feminine rule switch (`ansuz wulfaz --female`)

```text
$ wurda name ansuz wulfaz --female
Ansuwulfō  feminine, ō-stem (like *wulfō)
warning  guessed feminine ending '-wulfō' (noun.o.f) from '-wulfaz' (noun.a.m) by rule 'gem.name.female.a'; Follows strong a/o adjective gender switch (-wulfaz -> -wulfō).
guessed
ansu-    *ansuz "deity, god"   attested first-part form
-wulfō   *wulfaz "wolf"   guessed by rule gem.name.female.a
runes    ᚨᚾᛊᚢᚹᚢᛚᚠᛟ

Trace
  a n s u w u l f o:long   sounds from ansuwulfō
  eld.length               o:long -> o (Long and overlong vowels are written like short ones)
  ᚨ ᚾ ᛊ ᚢ ᚹ ᚢ ᛚ ᚠ ᛟ        letters

Paradigm
               Singular     Plural
Nominative     ansuwulfō    ansuwulfôz
Vocative       ansuwulfō    ansuwulfôz
Accusative     ansuwulfǭ    ansuwulfōz
Genitive       ansuwulfōz   ansuwulfǫ̂
Dative         ansuwulfōi   ansuwulfōmaz
Instrumental   ansuwulfō    ansuwulfōmiz
```

## Install and Verify

```sh
cargo install wurda --version 0.4.0 --features cli --locked

curl -fLO https://github.com/andskur/wurda-lexicon-data/releases/download/2026.10.01-2/wurda-lexicon-gem-pro-2026.10.01-2.wpk
curl -fLO https://github.com/andskur/wurda-lexicon-data/releases/download/2026.10.01-2/wurda-lexicon-gem-pro-2026.10.01-2.wpk.minisig
curl -fLO https://github.com/andskur/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk
curl -fLO https://github.com/andskur/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk.minisig

wurda data install wurda-lexicon-gem-pro-2026.10.01-2.wpk
wurda data install wurda-inscriptions-2026.12.20-1.wpk

wurda name hlewaz gastiz
wurda name --elements
wurda entry harjaz
wurda attests harjaz
```

The manual fallback is to copy each `.wpk` file and its `.minisig` file into the platform data directory (`~/.local/share/wurda` on Linux, `~/Library/Application Support/wurda` on macOS, `%APPDATA%\wurda` on Windows) or into `WURDA_DATA`.
