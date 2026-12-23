# Wurda v0.5.0 Release Notes

Wurda `0.5.0` releases the verse metre checker across the SDK, CLI, and WebAssembly bindings, backed by `wurda-prosody 0.2.0` (`WURDAPP\0` format `2.0`, content version `2026.12.5`) from crates.io. All six metres are released on the same footing with no "Rules under review" tag or banner.

Other engine crates remain at `wurda-alphabet 0.1.0`, `wurda-morphology 0.2.0`, `wurda-lexicon 0.2.0`, and `wurda-lexicon-builder 0.2.0`. No git dependencies remain in any manifest or lockfile (`allow-git = []` in `deny.toml`). Signed data packs remain [`2026.10.01-2`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-2) (format `2.1`, `4,733,478 B`) and [`2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1) (both signed with key ID `92C302CDDA0F3753`). Both `wurda/wasm` (`wurda-wasm`) and `wurda/swift` (`wurda-ffi`) remain `publish = false` and unpublished on crates.io.

## What Changed

- **Verse metre checker (`Core::metre`, `Core::metres`, `wurda metre`, `bindings::metre`, `bindings::metres`, and `wurda-wasm`):** Checks normalised Proto-Germanic (`gem-pro`) and Old Norse (`non`) text, UTF-8 files (`--file PATH`), ordered word lists with optional entry IDs, and released inscription readings (`--inscription ID [--section LABEL]`) against six metres: `germanic_long_line`, `fornyrdislag`, `malahattr`, `ljodahattr`, `galdralag`, and `drottkvaett`.
- **All six metres released without review status:** Per the maintainer's decision on 23 December 2026, `MetreReviewStatus`, `review`, and `review_note` are removed from metre types, schemas, vectors, CLI output, and docs. Every rule keeps its cited scholarly source. Dictionary review status (`ReviewStatus` and `ReviewInfo`) is unchanged.
- **Cited small words stay unstressed:** In plain `gem-pro` text without an entry ID, accepted inscription link, or explicit stress mark, words in the cited list of normally unstressed words stay unstressed even when the dictionary also has a stressed homograph, emitting an `unstressed_word_clash` note.
- **Plain CLI wording:** Incomplete passing texts print `Fits so far (N of M lines)` or `Close so far (N of M lines)`. Verdicts print as `Fits`, `Close`, `Does not fit`, and `Cannot tell`. An allowed missing odd-line dróttkvætt half rhyme prints as `[allowed (missing)]` instead of `[pass]`. JSON values remain `fits`, `close`, `does_not_fit`, and `cannot_tell`.
- **WebAssembly exports:** `wurda-wasm` exports `metre` and `metres` without `wasm-opt`, staying under the `585,000 B` `gzip -9` gate (within the `600,000 B` ceiling).

## What the Checker Cannot Do

- For early runic and Proto-Germanic (`gem-pro`) texts, `germanic_long_line` judges **alliteration only**. Rhythm, syllable count, and syllable weight are not judged.
- Alliteration alone does not prove verse, because short texts can alliterate by chance. Measured chance control rates from `wurda-prosody` (`tests/chance.rs`, fixed-seed `SplitMix64`, no Rundata text):

| Metre | Language | Given line breaks (`fits`) | Chosen line breaks (`fits`) |
| --- | --- | --- | --- |
| `germanic_long_line` | `gem-pro` | 2+2 words: 17/100 (17%); 3+3 words: 23/100 (23%) | 0/240 (0%) |
| `germanic_long_line` | `non` | 2+2 words: 15/100 (15%); 3+3 words: 27/100 (27%) | 0/100 (0%) |
| `fornyrdislag` | `non` | 1/100 (1%) | 0/100 (0%) |
| `malahattr` | `non` | 0/100 (0%) | 0/100 (0%) |
| `ljodahattr` | `non` | 3/100 (3%) | 0/100 (0%) |
| `galdralag` | `non` | 0/100 (0%) | 1/100 (1%) |
| `drottkvaett` | `non` | 0/100 (0%) | 0/100 (0%) |

- The dróttkvætt rules come from the cited open and public-domain sources in `wurda-prosody/docs/verse.md` (Sievers 1893, Finnur Jónsson 1892, Frog 2023, O'Donoghue 2023, and Pettit 2023). Gade (1995) and Myrvoll (2016) were not consulted.
- Raw Younger Futhark, Sievers types (`A`-`E`), kenning well-formedness, and word-order rules are out of scope.

## Compatibility

- `cargo semver-checks check-release -p wurda --baseline-version 0.4.3 --release-type minor`: `208/208` checks passed (`71` skipped, `0` failed) for both default features and `--features cli`. Zero breaking changes from `0.4.3`.
- Nine-command `--json` parity check against `wurda 0.4.3` on signed packs `2026.10.01-2` and `2026.12.20-1` (`entry harjaz`, `forms harjaz`, `search sword`, `attests harjaz`, `inscription "DR 12"`, `alliterate harjaz`, `rhyme harjaz`, `compare harjaz wulfaz`, `name harja wulfaz`): byte-for-byte identical after normalizing only `"wurda": "0.4.3"` to `"0.5.0"`.
- Linked `wurda-wasm-probe.wasm`: `1,275,535 B` raw, `471,251 B` `gzip -9` (gate `< 500,000 B`).
- Linked `wurda_wasm_bg.wasm` (with `metre` and `metres` exported): `1,867,978 B` raw, `580,682 B` `gzip -9` (gate `< 585,000 B`, ceiling `600,000 B`).

## Example Output (`2026.10.01-2` and `2026.12.20-1`)

### Gallehus horn with line breaks

```txt
$ wurda metre --metre germanic_long_line "ek hlewagastiz holtijaz / horna tawido"
Source  composition
Language  gem-pro
Not found in lexicon: hlewagastiz, holtijaz, horna
Germanic long line (germanic_long_line): Fits
  Note (rhythm_not_judged): For early runic and Proto-Germanic texts, only alliteration is judged; rhythm and syllable weight were not judged (Marold 2011, p. 86). Alliteration alone does not prove verse, because short texts can alliterate by chance.
  Note (assumed_stressed): No part of speech given; assumed stressed: hlewagastiz, holtijaz, horna
  L1 on-verse: ek hlewagastiz holtijaz [8 raw / 7 res | staves: hlewagastiz(h), holtijaz(h)]
    - alliteration [pass] (staves_match): 2 stave(s) match head stave 'h'.
    - positions [unknown] (rhythm_not_judged): Rhythm and syllable weight are not judged for early runic and Proto-Germanic texts.
  L2 off-verse: horna tawido [5 raw / 4 res | staves: horna(h head)]
    - alliteration [pass] (head_stave_matched): Head stave 'h' on 'horna' matches the preceding line.
    - positions [unknown] (rhythm_not_judged): Rhythm and syllable weight are not judged for early runic and Proto-Germanic texts.
```

### Vǫluspá 3

```txt
$ wurda --lang non metre --metre fornyrdislag "Ár var alda / þar er Ymir bygði / vara sandr né sær / né svalar unnir / jǫrð fannsk æva / né upphiminn / gap var ginnunga / en gras hvergi"
Source  composition
Language  non
Fornyrðislag (fornyrdislag): Fits
  Note (assumed_stressed): No part of speech given; assumed stressed: Ár, alda, Ymir, bygði, sandr, sær, svalar, unnir, jǫrð, fannsk, æva, upphiminn, gap, ginnunga, gras, hvergi
  L1 on-verse: Ár var alda [4 syll | staves: Ár(vowel:a), alda(vowel:a)]
    - alliteration [pass] (staves_match): 2 stave(s) match head stave 'vowel:y'.
    - positions [pass] (positions_in_range): 4 syllables, expected 3-5.
  L2 off-verse: þar er Ymir bygði [6 raw / 5 res | staves: Ymir(vowel:y head)]
    - alliteration [pass] (head_stave_matched): Head stave 'vowel:y' on 'Ymir' matches the preceding line.
    - positions [pass] (positions_in_range): 6 raw syllables (5 after resolution/merging), expected 3-5.
  L3 on-verse: vara sandr né sær [5 syll | staves: sandr(s), sær(s)]
    - alliteration [pass] (staves_match): 2 stave(s) match head stave 's'.
    - positions [pass] (positions_in_range): 5 syllables, expected 3-5.
  L4 off-verse: né svalar unnir [5 raw / 4 res | staves: svalar(s head)]
    - alliteration [pass] (head_stave_matched): Head stave 's' on 'svalar' matches the preceding line.
    - positions [pass] (positions_in_range): 5 raw syllables (4 after resolution/merging), expected 3-5.
  L5 on-verse: jǫrð fannsk æva [4 syll | staves: jǫrð(vowel:o), æva(vowel:æ)]
    - alliteration [pass] (staves_match): 2 stave(s) match head stave 'vowel:u'.
    - positions [pass] (positions_in_range): 4 syllables, expected 3-5.
  L6 off-verse: né upphiminn [4 syll | staves: upphiminn(vowel:u head)]
    - alliteration [pass] (head_stave_matched): Head stave 'vowel:u' on 'upphiminn' matches the preceding line.
    - positions [pass] (positions_in_range): 4 syllables, expected 3-5.
  L7 on-verse: gap var ginnunga [5 syll | staves: gap(g), ginnunga(g)]
    - alliteration [pass] (staves_match): 2 stave(s) match head stave 'g'.
    - positions [pass] (positions_in_range): 5 syllables, expected 3-5.
  L8 off-verse: en gras hvergi [4 syll | staves: gras(g head)]
    - alliteration [pass] (head_stave_matched): Head stave 'g' on 'gras' matches the preceding line.
    - positions [pass] (positions_in_range): 4 syllables, expected 3-5.
```

### Hávamál 77

```txt
$ wurda --lang non metre --metre ljodahattr "Deyr fé / deyja frændr / deyr sjálfr it sama / ek veit einn / at aldri deyr / dómr um dauðan hvern"
Source  composition
Language  non
Ljóðaháttr (ljodahattr): Fits
  Note (assumed_stressed): No part of speech given; assumed stressed: Deyr, fé, deyja, frændr, deyr, sjálfr, sama, veit, einn, aldri, dómr, dauðan, hvern
  L1 on-verse: Deyr fé [2 syll | staves: Deyr(d)]
    - alliteration [pass] (staves_match): 1 stave(s) match head stave 'd'.
    - positions [pass] (positions_in_range): 2 syllables, expected 2-7.
  L2 off-verse: deyja frændr [3 syll | staves: deyja(d head)]
    - alliteration [pass] (head_stave_matched): Head stave 'd' on 'deyja' matches the preceding line.
    - positions [pass] (positions_in_range): 3 syllables, expected 2-7.
  L3 full-line: deyr sjálfr it sama [5 syll | staves: sjálfr(s), sama(s)]
    - alliteration [pass] (full_line_alliterates): 2 words alliterate within the full line.
    - positions [pass] (positions_in_range): 5 syllables, expected 3-8.
    - cadence [pass] (bugge_cadence_ok): Full-line ending satisfies Bugge's rule.
  L4 on-verse: ek veit einn [3 syll | staves: einn(vowel:e)]
    - alliteration [pass] (staves_match): 1 stave(s) match head stave 'vowel:a'.
    - positions [pass] (positions_in_range): 3 syllables, expected 2-7.
  L5 off-verse: at aldri deyr [4 syll | staves: aldri(vowel:a head)]
    - alliteration [pass] (head_stave_matched): Head stave 'vowel:a' on 'aldri' matches the preceding line.
    - positions [pass] (positions_in_range): 4 syllables, expected 2-7.
  L6 full-line: dómr um dauðan hvern [5 syll | staves: dómr(d), dauðan(d)]
    - alliteration [pass] (full_line_alliterates): 2 words alliterate within the full line.
    - positions [pass] (positions_in_range): 5 syllables, expected 3-8.
    - cadence [pass] (bugge_cadence_ok): Full-line ending satisfies Bugge's rule.
```

### Karlevi stanza

```txt
$ wurda --lang non metre --metre drottkvaett "Folginn liggr hinns fylgðu / flestr vissi þat mestar / dæðir dolga Þrúðar / draugr í þeimsi haugi / Munat reið-Viðurr ráða / rógstarkr í Danmörku / Endils jörmungrundar / ørgrandari landi"
Source  composition
Language  non
Dróttkvætt (drottkvaett): Fits
  Note (rhyme_vowel_equivalence): line 6: a and ǫ matched as full rhyme under early skaldic u-umlaut usage (Sievers 1893, §60 Anm. 3, pp. 93-94).
  Note (assumed_stressed): No part of speech given; assumed stressed: Folginn, liggr, fylgðu, flestr, vissi, mestar, dæðir, dolga, Þrúðar, draugr, haugi, reið-Viðurr, ráða, rógstarkr, Danmörku, Endils, jörmungrundar, ørgrandari, landi
  L1 on-verse: Folginn liggr hinns fylgðu [6 syll | staves: Folginn(f), fylgðu(f) | rhymes: olg:ylgð (half)]
    - alliteration [pass] (staves_match): 2 stave(s) match head stave 'f'.
    - positions [pass] (positions_in_range): 6 syllables, expected 6-6.
    - cadence [pass] (trochaic_cadence): Line ends with a stressed-unstressed cadence.
    - rhyme [pass] (skothending_found): Half rhyme 'olg' : 'ylgð'.
  L2 off-verse: flestr vissi þat mestar [6 syll | staves: flestr(f head) | rhymes: estr:est (full)]
    - alliteration [pass] (head_stave_matched): Head stave 'f' on 'flestr' matches the preceding line.
    - positions [pass] (positions_in_range): 6 syllables, expected 6-6.
    - cadence [pass] (trochaic_cadence): Line ends with a stressed-unstressed cadence.
    - rhyme [pass] (adalhending_found): Full rhyme 'estr' : 'est'.
  L3 on-verse: dæðir dolga Þrúðar [6 syll | staves: dæðir(d), dolga(d) | rhymes: æð:úð (half)]
    - alliteration [pass] (staves_match): 2 stave(s) match head stave 'd'.
    - positions [pass] (positions_in_range): 6 syllables, expected 6-6.
    - cadence [pass] (trochaic_cadence): Line ends with a stressed-unstressed cadence.
    - rhyme [pass] (skothending_found): Half rhyme 'æð' : 'úð'.
  L4 off-verse: draugr í þeimsi haugi [6 syll | staves: draugr(d head) | rhymes: augr:aug (full)]
    - alliteration [pass] (head_stave_matched): Head stave 'd' on 'draugr' matches the preceding line.
    - positions [pass] (positions_in_range): 6 syllables, expected 6-6.
    - cadence [pass] (trochaic_cadence): Line ends with a stressed-unstressed cadence.
    - rhyme [pass] (adalhending_found): Full rhyme 'augr' : 'aug'.
  L5 on-verse: Munat reið-Viðurr ráða [7 raw / 6 res | staves: reið-Viðurr(r), ráða(r) | rhymes: eið:áð (half)]
    - alliteration [pass] (staves_match): 2 stave(s) match head stave 'r'.
    - positions [pass] (positions_in_range): 7 raw syllables (6 after resolution/merging), expected 6-6.
    - cadence [pass] (trochaic_cadence): Line ends with a stressed-unstressed cadence.
    - rhyme [pass] (skothending_found): Half rhyme 'eið' : 'áð'.
  L6 off-verse: rógstarkr í Danmörku [6 syll | staves: rógstarkr(r head) | rhymes: arkr:ǫrk (full)]
    - alliteration [pass] (head_stave_matched): Head stave 'r' on 'rógstarkr' matches the preceding line.
    - positions [pass] (positions_in_range): 6 syllables, expected 6-6.
    - cadence [pass] (trochaic_cadence): Line ends with a stressed-unstressed cadence.
    - rhyme [pass] (adalhending_found): Full rhyme 'arkr' : 'ǫrk'.
  L7 on-verse: Endils jörmungrundar [6 syll | staves: Endils(vowel:e), jörmungrundar(vowel:o) | rhymes: end:und (half)]
    - alliteration [pass] (staves_match): 2 stave(s) match head stave 'vowel:ø'.
    - positions [pass] (positions_in_range): 6 syllables, expected 6-6.
    - cadence [pass] (trochaic_cadence): Line ends with a stressed-unstressed cadence.
    - rhyme [pass] (skothending_found): Half rhyme 'end' : 'und'.
  L8 off-verse: ørgrandari landi [6 syll | staves: ørgrandari(vowel:ø head) | rhymes: and:and (full)]
    - alliteration [pass] (head_stave_matched): Head stave 'vowel:ø' on 'ørgrandari' matches the preceding line.
    - positions [pass] (positions_in_range): 6 syllables, expected 6-6.
    - cadence [pass] (trochaic_cadence): Line ends with a stressed-unstressed cadence.
    - rhyme [pass] (adalhending_found): Full rhyme 'and' : 'and'.
```

### Without line breaks (`Cannot tell`)

```txt
$ wurda metre --metre germanic_long_line "ek hlewagastiz holtijaz horna tawido"
Source  composition
Language  gem-pro
Not found in lexicon: hlewagastiz, holtijaz, horna
Germanic long line (germanic_long_line): Cannot tell [division: chosen_by_wurda]
  Note (rhythm_not_judged): For early runic and Proto-Germanic texts, only alliteration is judged; rhythm and syllable weight were not judged (Marold 2011, p. 86). Alliteration alone does not prove verse, because short texts can alliterate by chance.
  Note (division_not_given): alliterates if divided like this; add line breaks to check it
  Note (assumed_stressed): No part of speech given; assumed stressed: hlewagastiz, holtijaz, horna
  L1 on-verse: ek hlewagastiz holtijaz [8 raw / 7 res | staves: hlewagastiz(h), holtijaz(h)]
    - alliteration [pass] (staves_match): 2 stave(s) match head stave 'h'.
    - positions [unknown] (rhythm_not_judged): Rhythm and syllable weight are not judged for early runic and Proto-Germanic texts.
  L2 off-verse: horna tawido [5 raw / 4 res | staves: horna(h head)]
    - alliteration [pass] (head_stave_matched): Head stave 'h' on 'horna' matches the preceding line.
    - positions [unknown] (rhythm_not_judged): Rhythm and syllable weight are not judged for early runic and Proto-Germanic texts.
```

## Install and Verify

```sh
cargo install wurda --version 0.5.0 --features cli --locked

curl -fLO https://github.com/andskur/wurda-lexicon-data/releases/download/2026.10.01-2/wurda-lexicon-gem-pro-2026.10.01-2.wpk
curl -fLO https://github.com/andskur/wurda-lexicon-data/releases/download/2026.10.01-2/wurda-lexicon-gem-pro-2026.10.01-2.wpk.minisig
curl -fLO https://github.com/andskur/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk
curl -fLO https://github.com/andskur/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk.minisig

wurda data install wurda-lexicon-gem-pro-2026.10.01-2.wpk
wurda data install wurda-inscriptions-2026.12.20-1.wpk

wurda metre --list
wurda metre "ek hlewagastiz holtijaz / horna tawido"
wurda metre "wurte runoz / an walhakurne"
wurda metre --inscription "DR 12"
wurda entry harjaz
```
