# Pronunciation and Speech (`wurda-voice`)

Wurda can pronounce and speak Proto-Germanic (`gem-pro`), Old Norse (`non`), Gothic (`got`), Old English (`ang`), and Old Frisian (`ofs`).

## Limits to know first

- **Reconstructed:** No recordings of these historical languages exist. Every pronunciation is labelled `reconstructed`, including attested words.
- **Not checked by a specialist:** The rule tables, word hints, and Wiktionary-derived spoken forms have not been reviewed by a historical linguist.
- **Made by a computer:** Speech is generated offline by Kokoro 82M (`em_alex`), WavLM (6 layers), and kNN-VC using Thorsten-Voice 2022.10 recordings. Thorsten Müller has not endorsed this project or this voice, and this voice must not be used to impersonate him (CC0 4a).
- **No guessing:** When spelling does not decide a sound (for example, unmacroned Old Frisian headwords or undotted Old English `c`/`g` beside front vowels), `wurda pronounce` returns no answer with the reason (exit `3`), and `wurda speak` speaks nothing.

## Commands

### `wurda pronounce TEXT [--lang CODE]`

Converts a word, inflected form, or line into reconstructed phonetic spelling (IPA):

```sh
wurda pronounce ulfr --lang non
# ulfr   /ˈulvr̩/   reconstructed, by rule: f between voiced sounds is v; r after a consonant is a syllable

wurda pronounce "Deyr fé, deyja frændr" --lang non --json
```

When `pronunciation-<lang>.json` (and optional `pronunciation-hints-<lang>.json`) is installed in the Wurda data directory, Wiktionary is checked first and shown as the origin (`from Wiktionary (CC BY-SA 4.0)` with attribution and dump date). Otherwise `wurda-pronounce` applies its cited rules (`by rule`). Old Norse spoken forms always follow the c. 1200 rule set. If any word cannot be decided, both human and `--json` output return an error and exit `3`.

### `wurda speak TEXT [--lang CODE] [--out FILE] [--ipa] [--no-cache]`

Generates offline 16 kHz mono 16-bit PCM speech:

```sh
wurda speak ulfr --lang non
# ulfr   /ˈulvr̩/   reconstructed, computer voice

wurda speak "Deyr fé, deyja frændr" --lang non --out line.wav
wurda speak "wˈulɸɑz" --ipa --out wolf.wav
```

- Requires the `speak` Cargo feature (`cargo install wurda --features speak`). The normal prebuilt download does not include `wurda speak`.
- Building with `--features speak` fetches prebuilt ONNX Runtime binaries at build time through `ort-sys`'s `download-binaries` feature. It does not work on Intel Macs (`x86_64-apple-darwin`) without supplying your own ONNX Runtime library directory via `ORT_LIB_PATH`. For offline or reproducible builds, point `ORT_LIB_PATH` at a local ONNX Runtime library directory.
- Never downloads the voice pack automatically. If the pack is missing, `wurda speak` prints the pack size (about 834 MB for the FP32 reference pack), the destination path, and the install command.
- `wurda speak` prints one short line (`text   /ipa/   reconstructed, computer voice`), or `Wrote ...` with `--out`, and nothing with `-q`. The full synthetic-voice notice prints during `wurda data install-voice`, in `wurda speak --help`, in `--json` output (`notice` and `speaker`), in this guide, and in the voice pack files.
- Saved audio: finished WAV files are cached (up to 50 MB, oldest unused removed first) in the system cache folder under `wurda/speak` (macOS: `~/Library/Caches/wurda/speak`, Linux: `~/.cache/wurda/speak`, Windows: `%LOCALAPPDATA%\wurda\speak`, or `$WURDA_CACHE/speak`). The cache key covers the spoken IPA after language rules, word or line mode, all synthesis settings, the manifest SHA-256, the `wurda-speak` and `wurda` versions, and `ORT_LIB_PATH`. Use `--no-cache` to bypass the cache, or `wurda data clear-voice-cache` to empty it.
- Verification record: after a full check, a small `<pack>.verified.json` record sits next to the voice pack with the manifest SHA-256 and each file's size and timestamps. `wurda speak` skips re-hashing unchanged files when this record matches, and runs a full check once if it is missing or anything differs. Packs installed with 0.15.0 or 0.16.0 work without downloading again. On Windows, `wurda speak` always runs the full file check on a cache miss. Run `wurda data verify-voice` to force a full check at any time.
- If any word has no answer from `wurda pronounce`, `wurda speak` names that word and speaks nothing.

