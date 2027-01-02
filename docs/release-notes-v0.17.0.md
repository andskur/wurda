# Wurda 0.17.0 (2027-01-02)

This release makes `wurda speak` faster and quieter without changing the voice pack or the sound.

Updates `wurda-speak` to `0.2.0`. Core crates remain at `wurda-alphabet 0.6.0`, `wurda-morphology 0.6.0`, `wurda-lexicon 0.9.0`, `wurda-lexicon-builder 0.9.0`, `wurda-prosody 0.3.0`, and `wurda-pronounce 0.1.0`.

## Highlights

- **Verification record:** `wurda data install-voice` and `wurda data verify-voice` write `<pack>.verified.json` next to the voice pack with the manifest SHA-256 and each file's size and timestamps. `wurda speak` skips re-hashing unchanged files when this record matches, and loads the three ONNX models and speaker pool in parallel. Missing or changed records trigger a full check automatically, so packs installed with 0.15.0 or 0.16.0 work without downloading again. On Windows, `wurda speak` always runs the full file check on a cache miss.
- **Saved audio cache:** finished WAV files are saved in the system cache folder under `wurda/speak` (up to 50 MB, oldest unused removed first; override with `WURDA_CACHE`). Pass `--no-cache` to bypass it, or run `wurda data clear-voice-cache` to empty it.
- **Quieter output:** `wurda speak` prints one short line (`ulfr   /ˈulvr̩/   reconstructed, computer voice`), `Wrote ...` with `--out`, and nothing with `-q`. The full synthetic-voice notice (including credit to Thorsten Müller and the non-endorsement notice) stays in `wurda data install-voice`, `wurda speak --help`, `--json` output, the guide, and the voice pack files.
- **Small fixes:** `wurda speak` skips loading `.wpk` packs, the disabled-feature error points to `cargo install wurda --features speak` (and `ORT_LIB_PATH` for Intel Macs), and the install lock file is no longer unlinked on drop.

## Install

```sh
cargo install wurda --features speak --locked
```

On Intel Macs (`x86_64-apple-darwin`), supply your own ONNX Runtime via `ORT_LIB_PATH`. On Linux, building with `--features speak` requires GCC 13 or newer (Ubuntu 24.04 works).
