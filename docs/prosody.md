# Wurda Prosody Rules

Specification of the alliteration and internal rhyme rules to be implemented by the `wurda-prosody` engine and exposed through `wurda` (`Core::alliterate`, `Core::rhyme`, `wurda alliterate`, and `wurda rhyme`). Every rule follows the agreed design, and every Proto-Germanic example comes from the pinned English Wiktionary `2026-10-01` Wiktextract dataset (`kaikki.org`) via `wurda-lexicon-data`.

## Verse Devices

Old Germanic poetry relies on two structural sound devices that bind words together inside a line:

1. **Alliteration (stave, Old Norse *stuðlar* and *höfuðstafr*):** Matching the initial sound of the stressed root syllable across words in a long line (Old English, Old Saxon, Old High German, and Eddic verse).
2. **Hending (skaldic internal rhyme):** Matching the vowel and following consonants (*aðalhending*, full rhyme) or the following consonants alone (*skothending*, half rhyme) of stressed syllables within a dróttkvætt line.

## Stressed Syllable and Prefix Skipping

Germanic primary word stress falls on the root syllable, which is the first syllable of the word unless the word begins with an unstressed prefix.

### Prefix Resolution Rule

Lexicon lemmas do not store explicit morpheme boundary markers. To avoid stripping part of a simple root (such as `*gastiz`, where `*stiz` is not a word), the engine skips a prefix only when all of the following hold:

1. Prefix skipping is enabled (default; disabled by `--no-prefix-skip` / `prefix_skip: false`).
2. The lemma (after leading `*` removal and normalisation, with diacritics preserved) starts with a prefix listed for its part of speech. Because prefix matching preserves diacritics, a long-vowel stem such as `*gāną` does not match `ga-`.
3. The remaining string after the prefix is at least `min_remainder_len = 3` base letters long (combining diacritics are not counted toward the 3-letter minimum).
4. The remaining string is itself a non-affix lemma present in the same lexicon pack (via `is_lemma`).

Prefixes are tested longest-first so longer forms such as `anda-` match before `and-`. At most one unstressed prefix is skipped per word. When a prefix is skipped, every returned hit records the skipped prefix string (for example `ga`).

### Unstressed Prefix Sets (`gem-pro`)

| Word class | Unstressed prefixes | Verified lexicon example (skipped) | Non-skipped contrast |
| --- | --- | --- | --- |
| Verb (`Pos::Verb`) | `anda`, `and`, `ana`, `fra`, `ga`, `bi`, `uz`, `at` | `*gahauzijaną` (`gem-pro/gahauzijana-1`, "to listen, hear") skips `ga-` to `*hauzijaną` (`gem-pro/hauzijana-1`, "to hear"); `*fraberaną` (`gem-pro/fraberana-1`, "to hold back or keep away (from); restrain or refrain (oneself) from") skips `fra-` to `*beraną` (`gem-pro/berana-1`, "to carry, to bear"); `*bibindaną` (`gem-pro/bibindana-1`, "to bind in or about") skips `bi-` to `*bindaną` (`gem-pro/bindana-1`, "to bind, to tie"); `*uzberaną` (`gem-pro/uzberana-1`, "to bear off, away") skips `uz-` to `*beraną`; `*andabindaną` (`gem-pro/andabindana-1`, "to unbind, loosen, set free") skips `anda-` to `*bindaną`; `*anabeudaną` (`gem-pro/anabeudana-1`, "to command, to order, to instruct") skips `ana-` to `*beudaną` (`gem-pro/beudana-1`); `*atberaną` (`gem-pro/atberana-1`, "to bear to, bring forward") skips `at-` to `*beraną` | `*ananą` (`gem-pro/anana-1`, "to breathe") starts with `ana-` but has remainder `ną` (< 3 base letters) and is not skipped; `*gāną` (`gem-pro/gana-1`, "to go, walk") does not match `ga-` because diacritics are preserved during prefix matching |
| All other parts of speech | `ga` only | `*gaburþiz` (`gem-pro/gaburthiz-1`, noun, "birth, the act of giving birth") skips `ga-` to `*burþiz` (`gem-pro/burthiz-1`, noun, "bearing, carrying") | `*gastiz` (`gem-pro/gastiz-1`, noun, "stranger, guest") stays on `g` because `stiz` is not a lemma; nominal compounds in `anda-` or `fra-` carry initial stress on the prefix and stay unskipped |

