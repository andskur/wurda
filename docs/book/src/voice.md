# Pronunciation and Speech (`wurda-voice`)

Wurda can pronounce and speak Proto-Germanic (`gem-pro`), Old Norse (`non`), Gothic (`got`), Old English (`ang`), and Old Frisian (`ofs`).

## Limits to know first

- **Reconstructed:** No recordings of these historical languages exist. Every pronunciation is labelled `reconstructed`, including attested words.
- **Not checked by a specialist:** The rule tables, word hints, and Wiktionary-derived spoken forms have not been reviewed by a historical linguist.
- **Made by a computer:** Speech is generated offline by Kokoro 82M (`em_alex`), WavLM (6 layers), and kNN-VC using Thorsten-Voice 2022.10 recordings. Thorsten Müller has not endorsed this project.
- **No guessing:** When spelling does not decide a sound (for example, unmacroned Old Frisian headwords or undotted Old English `c`/`g` beside front vowels), `wurda pronounce` returns no answer with the reason, and `wurda speak` speaks nothing.

## Commands

### `wurda pronounce TEXT [--lang CODE]`

Converts a word, inflected form, or line into reconstructed phonetic spelling (IPA):

```sh
wurda pronounce ulfr --lang non
# ulfr   /ˈulvr̩/   reconstructed, by rule: f between voiced sounds is v; r after a consonant is a syllable

wurda pronounce "Deyr fé, deyja frændr" --lang non --json
```

When `pronunciation-<lang>.json` (and optional `pronunciation-hints-<lang>.json`) is installed in the Wurda data directory, Wiktionary is checked first and shown as the origin (`from Wiktionary`). Otherwise `wurda-pronounce` applies its cited rules (`by rule`). Old Norse spoken forms always follow the c. 1200 rule set.

### `wurda speak TEXT [--lang CODE] [--out FILE] [--ipa]`

Generates offline 16 kHz mono 16-bit PCM speech:

```sh
wurda speak ulfr --lang non
wurda speak "Deyr fé, deyja frændr" --lang non --out line.wav
wurda speak "wˈulɸɑz" --ipa --out wolf.wav
```

- Requires the `speak` Cargo feature (`cargo install wurda --features speak` or the speaking build).
- Never downloads the voice pack automatically. If the pack is missing, `wurda speak` prints the pack size (about 834 MB for the FP32 reference pack), the destination path, and the install command.
- If any word has no answer from `wurda pronounce`, `wurda speak` names that word and speaks nothing.

### Installing the voice pack

```sh
wurda data install-voice --from-dir /path/to/pack
wurda data install-voice --manifest https://<host>/manifest.json
```

Every install checks the minisign signature on `manifest.json` (against the embedded Wurda release key, or `--pubkey FILE` for offline test keys), the exact byte size, and the SHA-256 digest of every file before moving `.part` files into place. Remote HTTP downloads resume automatically with `Range` requests after a broken download.

Pronunciation JSON files (`pronunciation-<lang>.json` and optional `pronunciation-hints-<lang>.json`) install via `wurda data install <FILE>` with optional `.minisig` verification.

## Feature isolation

Neither `wurda-pronounce` nor `wurda-speak` is enabled by `default` or `bindings`, so the WebAssembly (`wurda-wasm`) and Swift (`wurda-ffi`) builds do not grow.
