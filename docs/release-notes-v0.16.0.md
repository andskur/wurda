# wurda v0.16.0

This release adds bindrune support across inscription finds, spans, input handling, runic writing, the combination list API, WebAssembly bindings, and the CLI. Bindrunes are written in Unicode text by placing U+200D (zero width joiner) between the runes on one stave.

## Highlights

- **Finds:** Rundata marks bindrunes with `^` in transliterations. The renderer now turns `^` into `U+200D` when a rune letter stands directly before and after it in the output (and turns it into nothing next to spaces, dividers, brackets, gaps, or Latin letters, and nothing in staveless finds). Undrawn combinations emit `U+200D` as well. Stripping `U+200D` yields byte-for-byte identical output to `v0.15.0` across all 6,597 finds in the five released inscription packs (906 finds now show bindrunes, 2,402 occurrences, 350 distinct combinations, 225 without a drawn shape yet).
- **Spans and highlighting:** `runes_span`, `token_runes_span`, `find_rune_seq_span`, and CLI `highlight_span` skip `U+200D` when matching and expand via `expand_span_to_bindrunes` so highlights never cut a bindrune in half.
- **Search and reading:** `U+200D` is stripped on rune inputs across `search`, `entry`, `analyse`, `write`, `read`, `transliterate`, `rune`, and `kennings`.
- **Writing:** `WriteRequest.bindrunes` (default `false`) and `wurda write --bindrunes` join non-overlapping adjacent `auto` rune pairs left to right inside each word, preserving word boundaries even when `Separator::None` is used (including alternatives and variants). Offered for Elder Futhark, Younger Futhark long-branch and short-twig, and medieval runes; refused with `invalid_input` for staveless, futhorc, and Gothic. Joined written text is always labelled `reconstructed`, never `attested`.
- **Combination list API:** `Core::bindrunes`, `bindings::bindrunes`, `Wurda.bindrunes`, and `wurda bindrunes <SCRIPT>` return the list of attested bindrune combinations (`runes`, `letters`, `finds`, `drawn`) with source attribution. The counts live in `data/bindrunes.tsv` under ODbL 1.0 (Rundata, Uppsala University, 2014 text file, own counts) and are excluded from the MPL-2.0 code licence; `build.rs` packs them into a compact columnar binary at build time.

## Example

```sh
$ wurda --pairing non.medieval-runes write --separator space --no-trace --alternatives 0 --bindrunes "Sigurðr ok Arnar"
ᛌᛁᚵᚢᚱᚦᚱ ᚮ‍ᚴ ᛆ‍ᚱᚿᛆ‍ᚱ   sigurþr ok arnar   reconstructed, no inscriptions checked yet
```

```sh
$ wurda bindrunes elder-futhark
Bindrunes (elder-futhark)
  ᛖ‍ᛚ     el     11 finds   drawn
  ᚺ‍ᚨ     ha     9 finds    drawn
  ᚨ‍ᛉ     az     6 finds    drawn
  ᚨ‍ᛚ     al     4 finds    no shape yet
  ᛖ‍ᚲ     ek     4 finds    drawn
...
Source: Samnordisk runtextdatabas (Rundata), Uppsala University (ODbL 1.0).
```

## Notes

- No data pack release is required.
- Core crates remain unchanged: `wurda-alphabet 0.6.0`, `wurda-morphology 0.6.0`, `wurda-lexicon 0.9.0`, `wurda-lexicon-builder 0.9.0`, `wurda-prosody 0.3.0`, `wurda-pronounce 0.1.0`, and `wurda-speak 0.1.0`.
- WebAssembly size on Linux CI: `wurda-wasm-probe` `580,368 B` gzip `-9` (gate `< 585,000 B`); `wurda_wasm_bg.wasm` `699,575 B` gzip `-9` (gate `< 700,000 B`).