Note on `and-` vs `anda-`: `and-` is retained in the verb prefix list because it is part of the agreed design. No verb in the `2026-10-01` pack triggers `and-`, because every `and-` verb whose remainder is a pack lemma begins with `anda-` (`*andabindaną`, `*andagaldijaną`, `*andasakaną`, `*andastandaną`, `*andaswarjaną`).

## Normalisation Table

Before extracting the stressed syllable, stave, or rime, input strings undergo Unicode NFC normalisation, lowercasing, optional leading `*` stripping, and the character substitutions below. Diacritics (macrons, ogoneks, circumflexes) are preserved during prefix matching and default rime extraction; all diacritics (length, circumflex, and nasal ogonek) are stripped when forming the stave for alliteration; and under `--loose` rhyme, only vowel length and circumflex marks are stripped while nasal ogonek distinctions are kept.

| Input | Normalised form | Reason |
| --- | --- | --- |
| `*` (leading) | removed | Strip reconstruction marker before prosody matching |
| `ƀ` (U+0180) | `b` | Handbook bilabial fricative spelling to canonical Wiktionary `b` |
| `đ` (U+0111) | `d` | Handbook dental fricative spelling to canonical Wiktionary `d` |
| `ǥ` (U+01E5) | `g` | Handbook velar fricative spelling to canonical Wiktionary `g` |
| `ƕ` (U+0195) | `hw` | Gothic/handbook ligature to canonical Proto-Germanic labiovelar cluster `hw` |
| `₂` (U+2082) | removed | Subscript vowel index (as in `*hē₂r`, `gem-pro/he-r-1`, "here, in this place") stripped so `ē₂` behaves as long `ē` |

Vowels and diphthongs in `gem-pro`:

- Base vowels (after diacritic stripping): `a`, `e`, `i`, `o`, `u`.
- Length and circumflex marks stripped under `--loose` rhyme (preserving nasal ogonek distinctions): `ā -> a`, `ē -> e`, `ī -> i`, `ō -> o`, `ū -> u`, `ê -> e`, `ô -> o`, `ǭ -> ǫ`, `ą̄ -> ą`, `į̄ -> į`, `ų̄ -> ų`, `ǫ̂ -> ǫ`. For stave comparison (alliteration), nasal ogoneks are stripped as well (`ą -> a`, `į -> i`, `ų -> u`, `ǫ -> o`).
- Diphthongs treated as single vowel nuclei: `ai`, `au`, `eu`, `iu`.

## Alliteration (Stave) Rules

The stave is derived from the onset (or initial vowel) of the stressed syllable (first whitespace-separated token of the remainder, ignoring optional parentheses):

1. **Single consonant identity:** A consonant alliterates only with the same consonant (for example `*warjaz`, `gem-pro/warjaz-1`, "defender" with `*wīgaz`, `gem-pro/wigaz-1`, "fighting").
2. **`h`-clusters and `kw`:** Initial `hw`, `hl`, `hr`, and `hn` carry stave `h`; initial `kw` carries stave `k`.
   - `*harjaz` (`gem-pro/harjaz-1`, "army") alliterates with `*hildiz` (`gem-pro/hildiz-1`, "battle, fight"), `*hrabnaz` (`gem-pro/hrabnaz-1`, "raven"), `*hlaibaz` (`gem-pro/hlaibaz-1`, "bread"), `*hwītaz` (`gem-pro/hwitaz-1`, "white"), and `*hnīwaną` (`gem-pro/hniwana-1`, "to bow").
   - `*kwenǭ` (`gem-pro/kweno-1`, "woman") carries stave `k` and alliterates with `*karjaną` (`gem-pro/karjana-1`, "to scratch, scrape").
