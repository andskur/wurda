# CLI Guide

The `wurda` binary provides dictionary lookup, morphology, runic rendering/reading, and (when built with `--features authoring`) data-pipeline, signing, and conformance vector tools.

## Global Options

| Option | Default | Meaning |
| --- | --- | --- |
| `--json` | off | Print the canonical JSON envelope (`format: 1`) instead of human output |
| `--data <DIR>` | `WURDA_DATA`, else platform data dir | Directory scanned for `.wpk` pack files |
| `--pack <FILE>` | none | Load explicit `.wpk` pack file(s); repeatable; overrides `--data` |
| `--lang <CODE>` | `gem-pro` | Target language code |
| `--pairing <ID>` | language default (`gem-pro.elder-futhark`) | Orthography pairing for `write`, `read`, `translit` (`none` for translit-only `read`) |
| `--color <WHEN>` | `auto` | Control ANSI terminal color (`auto`, `always`, `never`) |
| `-q`, `--quiet` | off | Suppress informational summaries and stderr warnings |

## JSON Output Envelope

With `--json`, every command emits one JSON object matching [envelope.schema.json](https://github.com/wurdanet/wurda/blob/main/schemas/cli/envelope.schema.json).

```sh
wurda --json --pack fixture.wpk analyse swerdamaz
```

Example output:

```json
{
  "format": 1,
  "wurda": "0.17.0",
  "command": "analyse",
  "ok": true,
  "result": {
    "form": "swerdamaz",
    "analyses": [
      {
        "entry_id": "gem-pro/swerda-1",
        "lemma": "swerdą",
        "class": "noun.a.n",
        "slot": "Case=Dat|Number=Plur",
        "source": "pack",
        "score": 1000000,
        "undone_rules": [],
        "label": {
          "kind": "reconstructed",
          "inscriptions": [],
          "checked_against": null
        }
      }
    ]
  },
  "error": null
}
```

On failure, `ok` is `false`, `result` is `null`, and `error` holds `{ "code", "message", "details" }`. Even `clap` usage errors emit a valid JSON envelope when `--json` is passed.

## Exit Codes

| Code | Meaning |
| --- | --- |
| `0` | Success (including empty `search` or `analyse` results, or `BrokenPipe`) |
| `2` | CLI usage error or out-of-range flag value |
| `3` | Input or lookup error (`invalid_input`, `input_too_long`, `not_found`, `retired`, unknown language/pairing/script/character, unmapped input/sound, `lemma_class_mismatch`, `missing_stems`) |
| `4` | Data or missing-file error (`pack`, `rule_pack`, `table_pack`, `duplicate_language`, `not_available`, missing pack dir or input file) |
| `5` | Build or validation failure (`build_failed`, `validation_failed`, including conformance vector drift) |
| `6` | Cryptographic signature, manifest, or hash verification failure (`signature`, `manifest`, `incompatible`, `pack_hash`) |

---

## User Commands (`--features cli`)

Examples below use `fixture.wpk` to stand for a built or installed `.wpk` pack such as `dist/wurda-lexicon-gem-pro-2026.10.01-2.wpk` (see [Obtaining a Pack or Building a Preview Pack](install.md#obtaining-a-pack-or-building-a-preview-pack)).

### `wurda search`

Search headwords, inflected forms, and English glosses.

```sh
wurda --pack fixture.wpk search sword --limit 3
wurda --pack fixture.wpk search sword --mode gloss --no-typos
wurda --pack fixture.wpk --pack inscriptions.wpk search --attested-only
```

Example output:

```txt
*swerdą    gem-pro/swerda-1    noun, neuter, a-stem       sword   reconstructed
*mēkijaz   gem-pro/mekijaz-1   noun, masculine, ja-stem   sword   reconstructed
*wibraz    gem-pro/wibraz-1    noun, masculine, a-stem    sword   reconstructed
3 results (truncated). Data: English Wiktionary contributors via kaikki.org (wiktextract; Tatu Ylonen, LREC 2022) and Wurda contributors, CC BY-SA 4.0
```

Options: `--mode auto|headword|gloss`, `--limit <N>`, `--no-typos`, `--attested-only` (query optional when set).

#### Example output with inscriptions pack (signed packs 2026.10.01-2 and 2026.12.20-1)

Output of `wurda search --attested-only --limit 5`:

```txt
after        gem-pro/after-2        adposition                     after, behind                                attested
alhs         gem-pro/alhs-1         noun, masculine, root-s stem   shelter; building                            attested
aljamarkiz   gem-pro/aljamarkiz-1   adjective, i-stem              foreign (literally, “other-borderland-ed”)   attested
aljaz        gem-pro/aljaz-1        determiner, ja-stem            other, another, else                         attested
alu          gem-pro/alu-1          noun, neuter, u-stem           beer, ale                                    attested
5 results (truncated). Data: English Wiktionary contributors via kaikki.org (wiktextract; Tatu Ylonen, LREC 2022) and Wurda contributors, CC BY-SA 4.0; Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

Output of `wurda search sword --attested-only`:

```txt
mēkijaz   gem-pro/mekijaz-1   noun, masculine, ja-stem   sword   attested
1 result. Data: English Wiktionary contributors via kaikki.org (wiktextract; Tatu Ylonen, LREC 2022) and Wurda contributors, CC BY-SA 4.0; Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

### `wurda entry`

Show full details for an entry by stable ID (`gem-pro/swerda-1`) or headword lemma (`hildiz`). Ambiguous lemmas list candidate IDs cleanly.

```sh
wurda --pack fixture.wpk entry gem-pro/hildiz-1
wurda --pack fixture.wpk entry ab --no-runes
wurda --pack fixture.wpk entry heruz --tree --depth 2
```

Example output for `wurda --pack fixture.wpk entry heruz --tree --depth 2`:

```txt
*heruz (gem-pro/heruz-1)  noun, masculine, u-stem  reconstructed, no inscriptions checked yet
Runes: ᚺᛖᚱᚢᛉ (heruz)  reconstructed
1. sword, dagger
Etymology: From a Proto-Indo-European *ḱérus or *ḱérh₂us (“pointed stick, arrow, spear, sword”), possibly from the root *ḱerh₂- (“head; horn”) or from *(s)ker- (“to cut”). Cognate with Sanskrit शरु (śáru, “missile, dart, arrow”).
Links: ine-pro: *ḱérus, sa: शरु
Descendants
├─ gmw-pro  Proto-West Germanic  *heru
│  ├─ ang  Old English  heoru
│  └─ osx  Old Saxon  *heru
│     └─ … 1 more
├─ gmq-pro  Proto-Norse  *ᚺᛖᚱᚢᛉ (*heruʀ)
│  ├─ gmq-pro  Proto-Norse  ᚺᛡᛖᚱᚢᚹᚢᛚᚨᚠᛁᛉ (hᴀeruwulafiʀ)
│  └─ non  Old Norse  hjǫrr
│     └─ … 1 more
└─ got  Gothic  𐌷𐌰𐌹𐍂𐌿𐍃 (hairus)
Sources: Wiktionary: Reconstruction:Proto-Germanic/heruz (https://en.wiktionary.org/wiki/Reconstruction:Proto-Germanic/heruz, dump 2026-10-01) (imported)
```

Options: `--no-runes`, `--tree` (replace the flat first-level `Descendants:` line with a merged box-drawing descendant tree with English language names from the pinned `2026-10-01` Wiktionary extract), `--depth <N>` (`N >= 1`, requires `--tree`; cut branches print `… N more` with the hidden merged line count). Without `--tree`, human output is unchanged. `--json` output does not change with or without `--tree` or `--depth`. Exits `3` (`not_found`) when no matching entry exists, and `2` on invalid `--depth` usage.

Known data limits: descendant nodes carry no borrowing flag (loanwords appear alongside inherited descendants), and `target_id` is empty when a single pack is loaded. When Wiktionary provides a `roman` spelling for a non-Latin descendant term (for example `ᚺᛟᚱᚾᚨ (horna)`, `𐌷𐌰𐌿𐍂𐌽 (haurn)`, `האָרן (horn)`), Wurda stores and displays that spelling verbatim without transliterating at runtime. Wiktionary writes Proto-Norse `ᛉ` as `ʀ` (so `*ᚺᛚᛖᚹᚨᛉ` appears as `*hlewaʀ`), while Wurda's own transliteration uses `z`. Terms without a Wiktionary `roman` value show only their original script. Terms starting with `*` are reconstructed; the rest are attested.

When an inscriptions pack is loaded and an entry has accepted attestations, `wurda entry` shows the full attesting inscriptions (runes, full Rundata transliteration with the attesting token highlighted, and English translation, wrapped with a hanging indent) when there are 3 or fewer, or a summary line pointing to `wurda attests <lemma>` when there are more than 3, followed by the required Rundata attribution line.

#### Example output with inscriptions pack (signed packs 2026.10.01-2 and 2026.12.20-1)

Output of `wurda entry þeubaz`:

```txt
þeubaz (gem-pro/theubaz-1)  noun, masculine, a-stem  attested
Runes: ᚦᛖᚢᛒᚨᛉ (þeubaz)  reconstructed
1. thief
Etymology: From Pre-Proto-Germanic *tewpós, further origin is unknown. Probably related to Lithuanian tupė́ti (“to crouch, cower, squat”) (from Proto-Indo-European *tewp- (“to get down, conceal oneself”)), or perhaps Lithuanian taupýti (“to keep, save”), Latvian taũpît (“to keep, save”). Alternatively, borrowed from a non-Indo-European substrate.
Links: lt: tupė́ti, ine-pro: *tewp-, lt: taupýti, lv: taũpît, qfa-sub: -
Descendants: gmw-pro: *þeub
Sources: Wiktionary: Reconstruction:Proto-Germanic/þeubaz (https://en.wiktionary.org/wiki/Reconstruction:Proto-Germanic/%C3%BEeubaz, dump 2026-10-01) (imported)
Attested in:
  Vg IK639   bracteate (C-type), Trollhättan, Västergötland, Sweden   Proto-Norse period   in mariþeubaz
    Runes: ᛖ ᛖᚲᚱᛁᛚᚨᛉ [[ᛗᚨᚱᛁᚦᛖᚢᛒᚨᛉ]] ᚺᚨᛁᛏᛖ ᚹᚱᚨᛁᛏ ᚨᛚᚨᚦᛟ
    Transliteration: · e (e)^krilaz · [[mariþeubaz]] haite · wrait alaþo
    Translation: I the eril am called Mariþeubaz (= the sea thief / the famous
                 thief), I wrote a nourishing charm(?).
Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

### `wurda forms`

Print the full inflectional paradigm table for an entry ID or unambiguous lemma. Nouns and pronouns with case and number rows print a case-by-number table. Verbs print an optional non-finite line (`Infinitive`, `Present participle`, `Past participle`) followed by `Present active` (`Indicative`, `Subjunctive`, `Imperative`), `Past active` (`Indicative`, `Subjunctive`), and `Present passive` (`Indicative`, `Subjunctive`) blocks with rows `1st sg` to `3rd pl` (including dual). Adjectives (and determiners, numerals, or pronouns with `Strength`) print an optional `Comparative` / `Superlative` line followed by `Strong` and `Weak` blocks (`Masculine`, `Feminine`, `Neuter`) with rows `Nominative sg` to `Instrumental pl`. Gendered determiners and pronouns without `Strength` print one `Masculine` / `Feminine` / `Neuter` block without a heading, and case-only entries (such as reflexive `se-`) print a two-column case and `Form` table. Empty rows and empty blocks are dropped, missing cells show an en dash (`U+2013`), multiple forms in one slot are joined with `, `, column widths ignore combining marks, and any slot that does not fit a table cell is printed after the tables in the flat list format.

```sh
wurda --pack fixture.wpk forms swerdą
wurda --pack fixture.wpk forms gem-pro/swerda-1
wurda --pack fixture.wpk forms beraną
wurda --pack fixture.wpk forms gōdaz
```

Example output for `wurda --pack fixture.wpk forms swerdą`:

```txt
*swerdą, noun, neuter, a-stem (gem-pro/swerda-1)

               Singular           Plural
Nominative     swerdą             swerdō
Vocative       swerdą             swerdō
Accusative     swerdą             swerdō
Genitive       swerdas, swirdis   swerdǫ̂
Dative         swerdai            swerdamaz
Instrumental   swerdō             swerdamiz
```

If given an ambiguous lemma (such as `ab`), `wurda forms` exits `3` and populates structured candidate IDs in `error.details.candidates`.

When an inscriptions pack is loaded and the word has accepted attestations, `wurda forms` prints a `Carved:` line under the heading listing each distinct carved form with its signums (prefixing compounds with `in `, capping each form at three signums followed by `and N more`), and ends the output with the Rundata attribution line. Generated forms in the table are always labelled `reconstructed` in `--json` output, and the paradigm header keeps the word's own label.

Output of `wurda forms harjaz` (signed packs 2026.10.01-2 and 2026.12.20-1):

```txt
harjaz, noun, masculine, ja-stem (gem-pro/harjaz-1)
Carved: harja (DR 207), in swabaharjaz (Bo KJ73)

               Singular        Plural
Nominative     harjaz          harjōz, harjōs
Vocative       hari            harjōz, harjōs
Accusative     harją           harjanz
Genitive       harjas, haris   harjǫ̂
Dative         harjai          harjamaz
Instrumental   harjō           harjamiz

Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

### `wurda attests`

List accepted runic inscriptions attesting a lemma or entry ID (direct hits first, then compounds shown as `in <compound>`). By default, each entry includes the full inscription: runes, verbatim Rundata transliteration with the attesting token highlighted (bold and reverse video on a TTY, `[[ ]]` when output is not a TTY or with `NO_COLOR`), and verbatim English translation, wrapped at the terminal width (or 80 columns when not a TTY) with a hanging indent. Pass `--short` for the compact one-line-per-inscription layout. Human output shows every gloss in the header joined with `; `, English object types, region or Swedish province where Rundata specifies it, full country names, and spelled-out Rundata period codes (for example `Proto-Norse period, ca 160 (Imer 2007)`). JSON keeps the verbatim Swedish fields alongside additive `object_type_sv`, `object_type_en`, `transliteration`, `runes`, `token_span`, `token_runes_span`, verbatim `dating`, and ISO country codes. Requires a loaded inscriptions pack (`WURDAIP\0`) via `--pack` or `WURDA_DATA`. Every human output ends with the required Rundata source line; `--json` carries the same metadata under `result.source`.

```sh
wurda --pack fixture.wpk --pack inscriptions.wpk attests swerdą
wurda --pack fixture.wpk --pack inscriptions.wpk attests swerdą --short
```

#### Example output (signed packs 2026.10.01-2 and 2026.12.20-1)

Output of `wurda attests þeubaz --short`:

```txt
þeubaz  noun, "thief"  attested
  Vg IK639   bracteate (C-type), Trollhättan, Västergötland, Sweden   Proto-Norse period   in mariþeubaz
Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

### `wurda inscription`

Show one inscription record by signum (such as `"DR 207"`) or stable ID (`dr-207`), including English object type and material labels, find place with full country name, spelled-out dating, verbatim transliteration, runes rendered via Alphabet, Rundata normalisations labelled `Normalisation (National Old Nordic)` (`FORNSPR`), `Normalisation (Old West Norse)` (`FVN`), and `Translation (English)` (`ENGLISH`), accepted linked tokens, and the required Rundata source line. JSON preserves every verbatim Swedish field alongside additive `*_sv` and `*_en` properties. Requires a loaded inscriptions pack (`WURDAIP\0`).

```sh
wurda --pack fixture.wpk --pack inscriptions.wpk inscription dr-207
```

#### Example output (signed packs 2026.10.01-2 and 2026.12.20-1)

Output of `wurda inscription dr-207`:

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

#### Photos

The photo collection of `wurda-inscriptions` has an index file, `photos.json`. Save it as `inscription-photos.json` in the data directory, or pass it with `--photos FILE`. The command then prints one line per openly licensed photo with the photographer, the licence and the source page. When there is no open photo but another site shows one, it prints a link to that site. JSON output gets a `photos` field keyed by inscription ID.

```txt
Photo: Roberto Fortuna og Kira Ursem, Nationalmuseet, Danmark (CC BY-SA 4.0) https://samlinger.natmus.dk/do/asset/4148
```

### `wurda name`

Build a two-element Proto-Germanic personal name from two lemmas, entry IDs, or bare attested forms, or list attested first and second elements with `--elements`. Pass `--female` to switch a masculine ending to a feminine form by rule (or keep inherently feminine endings such as `-hildiz` and `-bergō`). Every name carries one of four labels (`attested`, `known`, `new`, `guessed`), Elder Futhark runes, full paradigm rows, and rule warnings when any part is guessed. Requires a format 2.1 lexicon pack containing `NAME_ELEMENTS`; loading an inscriptions pack adds carved forms, object details, find places, dating, and Rundata attribution. See [Name Builder](names.md) for the full rule summary and examples.

```sh
wurda --pack names-fixture.wpk --pack names-inscriptions.wpk name hlewaz gastiz
wurda --pack names-fixture.wpk --pack names-inscriptions.wpk name ansuz wulfaz --female
wurda --pack names-fixture.wpk --pack names-inscriptions.wpk name --elements
```

### `wurda analyse`

Analyse an inflected surface form into ranked entry/slot analyses (`from the pack`, `from the analyser`, or `guess`).

```sh
wurda --pack fixture.wpk analyse swerdamaz
```

Example output:

```txt
*swerdą   gem-pro/swerda-1   dative plural (Case=Dat|Number=Plur)   from the pack
```

### `wurda compare`

Compare 2 to 8 words side by side (lemmas or entry IDs). Shows the word label, Elder Futhark runes and rune count, English meaning, gender and class, alliteration stave, full rhyme rime and total rhymes, attesting inscriptions, and singular case forms without per-form attested labels. Adjectives show strong masculine singular forms with a note, and verbs or adverbs leave the case rows empty. Words that alliterate or rhyme together are listed under the table. When more words are given than fit the terminal width (`COLUMNS`), the table wraps into stacked blocks.

```sh
wurda --pack fixture.wpk compare dagaz hundaz swerdą gōdaz
wurda --pack fixture.wpk --json compare dagaz hundaz swerdą gōdaz
```

### `wurda alliterate`

Find lexicon lemmas that alliterate (share the initial stave of the stressed syllable) with a word. The query word does not need to be in the lexicon. Unstressed prefixes (`ga-` for all word classes; `ga-`, `bi-`, `fra-`, `uz-`, `and-`, `anda-`, `ana-`, `at-` for verbs) are skipped when the remainder is at least 3 base letters and exists as a non-affix lemma in the same pack.

```sh
wurda --pack fixture.wpk alliterate harjaz
wurda --pack fixture.wpk alliterate harjaz --pos noun --limit 2
```

Example output for `wurda --pack fixture.wpk alliterate harjaz`:

```txt
Stave h- (harjaz)
*heruz    gem-pro/heruz-1    noun, masculine, u-stem   sword, dagger   reconstructed
*hildiz   gem-pro/hildiz-1   noun, feminine, i-stem    battle, fight   reconstructed
*hundaz   gem-pro/hundaz-1   noun, masculine, a-stem   dog             reconstructed
3 results. Data: English Wiktionary contributors via kaikki.org (wiktextract; Tatu Ylonen, LREC 2022) and Wurda contributors, CC BY-SA 4.0
```

Options: `--pos <POS>` (repeatable or comma-separated), `--limit <N>` (default `50`, max `1000`), `--same-vowel`, `--norse`, `--no-prefix-skip`, `--same-root`. Same-root hits are hidden by default and counted in the summary line (`<N> same-root hidden, --same-root to show`).

### `wurda rhyme`

Find lexicon lemmas that share skaldic internal rhyme (*hending*) with a word: *aðalhending* (full rhyme, same vowel nucleus and following consonants) by default, or *skothending* (half rhyme, same non-empty consonants and different nucleus) with `--half`.

```sh
wurda --pack fixture.wpk rhyme beraną
wurda --pack fixture.wpk rhyme beraną --half
```

Example output for `wurda --pack fixture.wpk rhyme beraną`:

```txt
Rhyme -er- (aðalhending)
*heruz     gem-pro/heruz-1     noun, masculine, u-stem   sword, dagger   reconstructed
*sweraną   gem-pro/swerana-1   verb, strong class 4      to hurt         reconstructed
2 results. Data: English Wiktionary contributors via kaikki.org (wiktextract; Tatu Ylonen, LREC 2022) and Wurda contributors, CC BY-SA 4.0
```

Options: `--pos <POS>` (repeatable or comma-separated), `--limit <N>` (default `50`, max `1000`), `--half`, `--loose`, `--no-prefix-skip`, `--same-root`. Same-root hits are hidden by default and counted in the summary line (`<N> same-root hidden, --same-root to show`). On the full Proto-Germanic pack, `wurda rhyme harjaz` matches `-arj-` words such as `*warjaz`, `*farjaną`, `*karjaną`, `*swarjaną`, `*arjaz`, and `*hwarjaz`, and `wurda rhyme harjaz --half` matches `-rj-` words such as `*hurjaz`, `*burjaną`, `*spurjaną`, and `*sturjô`.

### `wurda metre`

Check verse metre for plain text, a UTF-8 file (`--file PATH`), or a released inscription reading (`--inscription ID [--section LABEL]`) against six metres: `germanic_long_line`, `fornyrdislag`, `malahattr`, `ljodahattr`, `galdralag`, and `drottkvaett`. Use `--list` to print all loaded metres, `--metre NAME` to filter to one metre, and `--lang non` or `--lang ang` for Old Norse and Old English texts. Proto-Germanic texts are checked against all six metres, with later Norse metres labelled `modern_use`. See [Verse Metre Checker](metre.md) for full details.

```sh
wurda metre --list
wurda metre "ek hlewagastiz holtijaz / horna tawido"
wurda --lang non metre --metre ljodahattr "Deyr fé / deyja frændr / deyr sjálfr it sama / ek veit einn / at aldri deyr / dómr um dauðan hvern"
```

### `wurda write`

Render phonological text or an entry ID in runes, showing rewrite `Trace` steps, `Alternative` toggled rules, `Basis:`, and epistemic `Label`. Works packless on plain text.

```sh
wurda write hundaz
wurda --pack fixture.wpk write gem-pro/mekijas-agjo-1 --separator dot --alternatives 2 --no-trace
```

Example output:

```txt
ᚺᚢᛞᚨᛉ   hudaz   reconstructed, no inscriptions checked yet

Trace
  x u n d a z      sounds from hundaz
  eld.nasal-stop   n before d is not written
  eld.z            z is written ᛉ; it never starts a word
  ᚺ ᚢ ᛞ ᚨ ᛉ        letters

Alternative
  ᚺᚢᚾᛞᚨᛉ   hundaz   with the nasal written (eld.nasal-stop-written)

Basis: Proto-Germanic in Elder Futhark, a convention based on inscriptions of the 2nd to 5th century. Pairing gem-pro.elder-futhark, profiles 1.0.0.
```

Options: `--separator none|space|dot|double|cross`, `--direction ltr|rtl|boustrophedon`, `--alternatives <N>` (`0..=16`), `--no-trace`. When given an entry ID, the rune rendering is labelled `attested` only when its transliteration matches the normalised carved form of a `direct` link for that entry (listing only the inscriptions with that spelling). Free text is always `reconstructed`.

For Old Norse (`--lang non`), the default pairing is `non.younger-futhark.long-branch` (a display choice because it needs no special font, not a claim about historical frequency). Use `--pairing` to select `non.younger-futhark.short-twig`, `non.younger-futhark.staveless`, or `non.medieval-runes` (c. 1100 to 1500):

```sh
wurda --lang non write konungʀ
wurda --pairing non.younger-futhark.staveless write steinn --no-trace
```

Example output for `wurda --lang non write konungʀ`:

```txt
ᚴᚢᚾᚢᚴᛦ   kunukR   reconstructed, no inscriptions checked yet

Trace
  k o n u n g ʀ         sounds from konungʀ
  yf.nasal-velar-stop   n omitted (n before k or g is omitted)
  yf.o-u                Oral o is written with the u rune (úr)
  yf.g-k                g is written with the k rune (kaun)
  yf.yr                 Typed ʀ is written with the yr rune (R)
  ᚴ ᚢ ᚾ ᚢ ᚴ ᛦ           letters

Alternatives
  ᚴᚢᚾᚢᚾᚴᛦ   kununkR   with n written before k or g (yf.nasal-velar-stop-written)
  ᚴᚬᚾᚢᚴᛦ    konukR    with oral o written as the fourth rune (yf.o-ass)
  ᚴᚬᚾᚢᚾᚴᛦ   konunkR   with n written before k or g (yf.nasal-velar-stop-written), with oral o written as the fourth rune (yf.o-ass)

Basis: Old Norse in Younger Futhark, long-branch (inscriptions): This rendering writes normalised Old Norse in the 16-rune long-branch Younger Futhark using Viking Age spelling habits attested in Rundata (srd2014.zip). Pairing non.younger-futhark.long-branch, profiles 1.0.0.
```

Example output for `wurda --pairing non.younger-futhark.staveless write steinn --no-trace`:

```txt
ᛌᛐᛆᛁᚿ   stain   reconstructed, no inscriptions checked yet
Warning: Staveless runes have no separate Unicode code points (L2/24-129). Install BabelStone Runic Staveless (OFL 1.1, which maps m to U+16D8 and R to U+16E6) or another compatible staveless font to display staveless shapes.

Alternative
  ᛌᛐᛁᚿ   stin   with ei written as i (yf.ei-i)

Basis: Old Norse in Younger Futhark, staveless (Hälsinge runes) (inscriptions): This rendering writes normalised Old Norse in staveless (Hälsinge) runes using Viking Age spelling habits attested in Rundata (srd2014.zip). Pairing non.younger-futhark.staveless, profiles 1.0.0.
```

### `wurda read`

Transliterate runes and rank candidate readings using the loaded lexicon's rune-key index. Pass `--pairing none` for packless transliteration-only mode, or pass `--lang non` / `--pairing non.*` to read Old Norse runes without an Old Norse dictionary installed.

```sh
wurda --pack fixture.wpk read ᚺᛁᛚᛞᛁᛉ
wurda --pairing none read ᚺᛁᛚᛞᛁᛉ
wurda --lang non read ᚴᚢᚾᚢᚴᛦ --max 5
```

Example output for `wurda --lang non read ᚴᚢᚾᚢᚴᛦ --max 5` (no Old Norse dictionary installed):

```txt
kunukR
Warning: No Old Norse words are installed; showing transliteration and unverified expansions.
  *kunukʀ    -   -   unknown
  *gunukʀ    -   -   unknown
  *keynukʀ   -   -   unknown
  *konukʀ    -   -   unknown
  *kuneykʀ   -   -   unknown
  (candidates truncated)
```

Example output:

```txt
hildiz
  *hildiz   gem-pro/hildiz-1   nominative singular                                     rune key
  *hildīz   gem-pro/hildiz-1   nominative plural, vocative plural, genitive singular   rune key
  (18 unverified expansions hidden; pass --all to show)
```

Options: `--max <N>` (`0..=50`), `--all`. Inscription-reading candidates stay `attested`, lemma candidates follow the spelling rule, and form or unknown candidates are labelled `reconstructed`.

### `wurda translit`

Perform direct script-level transliteration (runes to Latin by default, or Latin to runes with `--reverse`). Works packless.

```sh
wurda translit ᚺᛁᛚᛞᛁᛉ
wurda translit hildiz --reverse
```

Example output for `wurda translit ᚺᛁᛚᛞᛁᛉ`:

```txt
hildiz
```

### `wurda scripts`

List available historical scripts with letter counts, Unicode ranges, rule-pack version, and row orders. Works packless.

```sh
wurda scripts
```

Example output:

```txt
elder-futhark                 Elder Futhark                                 24 letters (U+16A0..U+16DF)     rule pack 2026.12.13; rows: kylver, standard
gothic                        Gothic alphabet                               27 letters (U+10330..U+1034A)   rule pack 2026.12.13; rows: standard
medieval-runes                Medieval runes                                29 letters (U+16A0..U+16E6)     rule pack 2026.12.13; rows: standard
younger-futhark.long-branch   Younger Futhark, long-branch                  16 letters (U+16A0..U+16E6)     rule pack 2026.12.13; rows: standard
younger-futhark.short-twig    Younger Futhark, short-twig                   16 letters (U+16A0..U+16E7)     rule pack 2026.12.13; rows: standard
younger-futhark.staveless     Younger Futhark, staveless (Hälsinge runes)   16 letters (U+16A0..U+16E6)     rule pack 2026.12.13; rows: standard
anglo-frisian-futhorc         Anglo-Saxon futhorc                           31 letters (U+16A0..U+16E4)     rule pack 2026.12.13; rows: standard, thames
```

### `wurda bindrunes`

List bindrune combinations counted from Samnordisk runtextdatabas (Rundata, Uppsala University, ODbL 1.0) for a historical script. Works packless. Returns an empty list for known scripts without bindrune data (such as `younger-futhark.staveless`, `anglo-frisian-futhorc`, or `gothic`).

```sh
wurda bindrunes elder-futhark
```

Example output:

```txt
Bindrunes (elder-futhark)
  ᛖ‍ᛚ     el     11 finds   drawn
  ᚺ‍ᚨ     ha     9 finds    drawn
  ᚨ‍ᛉ     az     6 finds    drawn
  ᚨ‍ᛚ     al     4 finds    no shape yet
  ᛖ‍ᚲ     ek     4 finds    drawn
  ᚨ‍ᚨ     aa     2 finds    no shape yet
  ᛖ‍ᚨ     ea     2 finds    drawn
  ᛖ‍ᛖ     ee     2 finds    no shape yet
  ᛖ‍ᚱ     er     2 finds    drawn
  ᚷ‍ᚨ     ga     2 finds    no shape yet
  ᚺ‍ᛖ     he     2 finds    drawn
  ᚲ‍ᚨ     ka     2 finds    no shape yet
  ᚾ‍ᚨ     na     2 finds    no shape yet
  ᚨ‍ᚺ‍ᚨ    aha    1 finds    no shape yet
  ᚨ‍ᚾ     an     1 finds    no shape yet
  ᛞ‍ᚨ     da     1 finds    no shape yet
  ᛞ‍ᚦ     dþ     1 finds    no shape yet
  ᛖ‍ᚺ     eh     1 finds    no shape yet
  ᛖ‍ᚲ‍ᛖ‍ᚱ   eker   1 finds    no shape yet
  ᛖ‍ᛗ     em     1 finds    no shape yet
  ᛖ‍ᚾ     en     1 finds    drawn
  ᚺ‍ᛞ     hd     1 finds    no shape yet
  ᚺ‍ᛚ     hl     1 finds    drawn
  ᚺ‍ᚾ     hn     1 finds    drawn
  ᚺ‍ᚱ     hr     1 finds    drawn
  ᛚ‍ᚦ     lþ     1 finds    no shape yet
  ᛏ‍ᚨ     ta     1 finds    no shape yet
  ᚹ‍ᚹ     ww     1 finds    no shape yet
  ᛉ‍ᚨ     za     1 finds    no shape yet
Source: Samnordisk runtextdatabas (Rundata), Uppsala University (ODbL 1.0).
```

### `wurda profiles`

List available phonology, orthography, transliteration profiles, and language-to-script pairings. Works packless.

```sh
wurda profiles
```

Example output:

```txt
Rule pack: 2026.12.13

Pairings
  gem-pro.elder-futhark             phon=gem-pro.wiktionary, orth=elder-futhark.early, translit=elder-futhark.standard                     dir=ltr, sep=none   basis=convention (basis.gem-pro.elder-futhark)
  got.elder-futhark                 phon=got.wiktionary, orth=elder-futhark.gothic, translit=elder-futhark.standard                        dir=ltr, sep=none   basis=convention (basis.got.elder-futhark)
  got.gothic                        phon=got.wiktionary, orth=gothic, translit=gothic.standard                                             dir=ltr, sep=none   basis=inscriptions (basis.got.gothic)
  non.medieval-runes                phon=non.wiktionary, orth=medieval-runes, translit=medieval-runes.standard                             dir=ltr, sep=none   basis=inscriptions (basis.non.medieval-runes)
  non.younger-futhark.long-branch   phon=non.wiktionary, orth=younger-futhark.long-branch, translit=younger-futhark.long-branch.standard   dir=ltr, sep=none   basis=inscriptions (basis.non.younger-futhark.long-branch)
  non.younger-futhark.short-twig    phon=non.wiktionary, orth=younger-futhark.short-twig, translit=younger-futhark.short-twig.standard     dir=ltr, sep=none   basis=inscriptions (basis.non.younger-futhark.short-twig)
  non.younger-futhark.staveless     phon=non.wiktionary, orth=younger-futhark.staveless, translit=younger-futhark.staveless.standard       dir=ltr, sep=none   basis=inscriptions (basis.non.younger-futhark.staveless)
  ang.futhorc                       phon=ang.wiktionary, orth=futhorc.old-english, translit=anglo-frisian-futhorc.standard                 dir=ltr, sep=none   basis=inscriptions (basis.ang.futhorc)
  ofs.anglo-frisian-futhorc         phon=ofs.wiktionary, orth=futhorc.old-frisian, translit=anglo-frisian-futhorc.standard                 dir=ltr, sep=none   basis=convention (basis.ofs.anglo-frisian-futhorc)

Phonology profiles
  ang.wiktionary       1.0.0   ang       wiktionary-ang, runes-find-data
  gem-pro.wiktionary   1.0.0   gem-pro   wiktionary-gem-pro
  got.wiktionary       1.0.0   got       wiktionary-got, braune-1883
  non.wiktionary       1.0.0   non       wiktionary-non, rundata
  ofs.wiktionary       1.0.0   ofs       wiktionary-ofs, richthofen-1840, runes-find-data

Orthography profiles
  elder-futhark.early           1.0.0   elder-futhark                 jhsl-2015-0004, rundata
  elder-futhark.gothic          1.0.0   elder-futhark                 runes-lido-2025
  futhorc.old-english           1.0.0   anglo-frisian-futhorc         runes-find-data, page-1984
  futhorc.old-frisian           1.0.0   anglo-frisian-futhorc         runes-find-data
  gothic                        1.0.0   gothic                        braune-1883, wikipedia-gothic-alphabet
  medieval-runes                1.0.0   medieval-runes                rundata, unicode-runic
  younger-futhark.long-branch   1.0.0   younger-futhark.long-branch   rundata, unicode-runic, unicode-l2-24-129
  younger-futhark.short-twig    1.0.0   younger-futhark.short-twig    rundata, unicode-runic, unicode-l2-24-129
  younger-futhark.staveless     1.0.0   younger-futhark.staveless     rundata, babelstone-staveless, unicode-l2-24-129

Transliteration profiles
  anglo-frisian-futhorc.standard         1.0.0   anglo-frisian-futhorc         -
  elder-futhark.standard                 1.0.0   elder-futhark                 -
  gothic.standard                        1.0.0   gothic                        -
  medieval-runes.standard                1.0.0   medieval-runes                -
  younger-futhark.long-branch.standard   1.0.0   younger-futhark.long-branch   -
  younger-futhark.short-twig.standard    1.0.0   younger-futhark.short-twig    -
  younger-futhark.staveless.standard     1.0.0   younger-futhark.staveless     -
```

### `wurda info`

Display SDK/engine crate versions, rule/table pack versions, loaded `.wpk` pack summaries, licences, and attribution. Works packless or with packs loaded.

```sh
wurda --pack fixture.wpk info
```

Example output:

```txt
wurda 0.17.0 (alphabet 0.6.0, morphology 0.6.0, lexicon 0.9.0)
Rule/table packs: alphabet rules 2026.12.13, morphology tables 2026.12.13
Packs
  2026.10.01-1   gem-pro   29 entries, 40 senses, 644 forms   CC BY-SA 4.0
Licences: CC BY-SA 4.0
Attribution: English Wiktionary contributors via kaikki.org (wiktextract; Tatu Ylonen, LREC 2022) and Wurda contributors, CC BY-SA 4.0
```

#### Example output with inscriptions pack (signed packs 2026.10.01-2 and 2026.12.20-1)

Output of `wurda info` with both signed packs loaded:

```txt
wurda 0.17.0 (alphabet 0.6.0, morphology 0.6.0, lexicon 0.9.0)
Rule/table packs: alphabet rules 2026.12.13, morphology tables 2026.12.13
Packs
  2026.10.01-2   gem-pro   5764 entries, 7790 senses, 178431 forms   CC BY-SA 4.0
Inscriptions pack
  2026.12.20-1  278 inscriptions, 887 tokens, 163 direct, 19 compound, 75 attested entries  ODbL-1.0 AND DbCL-1.0
Licences: CC BY-SA 4.0; ODbL-1.0 AND DbCL-1.0
Attribution: English Wiktionary contributors via kaikki.org (wiktextract; Tatu Ylonen, LREC 2022) and Wurda contributors, CC BY-SA 4.0; Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

### `wurda data install`

Verify a `.wpk` pack's bytes and section hashes (and `.minisig` if present) and atomically install it into `--data` / `WURDA_DATA` / platform data directory, replacing any older pack of the same kind and language.

```sh
wurda --data /tmp/wurda-data data install dist/wurda-lexicon-gem-pro-2026.10.01-1.wpk
```

Supports lexicon (`WURDAPK\0`), inscriptions (`WURDAIP\0`), rune-lore (`WURDARL\0`), and pronunciation JSON files (`pronunciation-<lang>.json`, `pronunciation-hints-<lang>.json`). When a `.minisig` file sits next to the file, it is verified against the embedded `BUILTIN_RELEASE_PUBKEY` (rejecting invalid signatures with exit `6`). Unsigned files install with a stderr warning.

### `wurda pronounce`

Pronounce a word, inflected form, or line into reconstructed phonetic spelling (IPA) for `gem-pro`, `non`, `got`, `ang`, or `ofs`. Works without any lexicon pack; checks installed `pronunciation-<lang>.json` (Wiktionary) first and falls back to cited rules from `wurda-pronounce`.

```sh
wurda pronounce ulfr --lang non
# ulfr   /ˈulvr̩/   reconstructed, by rule: f between voiced sounds is v; r after a consonant is a syllable

wurda pronounce "Deyr fé, deyja frændr" --lang non --json
```

All outputs are labelled `reconstructed`. No specialist has checked them. When spelling does not decide a sound, `wurda pronounce` returns no answer and the reason (exit `3`). Pass `--no-trace` to omit per-rule notes in human output.

### `wurda speak`

Speak text or phonetic spelling offline in 16 kHz mono 16-bit PCM (requires `--features speak` and the installed voice pack).

```sh
wurda speak ulfr --lang non
# ulfr   /ˈulvr̩/   reconstructed, computer voice

wurda speak "Deyr fé, deyja frændr" --lang non --out line.wav
wurda speak "wˈulɸɑz" --ipa --out wolf.wav
wurda speak ulfr --lang non --no-cache
```

Prints one short line (`text   /ipa/   reconstructed, computer voice`), or `Wrote ...` with `--out`, and nothing with `-q`. The full synthetic-voice notice prints at install time and stays in `wurda speak --help`, `--json` output, and the voice pack files. Finished sounds are cached in the system cache folder (`wurda/speak`, capped at 50 MB, override with `WURDA_CACHE`). Use `wurda data clear-voice-cache` to empty it.

If any word has no answer from `wurda pronounce`, `wurda speak` names it and speaks nothing (exit `3`). If the voice pack is missing, it never downloads automatically: it prints the pack size (about 834 MB FP32), expected path, and the install command. Speech is computer-generated using Kokoro 82M (`em_alex`), WavLM (6 layers), and Thorsten-Voice 2022.10 kNN-VC; Thorsten Müller has not endorsed it.

### `wurda data install-voice`

Verify and install a voice pack into `<data_dir>/voice/free-man-2` (or `--dest DIR`).

```sh
wurda data install-voice --manifest https://github.com/wurdanet/wurda-voice/releases/download/voice-free-man-2-2026.12.3/manifest.json
wurda data install-voice --from-dir /path/to/pack
```

Verifies the minisign signature on `manifest.json` (embedded release key, or `--pubkey FILE` for test keys; local unsigned installs require `--allow-unsigned`), requires `https://` for remote URLs, checks `Content-Range` when resuming `.part` files, checks file sizes and SHA-256 hashes of every file, prints the full synthetic-voice notice, writes a `<pack>.verified.json` record next to the pack, locks against concurrent installs, and performs a staged directory swap (two renames with rollback on failure). See [Pronunciation and Speech](voice.md) for limits and licences.

### `wurda data verify-voice`

Always runs a full signature, size, and SHA-256 check on the installed voice pack (or `--voice-dir DIR`) and refreshes its `<pack>.verified.json` record.

```sh
wurda data verify-voice
```

### `wurda data clear-voice-cache`

Removes saved spoken audio files from the system cache folder (`wurda/speak`).

```sh
wurda data clear-voice-cache
```

---

## Authoring and Release Commands (`--features authoring`)

### `wurda data extract`

Filter a raw wiktextract `.jsonl.gz` dump into a deterministic `.jsonl.zst` language extract and print both `extract_sha256` and `extract_content_sha256` for `config/build.toml`.

```sh
wurda data extract --dump raw-wiktextract.jsonl.gz --lang gem-pro --out gem-pro-2026-10-01.jsonl.zst
```

### `wurda build lexicon`

Build `.wpk`, `.sqlite`, `.sqlite.zst`, `.jsonl`, `.jsonl.zst`, `manifest.json`, `report.json`, `report.md`, `SHA256SUMS`, and (on `--release`) `<out>/ids/<lang>.tsv` from a data repository without mutating the input repository.

```sh
wurda build lexicon --config repo/config/build.toml --preview --data-version 2026.10.01-1 --build-date 2026-10-30 --out dist
wurda build lexicon --config repo/config/build.toml --release --prev-pack prev/gem-pro.wpk --out dist
```

Fails with exit `5` (`build_failed`) if `--release` encounters unreviewed curated changes or unexplained blocking errors, and exits `6` (`pack_hash`) if the extract SHA-256 disagrees with `build.toml`.

### `wurda build inscriptions`

Validate an inscriptions corpus repository against its Draft 2020-12 JSON Schema, check `reviewers.yaml` for any `reviewed` links, verify every linked entry ID against the given lexicon `.wpk` pack, check transliteration tokens against Alphabet's Elder Futhark profile (reporting lacunae without failing), strip `proposed` links, and write a deterministic `WURDAIP\0` inscriptions pack alongside `manifest.json` (when `--data-version` uses `YYYY.MM.DD-N`), `report.json`, `report.md`, and `SHA256SUMS`.

```sh
wurda build inscriptions --corpus inscriptions-repo --lexicon fixture.wpk --out dist-inscriptions --data-version 2026.12.19-1
```

Fails with exit `5` (`build_failed`) if any inscription fails schema validation, references an unknown or retired lexicon entry ID, cites an unknown reviewer, or contains a clean token whose raw or normalised transliteration fails strict Elder Futhark conversion. Tokens marked with lacuna, uncertainty, Latin-script, or non-lexical markers are reported in `report.json` and `report.md` without failing the build.

### `wurda rune`

Look up a rune across alphabets with its names, forms, transliteration, sounds, meaning (if the rune-lore pack is installed), matching poem stanzas, kennings, inscription references, and cross-alphabet links.

```sh
wurda --pack rune-lore.wpk rune ᚠ
```

### `wurda poem`

List all rune poems in the installed rune-lore pack, or display one poem in full with edition text, translations, notes, variants, and sources.

```sh
wurda --pack rune-lore.wpk poem
```

### `wurda kennings`

Look up kennings (and optionally descriptions with `--all`) for a rune in the installed rune-lore pack.

```sh
wurda --pack rune-lore.wpk kennings fé
```

### `wurda build rune-lore`

Validate a rune-lore corpus repository against `wurda-alphabet` and supplied lexicon packs, verify third-party translation credits, and write a deterministic `WURDARL\0` pack alongside `manifest.json` and `SHA256SUMS`.

```sh
wurda build rune-lore --corpus rune-lore-repo --lexicon non-fixture.wpk --out dist-rune-lore --data-version 2026.12.27-1
```

### `wurda validate`

Validate Alphabet rule files (`rules`), Morphology paradigm tables (`tables`), curated YAML and cross-references (`curated`), build configuration and ID maps (`config`), or `all` in a single run.

```sh
wurda validate config repo
wurda validate all repo
```

Exits `5` (`validation_failed`) on schema or cross-reference errors.

### `wurda diff`

Compare two `.wpk` packs across full unbounded entry and descendant trees and print a Markdown or JSON diff report.

```sh
wurda diff old/gem-pro.wpk new/gem-pro.wpk --format md
wurda diff old/gem-pro.wpk new/gem-pro.wpk --format json
```

### `wurda sign`

Sign artifacts (`<FILE>.minisig`) using an encrypted Ed25519 minisign secret key.

```sh
wurda sign dist/wurda-lexicon-gem-pro-2026.10.01-1.wpk dist/manifest.json --key /path/to/release.key
```

Guards: refuses before opening `--key` when `CI` is set, when `--key` lies inside any git repository (including worktrees, bare repos, `../` escapes, and symlinks), or when `--key` matches any target `<FILE>` or `<FILE>.minisig` destination (`exit 6`). Prompts for the key passphrase interactively without echoing. See [Release Signing](https://github.com/wurdanet/wurda/blob/main/docs/signing.md) for offline release key procedures.

### `wurda verify`

Verify `<FILE>.minisig`, `.wpk` section SHA-256 hashes, and `manifest.json` payloads (plus present sibling packs).

```sh
wurda verify dist/manifest.json --pubkey /path/to/release.pub --require-packs
wurda verify --unsigned dist/wurda-lexicon-gem-pro-2026.10.01-1.wpk
```

Options: `--pubkey <FILE>`, `--unsigned` (pre-sign hash and schema check without `.minisig`), `--require-packs` (exit `6` if any manifest pack is absent on disk). Without `--pubkey` and `--unsigned`, verification uses the embedded `BUILTIN_RELEASE_PUBKEY` (Key ID `92C302CDDA0F3753`).

### `wurda vectors generate`

Execute conformance vector cases files (`alphabet`, `morphology`, `sdk`, `cli`) deterministically and write complete pretty-printed JSON suites (`vector_format: 1`).

```sh
wurda --pack fixture.wpk vectors generate tests/vectors/cases --out tests/vectors
```

### `wurda vectors check`

Re-run stored vector suites and compare serialized output byte-for-byte against disk, verifying case alignment against `--cases` (defaulting to `<DIR>/cases`). Exits `5` (`validation_failed`) on any drift or missing/mismatched cases.

```sh
wurda --pack fixture.wpk vectors check tests/vectors
wurda --pack fixture.wpk vectors check tests/vectors --cases tests/vectors/cases
```

---

## Old Norse (`--lang non`)

Pass `--lang non` to `search`, `entry`, `forms`, `analyse`, `write`, `read`, `alliterate`, `rhyme`, `metre`, `compare`, and `attests`. Without `--lang`, Proto-Germanic remains the default. When a word is missing in the requested language but exists in another loaded pack, the CLI prints one line suggesting `--lang <other>`. The `name` command is Proto-Germanic only and says so for `--lang non`.

Examples below are real output from the release `old-norse` build with the Old Norse preview pack (`2026.12.24-1`) and the released Proto-Germanic pack (`2026.10.01-3`).

### Bidirectional links between `non/ulfr-1` and `gem-pro/wulfaz-1`

```txt
ulfr (non/ulfr-1)  noun, masculine, a-stem  attested (English Wiktionary)
Runes: ᚢᛚᚠᛦ (ulfR)  reconstructed
1. wolf
Links: gmq-pro: *ᚹᚢᛚᚠᚨᛉ, gem-pro: *wulfaz (gem-pro/wulfaz-1), ine-pro: *wĺ̥kʷos, osx: wulf, ofs: wolf, ang: ƿulf, goh: wolf, got: 𐍅𐌿𐌻𐍆𐍃
```

```txt
*wulfaz (gem-pro/wulfaz-1)  noun, masculine, a-stem  reconstructed, no inscriptions checked yet
Runes: ᚹᚢᛚᚠᚨᛉ (wulfaz)  reconstructed
1. wolf
Linked entries: non: Ulfarr (non/ulfarr-1, "a male given name"), non: ulfr (non/ulfr-1, "wolf")
```

### English search order and spelling variants

For Old Norse (`--lang non`) and companion packs linked through `related_language` (such as Old Gutnish), English gloss search ranks hits in five steps:

1. Exact meaning at the start of the first sense or first Zoega sense.
2. Exact meaning in one of the next few meanings.
3. Exact meaning later in the entry, or a short meaning containing the query (as a contiguous phrase for multi-word queries).
4. Other English text outside brackets and Zoega Norse example clauses.
5. Matches found only inside brackets or Zoega Norse examples.

Text in brackets, trailing full stops, and leading `to`, `a`, `an`, and `the` are ignored when comparing meanings. Inside one step, Old Norse comes before Old Gutnish, entries in both Wiktionary and Zoega come before single-dictionary entries, non-poetic entries come before poetic, alternative, or reconstructed senses, and larger entries come higher. Other languages can opt into this order by adding their code to `RANKED_GLOSS_LANGUAGES` in `wurda-lexicon/src/search.rs`. Proto-Germanic results and scores stay unchanged.

Headword and form lookups for Old Norse also expand query-time spelling variants without changing `fold_term` (so released packs keep working):

- `œ`, `ø` (including `ǿ`), and `oe` match each other. `ö` stays folded to `o` to match `ǫ`.
- `ft` and `pt` match each other (for example `loft` finds `lopt`, `gift` finds `gipt`, `skrift` finds `skript`, and `kraft` finds `kraptr`).
- Initial `ó-` and `ú-` swap for the negative prefix when the folded query has at least 4 characters and starts with accented `ó` or `ú`, checked against the target initial character (for example `ólíkr` finds `úlíkr`, and `óbyggð` finds `úbygð` with typo tolerance).

Exact headword matches stay first (so `oft` and `óvinr` remain first for their own spelling), followed by variant headword matches (`headword_variant`), then typo matches.

Examples from the released Old Norse (`non-2026.12.25-4`) and Old Gutnish (`gmq-ogt-2026.12.25-4`) packs:

`wurda --lang non search king --limit 5` (with both packs open):

```txt
konungr    non/konungr-1       noun, masculine, a-stem      a king                          attested
gramr      non/gramr-2         noun, masculine, i1-stem     king, warrior                   attested
dǫglingr   non/doglingr-1      noun, masculine              king, descendent of King Dag.   attested
cunungr    gmq-ogt/cunungr-1   noun, masculine              king                            attested (Old Gutnish)
dróttinn   non/drottinn-1      noun, masculine, a-nn-stem   a king, chief, heathen priest   attested
```

`wurda --lang non search die --limit 3`:

```txt
deyja     non/deyja-1     verb, st                     to die                             attested
svelta    non/svelta-1    verb, st                     to die (nema þú Sigurð s. látir)   attested
verpill   non/verpill-1   noun, masculine, a-ll-stem   die (game piece)                   attested
```

`wurda --lang non search dœmi --no-typos --limit 3`:

```txt
dǿmi     non/doemi-1     noun, neuter, ja-stem        proof, reason                  attested
dœma     non/doema-1     verb, weak class 1.long      alternative spelling of dǿma   attested
dœming   non/doeming-2   noun, feminine, o-ing-stem   judgement.                     attested
```

`wurda --lang non search óbyggð --limit 3`:

```txt
úbygð   non/ubygd-1   noun, feminine   unpeopled tract, wilderness.   attested
```

### Attached article and `-sk` verb tables (within 80 columns)

```txt
sverð, noun, neuter, a-stem (non/sverd-1)

            Sg ind.  Sg def.    Pl ind.  Pl def.
Nominative  sverð    sverðit    sverð    sverðin
Accusative  sverð    sverðit    sverð    sverðin
Genitive    sverðs   sverðsins  sverða   sverðanna
Dative      sverði   sverðinu   sverðum  sverðunum
```

Zoega-only entries generate their tables on demand (`lurkr`), while entries without a safe class report why no table is shown (`stubbr`):

```txt
lurkr, noun, masculine, a-stem (non/lurkr-1)

            Sg ind.  Sg def.   Pl ind.  Pl def.
Nominative  lurkr    lurkrinn  lurkar   lurkarnir
Accusative  lurk     lurkinn   lurka    lurkana
Genitive    lurks    lurksins  lurka    lurkanna
Dative      lurki    lurkinum  lurkum   lurkunum
```

```txt
stubbr, noun, masculine (non/stubbr-1)
No inflection table: no safe inflection class identified
```

### Words from Gotland (Old Gutnish)

The Old Gutnish pack is optional. When it is loaded beside the Old Norse one, an Old Norse word that also stands in Gotland's medieval law (*Guta lag*) or saga (*Guta saga*) shows it, with page and line of Hugo Pipping's edition. Without a Gotland source there is no such line. The examples are real output of a release build with the preview pack `2026.12.25-4`.

`wurda --lang non entry non/eyra-1`:

```txt
eyra (non/eyra-1)  noun, neuter, an-stem  attested (English Wiktionary, Zoega (1910))
Runes: ᛅᚢᚱᛅ (aura)  reconstructed
1. ear
2. ear (eyrum hlýðir gestr, en augum skoðar); setja hnefa við e. e-m, to give one a box on the ear; leiða e-n af eyrum, to get rid of one; koma e-m til eyrna, to come to one’s ears, of news; hafa nef í e. e-m, to put the nose in one’s ear, to whisper to one, of a tell-tale.
On Gotland (Old Gutnish):
  oyra (gmq-ogt/oyra-1)  ear (in the edition: öra)  attested
    Guta lag: oyra  23:27, 26:7, 26:9, 26:11
Etymology: From the voiced Verner alternant of Proto-Germanic *ausô, from Proto-Indo-European *h₂ows- (“ear”). Compare Old Dutch, Old High German, and Old Saxon ōra, Old English ēare, Old Frisian āre, Gothic 𐌰𐌿𐍃𐍉 (ausō).
Links: gem-pro: *ausô (gem-pro/auso-1), ine-pro: *h₂ows-, odt: -, goh: -, osx: ōra, ang: ēare, ofs: āre, got: 𐌰𐌿𐍃𐍉
Descendants: is: eyra, fo: oyra, nn: øyra, nn: øyre, nn: øra, nn: øre, gmq-jmk: ǿre, ovd: ära, gmq-osw: ø̄ra, gmq-oda: ø̄ræ, gmq-ogt: oyra
Sources: Wiktionary: eyra (https://en.wiktionary.org/wiki/eyra, dump 2026-10-01); zoega-1910, 1910 (imported)
```

The meaning is always that of the Gutnish word, which can differ from its Old Norse relative. `search` and `analyse` list Old Norse hits first and name the language of the others. `wurda --lang non search lamb --limit 3`:

```txt
lamb     non/lamb-1       noun, neuter, a-stem   a lamb           attested
lamb     gmq-ogt/lamb-1   noun, neuter           sheep            attested (Old Gutnish)
lambær   non/lambaer-1    noun, feminine         ewe with lamb.   attested
```

A word known only from Gotland has its own entry. `wurda --lang non entry kexi`:

```txt
kexi (gmq-ogt/kexi-1)  noun, neuter  attested (Pipping (1905-1907))
Runes: ᚴᛁᚴᛋᛁ (kiksi)  reconstructed
1. boathook (in the edition: båtshake)
Guta lag:
  kexi, accusative singular: 56:2
Places are page and line of Hugo Pipping, Guta lag och Guta saga jämte ordbok (Copenhagen, 1905-1907).
Sources: pipping-1905, p. 43 (imported)
```

Many of Gotland's own words are carved in stone, on Viking Age stones and on medieval grave slabs and church walls. With the inscriptions packs for the Viking Age and for medieval Gotland loaded, a word shows how it was carved on the island, apart from all other inscriptions. From `wurda --lang non entry faðir`:

```txt
On Gotland (Old Gutnish):
  faþir (gmq-ogt/fathir-1)  father (in the edition: fader)  attested
    Guta lag: faþir, faþurs, faþur, feþr, feþir  15:17, 18:5, 25:9, 29:7, 29:22, 30:3 and 19 more
    Guta lag, codex B: fadur  30 note 8, 44 note 4
  Carved on: 23 inscriptions (Viking Age: 8, Middle Ages: 15) (G 102, G 109, G 11, G 113, G 14) [Count of linked inscriptions in the loaded corpus.]
  Carved spellings: faþur (17), fadur (2), faður (1), faþir (1), faþr (1), fiþir (1)
```

A Gutnish entry shows the same carvings. Medieval inscriptions are drawn in medieval runes from their transliteration. `wurda inscription "G 102"`:

```txt
G 102 (G 102 M)  [L 1766]
Object: grave slab, light reddish-grey limestone
Find place: Lye kyrka, Lye sn, Garda ting, Gotland, Sweden
Location: I korgolvet.
Dating: Medieval period, 1400s
Transliteration: : botolfr : megensa^rfa : li(t) : giara : stain : [hissan : o^k : leggþi : yfir] : petar : fadur : sen^a :
Runes: ᛒᚮᛏᚮᛚᚠᚱ ᛘᛂᚵᛂᚿᛋᛆᚱᚠᛆ ᛚᛁ(ᛏ) ᚵᛁᛆᚱᛆ ᛋᛏᛆᛁᚿ [ᚼᛁᛋᛋᛆᚿ ᚮᚴ ᛚᛂᚵᚵᚦᛁ ᚤᚠᛁᚱ] ᛔᛂᛏᛆᚱ ᚠᛆᛑᚢᚱ ᛋᛂᚿᛆ
Note: Rendered from the transliteration in medieval runes (standard Danish/Swedish medieval convention); this is not a drawing of the inscription (the source does not name a rune variant). Parentheses () mark uncertain runes and brackets [] mark restored readings.
Normalisation (National Old Nordic): "BotulfR "Mæginsarfa/"Megensarve let gæra stæin þessan ok lagði yfiR "Petar, faður sinn.
Normalisation (Old West Norse): "Bótulfr "Meginsarfa/"Megensarve lét gera stein þenna ok lagði yfir "Pétar, fôður sinn.
Translation (English): Bótulfr Meginsarfr/Megensarve had this stone made and laid over Pétar, his father.
Linked tokens
  li(t) -> non/lata-1 (direct, translated_word_list)
  giara -> non/gera-1 (direct, translated_word_list)
  stain -> non/steinn-1 (direct, translated_word_list)
  [hissan -> non/thessi-1 (direct, translated_word_list)
  o^k -> non/ok-2 (direct, translated_word_list)
  leggþi -> non/leggja-1 (direct, translated_word_list)
  yfir] -> non/yfir-1 (direct, translated_word_list)
  fadur -> non/fadir-1 (direct, translated_word_list)
  sen^a -> non/sinn-4 (direct, translated_word_list)
Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

Runes of Gutnish headwords follow the Old Norse rules. They are attested when an inscription from Gotland carries the word in the same spelling, and reconstructed otherwise. In medieval runes, *s* and *y* have the runes of Gotland's own medieval inscriptions (ᛋ and ᚤ), not the ones that were usual in Norway. `wurda --lang non write gmq-ogt/stain-1 --pairing non.medieval-runes`:

```txt
ᛋᛏᛆᛁᚿ (gmq-ogt/stain-1)   stain   attested

Trace
  s t a i n   sounds from stain
  ᛋ ᛏ ᛆ ᛁ ᚿ   letters
```

When a word has a sound without a sourced rule, the CLI says so. `wurda --lang non write gmq-ogt/oyra-1`:

```txt
error: no sourced rule writes all sounds of 'oyra' in runes
```

### `write` by entry ID and `read`

```txt
ᚴᚢᚾᚢᚴᛦ (non/konungr-1)   kunukR   reconstructed, no inscriptions checked yet

Variants
  Younger Futhark, long-branch                  ᚴᚢᚾᚢᚴᛦ   kunukR
  Younger Futhark, short-twig                   ᚴᚢᚿᚢᚴᛧ   kunukR
  Younger Futhark, staveless (Hälsinge runes)   ᚴᚢᚿᚢᚴᛦ   kunukR
```

```txt
kunukR
  konungr   non/konungr-1   nominative singular   rune key
```

### Viking Age inscriptions (`--lang non` with a Viking Age inscriptions pack)

When a Viking Age inscriptions pack (`WURDAIP\0` format 2.1, zstd-compressed) is loaded alongside the Old Norse lexicon pack, `entry`, `attests`, and `inscription` show Viking Age stone links separately from the dictionary-attested label.

Examples below are real output from the release `old-norse` build with all four packs open (`gem-pro 2026.10.01-3`, Proto-Norse `2026.12.20-1`, Old Norse preview `2026.12.24-1`, and Viking Age preview `2026.12.25-1`).

Output of `wurda entry steinn --lang non`:

```txt
steinn (non/steinn-1)  noun, masculine, a-nn-stem  attested (English Wiktionary, Zoega (1910))
Runes: ᛋᛏᛅᛁᚾ (stain)  attested
1. a stone, boulder, rock
2. a precious stone
3. a calculus, gravel
4. mineral blee, colour, paint
5. a stone building, cloister, cell (especially of an anchoret)
6. stone, boulder, rock (s. einn mikill)
7. precious stone (bitullinn var settr steinum)
8. calculus or stone in the bladder
9. paint (skip teint bæði hvítum steini ok rauðum)
10. stone building, cloister, cell; setjast (or ganga) í stein, to become a hermit.
Etymology: From Proto-Norse ᛊᛏᚨᛁᚾᚨᛉ (stainaʀ), from Proto-Germanic *stainaz (“stone”). Cognate with Old English stān, Old Frisian stēn, Old Saxon stēn, Old High German stein, Gothic 𐍃𐍄𐌰𐌹𐌽𐍃 (stains).
Ultimately from Pre-Germanic *stoyh₂nos, o-grade of Proto-Indo-European *steyh₂- (“to stiffen”).
Links: gmq-pro: ᛊᛏᚨᛁᚾᚨᛉ, gem-pro: *stainaz (gem-pro/stainaz-1), ang: stān, ofs: stēn, osx: stēn, goh: stein, got: 𐍃𐍄𐌰𐌹𐌽𐍃, ine-pro: *steyh₂-
Descendants: is: steinn, fo: steinur, nrn: stenn, nrn: sten, nn: stein, gmq-jmk: stein, ovd: stien, gmq-osw: stēn, gmq-oda: stēn, gmq-ogt: stain, enm: steinen, enm: steynen
Sources: Wiktionary: steinn (https://en.wiktionary.org/wiki/steinn, dump 2026-10-01); zoega-1910, 1910 (imported)
Carved on: 852 inscriptions (Bo Peterson1992, DR 1, DR 109, DR 110, DR 121) [Count of linked inscriptions in the loaded corpus.]
Carved spellings: stain (372), stin (309), sten (54), stein (45), stan (38), stn (12); computed: steinn ᛋᛏᛅᛁᚾ
Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

`wurda attests` supports deterministic filtering and pagination for high-frequency Old Norse words (`--country <ISO>`, `--region <NAME>`, `--period <viking-age|medieval>`, `--limit <N>`, `--offset <N>`). Each row separates carved spellings from the computed spelling from our rules. Output of `wurda attests steinn --lang non --country SE --limit 5`:

```txt
Showing 5 of 795 inscriptions (Count of linked inscriptions in the loaded corpus.); next offset 5
Carved spellings: stain (372), stin (309), sten (54), stein (45), stan (38), stn (12), sain (7), istain (4), sin (4), sti (4)
Computed spelling (non.younger-futhark.long-branch): steinn ᛋᛏᛅᛁᚾ
```

`wurda inscription` prints `Rune variant` only when the source explicitly names one (such as `Hs 14`, staveless). When the source does not name a variant (such as `DR 42`), runes are rendered from the transliteration in long-branch Younger Futhark and carry an explicit note stating that it is not a drawing of the stone:

```txt
DR 42 (DR 42)  [L 1538, DK SJy 11]
Object: runestone, granite
Find place: Jelling 2, Jelling sn, Tørrild hd, Nørrejylland, Denmark
Dating: Viking Age, Jelling
Transliteration: §A : haraltr : kunukR : baþ : kaurua ¶ kubl : þausi : aft : kurm faþur sin ¶ auk aft : þourui : muþur : sina : sa ¶ haraltr (:) ias : soR · uan · tanmaurk §B ala · auk · nuruiak §C (·) auk t(a)ni (k)(a)(r)(þ)(i) kristno
Runes: ᚼᛅᚱᛅᛚᛏᚱ ᚴᚢᚾᚢᚴᛦ ᛒᛅᚦ ᚴᛅᚢᚱᚢᛅ ᚴᚢᛒᛚ ᚦᛅᚢᛋᛁ ᛅᚠᛏ ᚴᚢᚱᛘ ᚠᛅᚦᚢᚱ ᛋᛁᚾ ᛅᚢᚴ ᛅᚠᛏ ᚦᚬᚢᚱᚢᛁ ᛘᚢᚦᚢᚱ ᛋᛁᚾᛅ ᛋᛅ ᚼᛅᚱᛅᛚᛏᚱ ᛁᛅᛋ ᛋᚬᛦ ᚢᛅᚾ ᛏᛅᚾᛘᛅᚢᚱᚴ ᛅᛚᛅ ᛅᚢᚴ ᚾᚢᚱᚢᛁᛅᚴ ᛅᚢᚴ ᛏᛅᚾᛁ ᚴᛅᚱᚦᛁ ᚴᚱᛁᛋᛏᚾᚬ
Note: Rendered from the transliteration in long-branch Younger Futhark; this is not a drawing of the stone (the source does not name a rune variant).
```

```txt
Hs 14 (Hs 14 $)  [L 1065]
Object: runestone
Find place: Malsta, Backa by, Rogsta sn, Norra Hälsinglands domsagas tingslag, Sweden
Location: Hälsinglands museum, Hudiksvall
Dating: Viking Age
Rune variant: staveless
```

## Gothic (`--lang got`)

Pass `--lang got` to `search`, `entry`, `forms`, `analyse`, `write`, `read`, `translit`, `compare`, and `scripts`. The commands `name`, `metre`, `alliterate`, and `rhyme` do not support Gothic and say so.

- **Input:** every command takes Gothic letters (`𐍅𐌿𐌻𐍆𐍃`), the Latin spelling with or without the length marks (`mēkeis`, `mekeis`), and `th` and `hw` for `þ` and `ƕ`. When a dictionary word has `t` and `h` side by side, such as *athaban*, both letters stay.
- **Script:** the Gothic alphabet is the default. Its letters need a font such as Noto Sans Gothic. The Elder Futhark spelling (`--pairing got.elder-futhark`) is a convention of Wurda, because only three runic finds are widely accepted as Gothic or East Germanic.
- **Labels:** a word is attested when Wiktionary does not mark it as reconstructed. A form in a table is reconstructed, unless the pack has verses of the Gothic Bible. The first published pack has none.
- **Verses:** with a pack that has them, a form in a table is attested when the Gothic Bible has its spelling. The first verse stands beside it. If the spelling fits several places in the table, the text does not show which one is meant. If other words are spelled the same, the form is not counted as attested. The comparison ignores vowel length and capitals, and leaves out words that the edition marks as restored, deleted, or unclear.

The examples below use a preview pack of Gothic with verses and the released Proto-Germanic pack.

```txt
hairus (got/hairus-1)  noun, masculine, u-stem  attested (English Wiktionary)
Gothic alphabet: 𐌷𐌰𐌹𐍂𐌿𐍃 (hairus)  attested
Elder Futhark: ᚺᚨᛁᚱᚢᛊ (hairus)  a convention of Wurda
In the Gothic Bible: hairus Luke 2:35 and 1 more
1. sword (weapon)
Etymology: From Proto-Germanic *heruz.
Links: gem-pro: *heruz (gem-pro/heruz-1)
```

```txt
hairus, noun, masculine, u-stem (got/hairus-1)

             Singular   Plural
Nominative   hairus     hairjus
Vocative     hairau     hairjus
Accusative   hairu      hairuns
Genitive     hairaus    hairiwē
Dative       hairau     hairum

In the Gothic Bible (W. Streitberg, Die gotische Bibel, 2nd ed., Heidelberg 1919)
  hairus   Luke 2:35 and 1 more       attested
  hairau   Romans 13:4                attested; fits several places in the table
  hairu    Matthew 10:34 and 4 more   attested
  hairum   Mark 14:43 and 1 more      attested
```

```txt
hairus   got/hairus-1   dative singular (Case=Dat|Number=Sing)     from the pack; Gothic Bible Romans 13:4
hairus   got/hairus-1   vocative singular (Case=Voc|Number=Sing)   from the pack; Gothic Bible Romans 13:4
```

```txt
𐍈𐌰𐍃   ƕas   reconstructed, no inscriptions checked yet
Warning: Needs a font with the Unicode Gothic block, such as Noto Sans Gothic.

Basis: Gothic in the Gothic alphabet: Gothic was written in this alphabet, which bishop Wulfila made in the 4th century for his Bible translation. Pairing got.gothic, profiles 1.0.0.
```

## Old English (`--lang ang`)

Pass `--lang ang` to `search`, `entry`, `forms`, `analyse`, `write`, `read`, `translit`, `alliterate`, `rhyme`, `metre`, and `compare`. The `name` command is Proto-Germanic only.

- **Input:** headwords have length marks (`ā`, `ǣ`) and dots for palatal `ċ` and `ġ`. You can leave both out. `ð` counts as `þ` and `ƿ` as `w`, because manuscripts and dictionaries mix them. Where a word is written in runes, `th` is read as `þ`.
- **Script:** the Anglo-Saxon futhorc (`ang.futhorc`), with the spelling of finds from the 7th to 11th century. The rune ᛠ is transliterated `êa`, and ᛝ is `ŋ`.
- **Sources:** Wiktionary and the dictionary of J. R. Clark Hall (1916) stand in one pack. `entry` names the source of each word and sense, and lists other spellings under "Also spelled".
- **Tables:** a table from Wiktionary is stored in the pack. For a word that only Clark Hall has, Wurda makes the table when the last part of the word or its ending gives the class. Otherwise the entry says why there is no table. In verb tables, `singular` and `plural` are rows without a person, because Old English has one form for all persons there.
- **Verse:** `metre` judges alliteration and rhythm in the Germanic long line. The five Norse metres are shown as modern use. The rules follow J. Schipper, *A History of English Versification* (1910).

The examples below use a preview pack of Old English and the released Proto-Germanic pack.

```txt
$ wurda --lang ang entry burhwita
burhwita (ang/burhwita-1)  noun, masculine, n-stem  attested (Clark Hall (1916))
Runes: ᛒᚢᚱᚻᚹᛁᛏᚪ (burhwita)  reconstructed
1. town councillor
Sources: clark-hall-1916, 1916 (imported)
```

```txt
$ wurda --lang ang forms cyning
cyning, noun, masculine, a-stem (ang/cyning-1)

             Singular   Plural
Nominative   cyning     cyningas
Accusative   cyning     cyningas
Genitive     cyninges   cyninga
Dative       cyninge    cyningum
```

Verb tables have the rows `singular` and `plural` where Old English uses one form for all persons, and the inflected infinitive (`helpenne`, `wurda --lang ang forms ang/helpan-1`) stands beside the infinitive.

```txt
$ wurda --lang ang read ᛒᚢᚱᚻᚹᛁᛏᚪᚾ
burhwitan
  *burhwitan   ang/burhwita-1   nominative plural, accusative singular, accusative plural, genitive singular, dative singular   known form
  (7 unverified expansions hidden; pass --all to show)
```

```txt
$ wurda --lang ang write cyning
ᚳᚣᚾᛁᛝ   cyniŋ   reconstructed, no inscriptions checked yet

Trace
  k y n i n g   sounds from cyning
  fuo.ng        n g -> ᛝ (ng is written with one rune (ing))
  fuo.k         k -> ᚳ (c is written with the cen rune, whether hard or soft)
  ᚳ ᚣ ᚾ ᛁ ᛝ     letters

Alternatives
  ᚳᚣᚾᛁᚾᚷ   cyning   with ng two (fuo.ng-two)
  ᛣᚣᚾᛁᛝ    kyniŋ    with k calc (fuo.k-calc)
  ᛣᚣᚾᛁᚾᚷ   kyning   with ng two (fuo.ng-two), with k calc (fuo.k-calc)

Basis: Old English in futhorc, based on inscriptions of the 7th to 11th century. Pairing ang.futhorc, profiles 1.0.0.
```

```txt
$ wurda --lang ang metre --metre germanic_long_line "gōdne gegyrwan / cwæð hē gūðcyning"
Source  composition
Language  ang
Germanic long line (germanic_long_line): Fits
  Note (verb_carries_stave): line 1: Verb 'gegyrwan' carries a stave on line 1.
  Note (verb_before_head_stave): line 2: Verb 'cwæð' stands before the head stave on line 2 (Schipper 1910, §35, pp. 50-54).
  Note (unstressed_word_clash): 'hē' was taken as normally unstressed; the dictionary also has a stressed word with this spelling, so mark it as stressed if you meant that word.
  L1 on-verse: gōdne gegyrwan [5 syll | staves: gōdne(g), gegyrwan(g)]
    - alliteration [pass] (staves_match): 2 stave(s) match head stave 'g'.
    - positions [pass] (positions_in_range): 5 syllables, expected 2-8.
  L2 off-verse: cwæð hē gūðcyning [5 syll | staves: gūðcyning(g head)]
    - alliteration [pass] (head_stave_matched): Head stave 'g' on 'gūðcyning' matches the preceding line.
    - positions [pass] (positions_in_range): 5 syllables, expected 2-8.
```

## Old Frisian (`--lang ofs`)

Pass `--lang ofs` to `search`, `entry`, `forms`, `analyse`, `write`, `read`, `translit`, and `compare`. The commands `name`, `metre`, `alliterate`, and `rhyme` do not support Old Frisian and say so.

- **Sources:** English Wiktionary and Richthofen's *Altfriesisches Wörterbuch* (1840) stand in one pack. Richthofen's meanings are German and are shown as `German: …`. "Also spelled" lists further spellings, which `search` finds too.
- **Words from a family tree:** a word that is only listed under its Proto-Germanic or Proto-West Germanic ancestor shows the meaning of that ancestor, and says so.
- **Tables:** only words with a table in English Wiktionary have one.
- **Script:** Old Frisian manuscripts are in Latin letters, so writing the words in the Anglo-Frisian futhorc is a convention of Wurda and is always marked so.

The examples below use the signed Old Frisian pack (`ofs-2026.12.26-1`) and the released Proto-Germanic pack.

```txt
$ wurda --lang ofs entry kening
kening (ofs/kening-1)  noun, masculine, a-stem  attested (English Wiktionary, Richthofen (1840))
Runes: ᚳᛖᚾᛁᛝ (ceniŋ)  reconstructed
1. king
2. German: könig
Also spelled: keneg, keneng, kenig, kinig, kining, konig, koning
Etymology: From Proto-West Germanic *kuning, from Proto-Germanic *kuningaz.
Links: gmw-pro: *kuning, gem-pro: *kuningaz (gem-pro/kuningaz-1)
Descendants: frr: köning, frr: kining, frr: Köning, stq: Kening, fy: kening
Sources: Wiktionary: kening (https://en.wiktionary.org/wiki/kening, dump 2026-10-01); Richthofen (1840), p. 870; Wiktionary: Reconstruction:Proto-West Germanic/kuning (https://en.wiktionary.org/wiki/Reconstruction:Proto-West_Germanic/kuning, dump 2026-10-01) (imported)
```

```txt
$ wurda --lang ofs search sword
swerd   ofs/swerd-1   noun, neuter   Proto-West Germanic *swerd “sword”                                                 attested
*bile   ofs/bile-1    noun           Proto-Germanic *bilją “a cutting implement; blade; axe; sword; spike; peg; nail”   reconstructed
word    ofs/word-1    noun, neuter   Proto-West Germanic *word “word”                                                   attested
swera   ofs/swera-1   verb, st       to swear                                                                           attested
swird   ofs/swird-1   noun           German: schwert (vgl. swerd)                                                       attested
```

```txt
$ wurda --lang ofs forms ofs/hus-1
hūs, noun, neuter, a-stem (ofs/hus-1)

             Singular   Plural
Nominative   hūs        hūs
Accusative   hūs        hūs
Genitive     hūses      hūsa
Dative       hūse       hūsum, hūsem
```

```txt
$ wurda --lang ofs write kening
ᚳᛖᚾᛁᛝ   ceniŋ   reconstructed, no inscriptions checked yet

Trace
  k e n i n g   sounds from kening
  ffu.ng        n g -> ᛝ (ng is written with one rune (ing))
  ᚳ ᛖ ᚾ ᛁ ᛝ     letters

Alternative
  ᚳᛖᚾᛁᚾᚷ   cening   with ng two (ffu.ng-two)

Basis: Old Frisian in the Anglo-Saxon futhorc: This rendering is a convention of Wurda. Pairing ofs.anglo-frisian-futhorc, profiles 1.0.0.
```
