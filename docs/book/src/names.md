# Name Builder

Wurda builds two-element Proto-Germanic personal names from attested name elements and clearly labeled rule-based fallbacks. It works across the Rust SDK (`Core::build_name` and `Core::name_elements`), the CLI (`wurda name`), and the WebAssembly bindings.

Requires a lexicon pack in format 2.1 or newer containing the `NAME_ELEMENTS` section. Loading an inscriptions pack adds carved forms, object details, find places, dating, and Rundata attribution for attested names.

## CLI usage

Build a name from two lemmas, stable entry IDs, or bare attested forms (such as `hlewa`):

```text
wurda name FIRST SECOND [--female] [--json]
wurda name --elements [--json]
```

### Examples

Attested in a runic inscription (DR 12, Gallehus gold horn):

```text
$ wurda name hlewaz gastiz
Hlewagastiz  masculine, i-stem (like *gastiz)
attested  DR 12, gold horn, Gallehus, Sønderjylland, Denmark, Proto-Norse period, 375/400-460/470 (Imer 2007), carved: hlewagastiz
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

Both attested in an inscription and recorded as a Wiktionary entry:

```text
$ wurda name swebaz harjaz
Swēbaharjaz  masculine, ja-stem (like *harjaz)
attested  Bo KJ73, granite runestone, Rö, Bohuslän, Sweden, Proto-Norse period, 160-375/400 (Imer 2007), carved: swabaharjaz
known     gem-pro/swebaharjaz-1
swēba-   *swēbaz "someone of the Suebi (a Swabian, but this has a modern meaning)"   attested first-part form
-harjaz  *harjaz "army"   attested name ending
runes    ᛊᚹᛖᛒᚨᚺᚨᚱᛃᚨᛉ
```

Known from Wiktionary only, new combination, guessed first element, and feminine switch:

```text
$ wurda name harjaz gastiz
$ wurda name ansuz wulfaz
$ wurda name dagaz gastiz
$ wurda name ansuz wulfaz --female
$ wurda name ansuz mundō --female
$ wurda name ansuz hildiz --female
```

## Four labels

Every generated name carries one of four labels:

- `attested`: an accepted inscription link records this name. Output cites the signum, object, find place, dating, carved form, and Rundata attribution. Generated forms in the name's paradigm table are always labelled `reconstructed` in `--json` output.
- `known`: reconstructed, and Wiktionary has an entry for this name. Output shows the entry ID.
- `new`: reconstructed strictly from attested first and second elements, and not recorded in Wiktionary or accepted inscriptions.
- `guessed`: at least one part was derived from a rule table (an unattested noun or adjective first element, or a feminine ending switch). Each guessed part emits a warning naming the rule ID and its evidence.

## Rules and limits

- **First elements:** Elements in the attested list use their attested compounding form. Any other noun or adjective in the lexicon uses the class rule table (`a`, `i`, `u`, `ja`, `ō`, and weak-evidence `n`-stem rules) and prints a warning with supporting names and counter-examples. Verbs, adverbs, pronouns, and unsupported classes are refused.
- **Second elements:** Only attested name endings are accepted, because their inflection class and gender come from real given-name entries rather than common nouns. Run `wurda name --elements` to list valid endings.
- **Feminine switch (`--female`):** Inherently feminine endings (such as `-hildiz` and `-bergō`) are used unchanged without a warning. Masculine `a`, `ja`, `an`, `i`, and `u` endings follow the adjective gender switch with a warning. Root nouns such as `-rīks` are refused. For `-munduz`, the warning notes the Rosseland stone (`N KJ69`) feminine name `agilamundon` ending in `-mundo-`, whereas the rule keeps `-munduz`.
- **Ambiguous lemmas:** If a lemma matches more than one entry (for example `waldaz`), the command returns `invalid_input` with candidate entry IDs to choose from.

## Data sources and licences

Name element data is derived from English Wiktionary (CC BY-SA 4.0) and accepted runic inscription links derived from the Scandinavian Runic-text Database (Uppsala University, ODbL 1.0). Inscription text and attribution are kept in the inscriptions pack. Whenever inscription data is displayed, the CLI and web app show the Rundata attribution line.