3. **Self-alliterating `s`-clusters (`sp`, `st`, `sk`):** Words beginning with `sp`, `st`, or `sk` alliterate only with the exact same two-consonant cluster, never with plain `s` or with each other.
   - `*stainaz` (`gem-pro/stainaz-1`, "stone") alliterates with `*stīganą` (`gem-pro/stigana-1`, "to go up; climb, ascend"), and does not alliterate with `*swerdą` (`gem-pro/swerda-1`, "sword"), `*spadô` (`gem-pro/spado-1`, "spade"), or `*skalō` (`gem-pro/skalo-1`, "shell, husk").
4. **Vocalic alliteration:** By default, any stressed syllable starting with a vowel (including diphthongs) alliterates with any other vowel-initial stressed syllable, with diacritics stripped.
   - `*arjaz` (`gem-pro/arjaz-1`, "distinguished, esteemed") alliterates with `*ebnaz` (`gem-pro/ebnaz-1`, "even, level") and `*aihtiz` (`gem-pro/aihtiz-1`, "possessions, property").
   - Under `--same-vowel`, vowel staves must match identically after diacritic stripping (with diphthongs matching their full vowel sequence `ai`, `au`, `eu`, `iu`), so `*arjaz` (`a`) no longer matches `*ebnaz` (`e`) or `*aihtiz` (`ai`).
5. **Semivowels `j` and `w`:** Both `j` and `w` are consonants by default (`j` alliterates with `j`, `w` with `w`).
   - Under `--norse`, initial `j` before a vowel is treated as lost (reflecting the Old Norse sound change dropping initial *j-*), so words such as `*jērą` (`gem-pro/jera-1`, "year") carry a vowel stave (`e`) and alliterate with vowel-initial words such as `*arjaz` and `*ebnaz`.

## Rhyme (Hending) Rules

The rime of the stressed syllable consists of two parts extracted from the stressed remainder:

- **Nucleus:** The first vowel or diphthong (`ai`, `au`, `eu`, `iu`). Diacritics (length, circumflex, nasal ogonek) are kept by default.
- **Coda:** Every consonant following the nucleus up to the next vowel, whitespace, or end of word (for example `*harjaz` has nucleus `a` and coda `rj`, yielding `-arj-`; `*haitaną`, `gem-pro/haitana-1`, "to address, call, summon" has nucleus `ai` and coda `t`, yielding `-ait-`).

Two matching modes and one relaxation flag apply:

1. **Aðalhending (default, full rhyme):** Both the nucleus and the coda must match identically. Diphthongs are distinct nuclei (`ai` matches only `ai`, not `a`), and vowel length/quality marks count (`a` does not match `ā`).
   - `*harjaz` (`-arj-`) matches `*warjaz` (`gem-pro/warjaz-1`, "defender"), `*farjaną` (`gem-pro/farjana-1`, "to take somewhere, to carry, to ferry"), `*karjaną` (`gem-pro/karjana-1`, "to scratch, scrape"), `*swarjaną` (`gem-pro/swarjana-1`, "to swear (an oath)"), `*arjaz` (`gem-pro/arjaz-1`), and `*hwarjaz` (`gem-pro/hwarjaz-1`, "which, what (of many)").
   - `*haitaną` (`-ait-`) matches `*baitaz` (`gem-pro/baitaz-1`, "boat, ship"), and does not match `*hataz` (`gem-pro/hataz-1`, "hate").
2. **Skothending (`--half`, half rhyme):** The coda must match identically and be non-empty, while the nucleus must differ.
   - `*harjaz` (`-arj-`, coda `rj`) matches `*hurjaz` (`gem-pro/hurjaz-1`, "burning coal"), `*burjaną` (`gem-pro/burjana-1`, "to lift up; levy"), `*spurjaną` (`gem-pro/spurjana-1`, "to feel, touch"), and `*sturjô` (`gem-pro/sturjo-1`, "sturgeon").
   - Open monosyllabic words with an empty coda (such as `*þū`, `gem-pro/thu-1`, "you (singular), thou" vs `*sa`, `gem-pro/sa-1`, "that") do not match under `--half` because there are no post-vocalic consonants to share.
