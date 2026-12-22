# Verse Metre Checker

`wurda metre` checks a text, file, or released inscription reading against six historical Germanic metres:

- `germanic_long_line`: Germanic alliterative long line (period form for Proto-Germanic; alliteration only, rhythm is not judged)
- `fornyrdislag`: Eddic fornyrðislag (stanza-level rhythm)
- `malahattr`: Eddic málaháttr (stanza-level rhythm)
- `ljodahattr`: Eddic ljóðaháttr (half-lines paired with a full line)
- `galdralag`: Eddic galdralag (ljóðaháttr with a repeated or varied second full line)
- `drottkvaett`: skaldic dróttkvætt (`review: pending` until Gade 1995 and Myrvoll 2016 are verified)

Every metre returns one of four verdicts: `fits`, `close`, `does_not_fit`, or `cannot_tell`, along with per-line rule outcomes (`pass`, `miss`, or `unknown`), syllable counts before and after resolution, staves, head stave, rhymes, and assumptions. There is no single numeric score.

## Proto-Germanic and later Norse metres

Proto-Germanic (`--lang gem-pro`, the default) is checked against all six metres. Only `germanic_long_line` is reported as a form of the period and listed first. Matches against the five later Norse metres carry the label `modern_use` ("modern use of a later Norse metre").

When a Proto-Germanic lexicon pack is loaded, `wurda metre` looks up each word for its part of speech, lists words not found in the lexicon, and prints matching `wurda alliterate` or `wurda rhyme` commands for failed staves or rhymes.

## Basic usage

List the available metres and their review status:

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

The output cites the inscription, its Rundata signum, the reading kind (`fornspr` or `fvn`), and the Rundata attribution.

If an inscription has parallel alternative readings (for example `§AP` and `§AQ` on `DR 261`), `wurda metre` refuses to join them and lists the available labels. Pass `--section` to pick one:

```sh
wurda metre --inscription "DR 261" --section AP --metre germanic_long_line
```

## Limits and SDK input

The SDK (`Core::metre` and `Core::metres`) also accepts an ordered list of words with optional entry IDs, stress marks, and line breaks so callers can check draft inscriptions while keeping unknown words such as names.

Bounded input limits: `8,192` characters, `512` words, and `64` lines.
