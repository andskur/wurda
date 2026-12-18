# Architecture

Wurda separates pure linguistic computation from host I/O and release tooling:

1. **Engines (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`)**:
   - Compiled-in rule/table data by default, or byte buffers handed in at runtime.
   - Zero filesystem, network, clock, randomness, or `unsafe` access.
   - Deterministic integer scoring and stable output ordering across platforms.
2. **SDK Facade (`wurda::Core`)**:
   - Owns loaded lexicon packs, Alphabet, and Morphology behind an immutable `Arc<CoreInner>`.
   - Connects `wurda_alphabet::Lexicon` to `wurda_lexicon::Pack` via `PackLexiconAdapter` so runic reading ranks exact inscription/lemma/form hits above unverified guesses.
   - Merges syncretic morphological slots on lemma/form hits, enforces input limits upfront, attaches `Label`s, and maps all engine errors into `WurdaError`.
3. **Command-Line Interface (`wurda`, feature `cli` / `authoring`)**:
   - Discovers and verifies `.wpk` packs from `--pack`, `--data`, `WURDA_DATA`, or the platform data folder.
   - Formats human terminal tables/traces or the canonical `--json` envelope validated by [envelope.schema.json](../../../schemas/cli/envelope.schema.json).
   - Provides authoring, release signing/verification, and byte-exact conformance vector tools behind `authoring`.

## Further Design Documents

- [High-Level Architecture](../../architecture.md): system diagram, milestones, and engine responsibilities.
- [SDK and CLI Specification](../../spec.md): detailed API surface, CLI behavior, and conformance vector format.
- [Release Signing](../../signing.md): offline key handling, draft release workflow, and `next_key` rotation.
- [Decision Log](../../decisions.md): architectural and CLI conformance decisions recorded during development.