3. **Loose matching (`--loose`):** Strips vowel length and circumflex marks only (keeping nasal ogonek and diphthong distinctions as short counterparts) and keeps only the first consonant of the coda before comparing.
   - Under `--loose`, `*harjaz` reduces to `-ar-` and also matches single-`r` or cluster-`rC` words such as `*harduz` (`gem-pro/harduz-1`, "hard"), `*gardaz` (`gem-pro/gardaz-1`, "enclosure"), and `*barną` (`gem-pro/barna-1`, "child").

## Same-Root Filtering

In skaldic practice, rhyming a word with itself or its own compound or participle is not a hending. To keep results useful for poets, both `alliterate` and `rhyme` hide same-root hits by default.

- **Root key (`Prosody::root_key`):** The stressed part from the start up to the end of the rime: onset, nucleus, and coda consonants up to the next vowel, after normalisation (diacritics preserved). For example, `*harjaz` yields `harj`, `*haitaną` yields `hait`, and `*arjaz` yields `arj`.
- **Same-root test (`Prosody::same_root`):** A hit is same-root when its normalised stressed first token starts with the query's root key on logical NFC letter boundaries (so combining diacritics never split a base vowel).
- **Verified examples:**
  - For `*harjaz` (`harj`), `*hwarjaz` (`hwarj`) and `*andaswarjaną` (stressed part `*swarjaną`, `anda-` skipped) stay, while `*Harjabrandaz` and `*harjōną` are hidden.
  - For `*arjaz` (`arj`), `*arjōstaz` and `*arjōzô` are hidden.
  - For `*haitaną` (`hait`), participle headwords `*haitanaz` and `*haitandz` and prefixed forms such as `*uzhaitaną` (`uz-` skipped) are hidden.
- Unrelated homonyms with the same root syllable are hidden too. Pass `--same-root` (`same_root: true`) to show hidden same-root hits again.

## Flags Summary

| Command | Flag | Effect | Verified lexicon example |
| --- | --- | --- | --- |
| Both | `--pos <POS>` | Repeatable or comma-separated UD part-of-speech filter (`noun`, `verb`, `adj`, `adv`, `propn`, `pron`, `det`, `num`, `adp`, `cconj`, `part`, `intj`, `x`) | `harjaz --pos verb` keeps verbs such as `*hauzijaną` (`gem-pro/hauzijana-1`) and `*gahauzijaną` (`gem-pro/gahauzijana-1`) and excludes nouns such as `*hildiz` (`gem-pro/hildiz-1`) |
| Both | `--limit <N>` | Maximum hits returned (default `50`, maximum `1000`) | `harjaz --limit 5` returns the first 5 hits in folded alphabetical order, while `total` reports the full match count and `truncated` is `true` when `total > 5` |
| Both | `--no-prefix-skip` | Disable unstressed prefix skipping for both the query and candidate entries | With `--no-prefix-skip`, `*gahauzijaną` (`gem-pro/gahauzijana-1`) keeps onset `g` and drops out of the `h` list for `*harjaz` (and querying `*gahauzijaną` searches `g` words such as `*gastiz`, `gem-pro/gastiz-1`) |
| Both | `--same-root` | Include hits that share the query's root key (hidden by default) | `rhyme harjaz` hides `*Harjabrandaz` and `*harjōną`; `--same-root` shows them again |
| `alliterate` | `--same-vowel` | Require vowel staves to match the same base vowel or diphthong | `*arjaz` (`gem-pro/arjaz-1`, `a`) no longer matches `*ebnaz` (`gem-pro/ebnaz-1`, `e`) or `*aihtiz` (`gem-pro/aihtiz-1`, `ai`) |
| `alliterate` | `--norse` | Treat initial `j` before a vowel as lost (alliterating with vowels) | `*jērą` (`gem-pro/jera-1`, `ē`) alliterates with vowel-initial words such as `*arjaz` (`gem-pro/arjaz-1`) and `*ebnaz` (`gem-pro/ebnaz-1`) |
| `rhyme` | `--half` | Match skothending (same non-empty coda, different nucleus) instead of aðalhending | `*harjaz` (`-arj-`) matches `*hurjaz` (`gem-pro/hurjaz-1`), `*burjaną` (`gem-pro/burjana-1`), `*spurjaną` (`gem-pro/spurjana-1`), and `*sturjô` (`gem-pro/sturjo-1`) |
| `rhyme` | `--loose` | Ignore vowel length/circumflex and compare only the first consonant of the coda | `*harjaz` (`-ar-`) also matches `*harduz` (`gem-pro/harduz-1`), `*gardaz` (`gem-pro/gardaz-1`), and `*barną` (`gem-pro/barna-1`) |

