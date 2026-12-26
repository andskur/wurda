# Verse Metre Checker

`wurda metre` checks a text, file, or released inscription reading against six historical Germanic metres:

- `germanic_long_line`: Germanic alliterative long line (period form for Proto-Germanic; alliteration only, rhythm is not judged, and alliteration alone does not prove verse)
- `fornyrdislag`: Eddic fornyrðislag (stanza-level rhythm)
- `malahattr`: Eddic málaháttr (stanza-level rhythm)
- `ljodahattr`: Eddic ljóðaháttr (half-lines paired with a full line)
- `galdralag`: Eddic galdralag (ljóðaháttr with at least one extra full line; without it the answer is `does_not_fit`)
- `drottkvaett`: skaldic dróttkvætt

Every metre returns one of four verdicts: `fits`, `close`, `does_not_fit`, or `cannot_tell` in JSON (printed in plain text as `Fits`, `Close`, `Does not fit`, and `Cannot tell`), along with per-line rule outcomes (`pass`, `miss`, or `unknown`; an allowed missing odd-line dróttkvætt half rhyme prints as `allowed (missing)`), syllable counts before and after resolution, staves, head stave, rhymes, and assumptions. There is no single numeric score.

## Proto-Germanic and later Norse metres

Proto-Germanic (`--lang gem-pro`, the default) is checked against all six metres. Only `germanic_long_line` is reported as a form of the period and listed first. Matches against the five later Norse metres carry the label `modern_use` ("modern use of a later Norse metre").

Old English (`--lang ang`) has the same long line as its form of the period, and there the rhythm is judged too. The Norse metres carry the label "modern use of a Norse metre". The dictionary tells which words begin with an unstressed prefix, so the stave of *forbærnan* is `b`. When a finite verb stands before the noun that alliterates, as in *cwæð hē gūðcyning* (*Beowulf* 199), the noun counts as the head stave and a `verb_before_head_stave` note says so. The lengthened line with three stresses in each half is not a form of its own.

When a Proto-Germanic or Old English lexicon pack is loaded, `wurda metre` looks up each word for its part of speech, lists words not found in the lexicon, and prints matching `wurda alliterate` or `wurda rhyme` commands for failed staves or rhymes. Words in the cited list of normally unstressed words stay unstressed when typed as plain text with no entry ID and no user stress mark, even if the dictionary also has a stressed homograph; in that case an `unstressed_word_clash` note names the word and explains how to mark it as stressed. An explicit entry ID, an accepted inscription link, or a manual stress mark always wins. In human output, repeated `assumed_stressed` notes are grouped onto one line listing the words. The `--json` output keeps one assumption item per word.

When a text has fewer lines than one full stanza and passes the checked rules so far, the human output says `Fits so far (N of M lines)` (or `Close so far (N of M lines)`) while keeping the JSON verdict (`fits` or `close`) and `fragment: true`.

When line breaks are not supplied, Wurda searches bounded divisions that follow each metre's stress and syllable limits (never promoting a pronoun or particle into a half-line of its own). For `germanic_long_line`, `fornyrdislag`, `malahattr`, and `ljodahattr` (and for any incomplete stanza), a matching division chosen by Wurda answers `cannot_tell` with reason code `division_not_given` and still shows the proposed division. For `germanic_long_line` texts longer than one long line (with or without one added full line), Wurda reports the best bounded matching part and lists the remaining unmatched words under `unmatched_text`.

## Basic usage

List the available metres:

```sh
wurda metre --list
```

Check a Proto-Germanic composition with an explicit line break (` / ` or newlines):

```sh
wurda metre "ek hlewagastiz holtijaz / horna tawido"
```

Check an Old Norse stanza with `--lang non`:

```sh
wurda --lang non metre --metre ljodahattr "Deyr fé / deyja frændr / deyr sjálfr it sama / ek veit einn / at aldri deyr / dómr um dauðan hvern"
```

Check a line from *Beowulf* with `--lang ang`:

```sh
wurda --lang ang metre "on flōdes ǣht / feor gewītan"
```

Read input from a UTF-8 file:

```sh
wurda metre --file verse.txt
```

Text supplied directly or from a file is labelled `composition` and is never called attested.

## Checking inscriptions

Pass `--inscription` with an inscription ID or signum when an inscriptions pack is loaded:

```sh
wurda metre --inscription "N KJ69" --metre germanic_long_line
```

The output cites the inscription, its Rundata signum, the reading kind (`fornspr` or `fvn`), and the Rundata attribution. Words with accepted token links in the inscriptions pack use the linked lexicon entry's part of speech so they are not reported as unknown or assumed stressed. Because inscription readings do not carry explicit verse line breaks, a long line that alliterates under a chosen division answers `cannot_tell` (`division_not_given`) until line breaks are supplied.

If an inscription has parallel alternative readings (for example `§AP` and `§AQ` on `DR 261`), `wurda metre` refuses to join them and lists the available labels. Pass `--section` to pick one:

```sh
wurda metre --inscription "DR 261" --section AP --metre germanic_long_line
```

## Limits and SDK input

The SDK (`Core::metre` and `Core::metres`) also accepts an ordered list of words with optional entry IDs, stress marks, and line breaks so callers can check draft inscriptions while keeping unknown words such as names.

Bounded input limits: `8,192` characters, `512` words, and `64` lines.
