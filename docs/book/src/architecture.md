# Architecture

See [High-Level Architecture](https://github.com/wurdanet/wurda/blob/main/docs/architecture.md) for the full design, v0.1 as-built status, format 2.0 budget results, and remaining open points. In summary, Wurda separates pure linguistic computation from host I/O and release tooling:

1. **Engines (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, `wurda-prosody`, `wurda-pronounce`)**:
   - Compiled-in rule/table data by default, or byte buffers handed in at runtime.
   - Zero filesystem, network, clock, randomness, or `unsafe` access.
   - Deterministic integer scoring and stable output ordering across platforms.
   - `wurda-speak` runs offline speech synthesis natively behind the optional `speak` Cargo feature; `default` and `bindings` builds do not include it.
2. **SDK Facade (`wurda::Core`)**:
   - Owns loaded lexicon packs, Alphabet, Morphology, and Prosody behind an immutable `Arc<CoreInner>`.
   - Connects `wurda_alphabet::Lexicon` to `wurda_lexicon::Pack` via `PackLexiconAdapter` so runic reading ranks exact inscription/lemma/form hits above unverified guesses.
   - Merges syncretic morphological slots on lemma/form hits, enforces input limits upfront, attaches `Label`s, and maps all engine errors into `WurdaError`.
3. **Command-Line Interface (`wurda`, feature `cli` / `authoring`)**:
   - Discovers and verifies `.wpk` packs from `--pack`, `--data`, `WURDA_DATA`, or the platform data folder.
   - Formats human terminal tables/traces or the canonical `--json` envelope validated by [envelope.schema.json](https://github.com/wurdanet/wurda/blob/main/schemas/cli/envelope.schema.json).
   - Provides authoring, release signing/verification, and byte-exact conformance vector tools behind `authoring`.

## Further Design Documents

- [High-Level Architecture](https://github.com/wurdanet/wurda/blob/main/docs/architecture.md): system diagram, milestones, and engine responsibilities.
- [SDK and CLI Specification](https://github.com/wurdanet/wurda/blob/main/docs/spec.md): detailed API surface, CLI behavior, and conformance vector format.
- [Prosody Design](https://github.com/wurdanet/wurda/blob/main/docs/prosody.md): alliteration and skaldic rhyme rules.
- [Release Signing](https://github.com/wurdanet/wurda/blob/main/docs/signing.md): offline key handling, draft release workflow, and `next_key` rotation.
- [Decision Log](https://github.com/wurdanet/wurda/blob/main/docs/decisions.md): architectural and CLI conformance decisions recorded during development.

## Sibling Repository Documentation

This mdBook covers the `wurda` SDK facade, CLI, installation, and licensing. Aggregating documentation from the sibling repositories' `docs/` directories into one published site is queued as a follow-up; until then, see each sibling repository directly:

- `wurda-alphabet`: `docs/spec.md` and `docs/decisions.md` in `wurda-alphabet`
- `wurda-morphology`: `docs/spec.md`, `docs/class-census.md`, `docs/comparison-report.md`, and `docs/decisions.md` in `wurda-morphology`
- `wurda-lexicon`: `docs/spec.md` and `docs/decisions.md` in `wurda-lexicon`
- `wurda-prosody`: `docs/spec.md` and `docs/decisions.md` in `wurda-prosody`
- `wurda-voice`: `docs/spec.md`, `docs/decisions.md`, `docs/pronunciation-report.md`, and `ATTRIBUTION.md` in `wurda-voice`
- `wurda-lexicon-data`: `README.md`, `CONTRIBUTING.md`, `docs/decisions.md`, and `docs/release-checklist.md` in `wurda-lexicon-data`
- `wurda-inscriptions`: `README.md`, `CONTRIBUTING.md`, `ATTRIBUTION.md`, and `docs/` in `wurda-inscriptions`