## Shared Search Behaviour

- Searches scan lexicon lemmas only, never inflected forms (for example, inflected forms of `*harjaz` do not produce separate hits).
- Affix entries (lemmas starting or ending with `-`, or POS `prefix`/`suffix`) are excluded from results (for example `*-ǫ̂`, `gem-pro/o-6`, and `*-āną`, `gem-pro/ana-2`, never appear as hits); affix queries such as `*-āną` return an `invalid_input` error.
- The query word itself (same exact normalised lemma) is excluded from the returned hits (for example `harjaz` never returns `*harjaz`, `gem-pro/harjaz-1`, in its own results, while length-distinct words such as `*weraz` and `*wēraz` do not exclude each other).
- Same-root hits (whose normalised stressed first token starts with the query's root key) are hidden by default in both `alliterate` and `rhyme`; responses report how many were hidden (`same_root_hidden`), the human summary line reports `(<N> same-root hidden, --same-root to show)`, and `--same-root` shows them again.
- Queries do not have to exist in the lexicon pack (for example `*hlewagastiz`, which is absent from the `2026-10-01` pack, still resolves to stave `h-` and matches `*harjaz` and `*hildiz`). If a query is present in the pack, its part of speech determines the prefix rule (verb prefix rules apply if any matching non-affix entry for that lemma has `pos = verb`).
- Results are sorted alphabetically by folded lemma (`wurda_lexicon::fold_term`), then by stable `entry_id`.
- Responses report `total` (total matching hits before truncation) and `truncated` (for example `true` when `harjaz` with default `--limit 50` exceeds 50 matching entries), and every hit carries the `reconstructed` epistemic label until inscriptions are linked.

## Sources

All linguistic rules above follow standard Germanic and Old Norse metrical scholarship and the agreed project design, stated here in original wording without copied text:

1. **Eduard Sievers, *Altgermanische Metrik* (Halle: Max Niemeyer, 1893):** Foundational comparative grammar of old Germanic alliterative verse, describing primary root-syllable stress, consonantal alliteration, invariance of `sp`/`st`/`sk` clusters, and unrestricted vocalic alliteration; the specific Proto-Germanic prefix list and `hw`/`hl`/`hr`/`hn`/`kw` stave rules follow the project design.
2. **Snorri Sturluson, *Háttatal* (c. 1220, *Prose Edda*):** Medieval Icelandic treatise on skaldic metres, defining *stuðlar* and *höfuðstafr* (alliteration) and distinguishing *aðalhending* (full internal rhyme) from *skothending* (half internal rhyme).
3. **Kari Ellen Gade, *The Structure of Old Norse Dróttkvætt Poetry* (Ithaca: Cornell University Press, 1995):** Modern metrical study of *dróttkvætt* syllable structure, quantity, and *hending* conventions; the `--norse` initial-*j* rule follows the project design, reflecting the historical Old Norse loss of initial *j-* (yielding vowel-initial forms such as Old Norse *ár* beside Proto-Germanic `*jērą`).
4. **Don Ringe, *From Proto-Indo-European to Proto-Germanic* (2nd ed., Oxford University Press, 2017):** Standard phonological and morphological reference for the Proto-Germanic vowel, diphthong, and consonant inventory; the specific unstressed prefix set and lexicon-backed prefix-skipping rule follow the project design.
5. **English Wiktionary via kaikki.org (`wiktextract`, dump `2026-10-01`, CC BY-SA 4.0):** Source for every Proto-Germanic lemma, part of speech, inflection class, and gloss cited above.