### Installing the voice pack

```sh
wurda data install-voice --manifest https://github.com/wurdanet/wurda-voice/releases/download/voice-free-man-2-2026.12.3/manifest.json
wurda data install-voice --from-dir /path/to/pack
```

Remote installs require `https://` URLs (including across redirects), enforce connect and read timeouts and strict size caps, verify the minisign signature on `manifest.json` against the embedded Wurda release key (or `--pubkey FILE` for offline test keys), verify `Content-Range` when resuming `.part` files, check every file's size and SHA-256 digest, write a `<pack>.verified.json` record next to the pack, print the full synthetic-voice notice, lock against concurrent installs, and perform a staged directory swap (two renames: old pack moved aside, staged pack moved into place, rolling back on failure) so dropped files are removed.

### Checking or clearing voice files

```sh
wurda data verify-voice
wurda data clear-voice-cache
```

`wurda data verify-voice` always runs the full signature, size, and SHA-256 check on the installed voice pack (and updates `<pack>.verified.json`). `wurda data clear-voice-cache` deletes saved WAV files from the `wurda/speak` cache folder.

Local `--from-dir` or manifest-path installs also require a `.minisig` signature unless `--allow-unsigned` is passed. Remote installs never allow unsigned manifests.

Pronunciation JSON files (`pronunciation-<lang>.json` and optional `pronunciation-hints-<lang>.json`) install via `wurda data install <FILE>` with optional `.minisig` verification.

## Licences and Attribution

- **Engine crates (`wurda-pronounce`, `wurda-speak`, `wurda`):** `MPL-2.0`.
- **Wiktionary pronunciation exports (`pronunciation-<lang>.json`):** `CC BY-SA 4.0` ([creativecommons.org/licenses/by-sa/4.0/](https://creativecommons.org/licenses/by-sa/4.0/)), extracted from English Wiktionary via `kaikki.org` (wiktextract), pinned dump `2026-10-01`. Kept separate from the engine crates and word packs.
- **Voice pack (`free-man-2`, FP32 reference pack, ~834 MB):**
  - `kokoro_d.onnx`, `kokoro_tokens.txt`, `em_alex.bin`: `Apache-2.0` (Kokoro 82M 1.0, `em_alex`).
  - `wavlm_enc6.onnx`: `CC-BY-SA-3.0` (first 6 encoder layers of Microsoft `WavLM-Large.pt`; conservative licence choice).
  - `hifigan_vocoder.onnx`: `MIT` (kNN-VC HiFi-GAN vocoder).
  - `thorsten_pool.bin`: `CC0-1.0 AND CC-BY-SA-3.0` (WavLM layer-6 frames from CC0-1.0 Thorsten-Voice Dataset 2022.10, `DOI:10.5281/zenodo.7265581`).
  - Full notices and licence texts (`ATTRIBUTION.md`, `Apache-2.0.txt`, `CC-BY-SA-3.0.txt`, `CC0-1.0.txt`, `MIT-knn-vc.txt`) are listed with flat paths, sizes, and SHA-256 digests in `manifest.json` and installed directly alongside the model files. The voice is computer-generated; Thorsten Müller has not endorsed this project or this voice, and it must not be used to impersonate him (CC0 4a).

## Feature isolation

Neither `wurda-pronounce` nor `wurda-speak` is enabled by `default` or `bindings`, so the WebAssembly (`wurda-wasm`) and Swift (`wurda-ffi`) builds do not grow.
