# wurda v0.15.0

This release adds pronunciation (`wurda pronounce`), optional offline speech (`wurda speak`), and verified voice-pack installation (`wurda data install-voice`) powered by the new `wurda-pronounce 0.1.0` and `wurda-speak 0.1.0` crates and `wurda-alphabet 0.7.0`.

## Highlights

- `wurda pronounce TEXT [--lang]` converts words, inflected forms, and lines in Proto-Germanic (`gem-pro`), Old Norse (`non`), Gothic (`got`), Old English (`ang`), and Old Frisian (`ofs`) into reconstructed phonetic spelling (IPA) with rule traces. When optional `pronunciation-<lang>.json` files are installed, Wiktionary pronunciations are shown with CC BY-SA 4.0 attribution. When spelling does not decide a sound (for example unmarked Old Frisian vowel length), Wurda returns no answer and the reason instead of guessing.
- `wurda speak TEXT [--lang] [--out FILE]` (and `--ipa`) synthesizes offline 16 kHz mono WAV audio using the approved FP32 voice pack `free-man-2` (`2026.12.3`, about 834 MB).
- `wurda data install-voice` installs the voice pack over HTTPS only, verifies the minisign signature on `manifest.json`, checks `Content-Range` on resume, checks the size and SHA-256 hash of every file (including `ATTRIBUTION.md` and the four licence texts), and uses an OS-backed install lock so interrupted downloads resume without manual lock cleanup.
- `wurda data install` accepts `pronunciation-<lang>.json` and `pronunciation-hints-<lang>.json`.
- Voice pack downloads use `native-tls` with the platform certificate verifier (`RootCerts::PlatformVerifier`) on `ureq 3.6`.

## Important limits and platform notes

- The normal prebuilt download does not include `wurda speak`. To enable speaking, run `cargo install wurda --features speak --locked` and then install the voice pack manually with:

  ```sh
  wurda data install-voice --manifest https://github.com/andskur/wurda-voice/releases/download/voice-free-man-2-2026.12.3/manifest.json
  ```

- `wurda speak` does not work on Intel Macs (`x86_64-apple-darwin`) without supplying your own ONNX Runtime via `ORT_LIB_PATH`.
- On Linux, building with `--features speak` links the prebuilt ONNX Runtime static library and requires GCC 13 or newer (newer `libstdc++` symbols such as `_M_replace_cold` and `__cxa_call_terminate`). Ubuntu 24.04 works; Debian bookworm (GCC 12) does not.
- Every pronunciation and recording is labelled reconstructed. No specialist has checked them.
- The voice is made by a computer (Kokoro 82M `em_alex`, kNN-VC with 6-layer WavLM, and HiFi-GAN) using speech features from Thorsten-Voice Dataset 2022.10 (CC0). Thorsten Müller has not endorsed this project or this voice, and the voice must not be used to impersonate him.
- Audio output is bit-identical for the same program build on the same machine, not guaranteed across different builds.

## Published artifacts

- Voice pack (`2026.12.3`, 834,236,464 B, 11 flat files + manifest + signature): <https://github.com/andskur/wurda-voice/releases/tag/voice-free-man-2-2026.12.3>
- Pronunciation data (`pronunciation-2026.12.30-1`): <https://github.com/andskur/wurda-lexicon-data/releases/tag/pronunciation-2026.12.30-1>
- Crates: `wurda 0.15.0`, `wurda-pronounce 0.1.0` (using `wurda-alphabet 0.7.0`), `wurda-speak 0.1.0`.
- Core crates unchanged directly by `wurda`: `wurda-alphabet 0.6.0`, `wurda-morphology 0.6.0`, `wurda-lexicon 0.9.0`, `wurda-lexicon-builder 0.9.0`, `wurda-prosody 0.3.0`.
