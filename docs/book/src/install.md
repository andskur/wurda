# Installation and Data Packs

## Installing the CLI

From crates.io:

```sh
cargo install wurda --features cli --locked
```

Prebuilt binaries for macOS, Linux, and Windows are also attached to each [GitHub Release](https://github.com/wurdanet/wurda/releases).

## Building from Source

Engine dependencies resolve from `crates.io`:

```sh
git clone https://github.com/wurdanet/wurda.git
cd wurda

# Build the user CLI (`search`, `entry`, `forms`, `analyse`, `alliterate`, `rhyme`, `attests`, `inscription`, `write`, `read`, `translit`, `scripts`, `profiles`, `info`, `data install`)
cargo build --release --features cli

# Build the full CLI including authoring, signing, and conformance subcommands
cargo build --release --features authoring
```

Built binaries are written to `target/release/wurda`.

## Library-Only and WebAssembly Usage

With default features (`default = []`), `wurda` compiles only the pure-Rust SDK library with zero CLI, terminal, filesystem, network, or clock dependencies:

```sh
cargo check --no-default-features --target wasm32-unknown-unknown
```

Pass pack and rule-pack bytes directly into `Core::open` or `Core::open_builtin` via `CoreConfig`.

## Obtaining and Loading Data Packs (`.wpk`)

The `wurda` CLI makes no network calls.

### Pack Discovery Order

1. `--pack <FILE>` (repeatable): loads the exact `.wpk` file(s) given on the command line and bypasses directory scanning.
2. `--data <DIR>`: scans the specified directory for `.wpk` files in deterministic sorted order.
3. `WURDA_DATA`: environment variable pointing to a data directory when `--data` is omitted.
4. Platform default data directory:
   - Linux: `~/.local/share/wurda`
   - macOS: `~/Library/Application Support/wurda`
   - Windows: `%APPDATA%\wurda`

Runic and metadata commands (`write` on text, `translit`, `scripts`, `profiles`, `info`, and `read --pairing none`) also work without any installed pack using the rules compiled into `wurda-alphabet` and `wurda-morphology`.

### Signature Verification

The v0.1 production Ed25519 release public key (Key ID `92C302CDDA0F3753`, see [docs/wurda-release.pub](https://github.com/wurdanet/wurda/blob/main/docs/wurda-release.pub)) is embedded in the CLI as `BUILTIN_RELEASE_PUBKEY`:

- Packs and release manifests accompanied by a `.minisig` signature are verified automatically against the embedded release key without passing `--pubkey`.
- Any pack with a `.minisig` that fails verification against the embedded key is rejected with exit code `6`.
- For non-release keys (such as local test keys), pass `wurda verify <FILE> --pubkey <FILE>` (available with `--features authoring` or the prebuilt release binaries).
- Unsigned development or preview `.wpk` packs (with no sibling `.minisig`) load and install with an informational warning on stderr (suppressed by `-q` / `--quiet`).

### Obtaining a Pack or Building a Preview Pack

Download the signed Proto-Germanic lexicon pack and its `.minisig` from [`2026.10.01-3`](https://github.com/wurdanet/wurda-lexicon-data/releases/tag/2026.10.01-3) in `wurda-lexicon-data` (`Latest`), and optionally the signed Proto-Norse inscriptions pack from [`2026.12.20-1`](https://github.com/wurdanet/wurda-inscriptions/releases/tag/2026.12.20-1) (`Latest`), continental inscriptions from [`2026.12.25-1`](https://github.com/wurdanet/wurda-inscriptions-continental/releases/tag/2026.12.25-1) in `wurda-inscriptions-continental`, and the five Old Norse, Old Gutnish, Viking Age, medieval, and Gotland medieval packs (`2026.12.25-4`), all verified automatically against the embedded key `92C302CDDA0F3753`:

```sh
# Proto-Germanic lexicon, Proto-Norse inscriptions, and continental inscriptions
curl -fLO https://github.com/wurdanet/wurda-lexicon-data/releases/download/2026.10.01-3/wurda-lexicon-gem-pro-2026.10.01-3.wpk
curl -fLO https://github.com/wurdanet/wurda-lexicon-data/releases/download/2026.10.01-3/wurda-lexicon-gem-pro-2026.10.01-3.wpk.minisig
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk.minisig
curl -fLO https://github.com/wurdanet/wurda-inscriptions-continental/releases/download/2026.12.25-1/wurda-inscriptions-continental-2026.12.25-1.wpk
curl -fLO https://github.com/wurdanet/wurda-inscriptions-continental/releases/download/2026.12.25-1/wurda-inscriptions-continental-2026.12.25-1.wpk.minisig

# Old Norse lexicon, Old Gutnish word list, and Viking Age / medieval / Gotland inscriptions
curl -fLO https://github.com/wurdanet/wurda-lexicon-data/releases/download/non-2026.12.25-4/wurda-lexicon-non-2026.12.25-4.wpk
curl -fLO https://github.com/wurdanet/wurda-lexicon-data/releases/download/non-2026.12.25-4/wurda-lexicon-non-2026.12.25-4.wpk.minisig
curl -fLO https://github.com/wurdanet/wurda-lexicon-data/releases/download/gmq-ogt-2026.12.25-4/wurda-lexicon-gmq-ogt-2026.12.25-4.wpk
curl -fLO https://github.com/wurdanet/wurda-lexicon-data/releases/download/gmq-ogt-2026.12.25-4/wurda-lexicon-gmq-ogt-2026.12.25-4.wpk.minisig
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/viking-age-2026.12.25-4/wurda-inscriptions-viking-age-2026.12.25-4.wpk
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/viking-age-2026.12.25-4/wurda-inscriptions-viking-age-2026.12.25-4.wpk.minisig
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/medieval-2026.12.25-4/wurda-inscriptions-medieval-2026.12.25-4.wpk
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/medieval-2026.12.25-4/wurda-inscriptions-medieval-2026.12.25-4.wpk.minisig
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/gotland-medieval-2026.12.25-4/wurda-inscriptions-gotland-medieval-2026.12.25-4.wpk
curl -fLO https://github.com/wurdanet/wurda-inscriptions/releases/download/gotland-medieval-2026.12.25-4/wurda-inscriptions-gotland-medieval-2026.12.25-4.wpk.minisig
```

Then install the packs (each `.minisig` must sit next to its `.wpk`):

```sh
wurda data install wurda-lexicon-gem-pro-2026.10.01-3.wpk
wurda data install wurda-inscriptions-2026.12.20-1.wpk
wurda data install wurda-inscriptions-continental-2026.12.25-1.wpk
wurda data install wurda-lexicon-non-2026.12.25-4.wpk
wurda data install wurda-lexicon-gmq-ogt-2026.12.25-4.wpk
wurda data install wurda-inscriptions-viking-age-2026.12.25-4.wpk
wurda data install wurda-inscriptions-medieval-2026.12.25-4.wpk
wurda data install wurda-inscriptions-gotland-medieval-2026.12.25-4.wpk
```

`wurda data install` is included in the normal `--features cli` build and also accepts `pronunciation-<lang>.json` (and optional `pronunciation-hints-<lang>.json`) files.

## Installing the Voice Pack

The normal prebuilt download does not include `wurda speak`. Offline speech synthesis (`wurda speak`) needs `cargo install wurda --features speak` and a one-time voice pack download (about 834 MB for the FP32 reference pack `2026.12.3`). Building with `--features speak` fetches prebuilt ONNX Runtime binaries at build time via `ort-sys` `download-binaries`. It does not work on Intel Macs (`x86_64-apple-darwin`) without supplying your own ONNX Runtime via `ORT_LIB_PATH`. On Linux, linking the prebuilt ONNX Runtime static library needs GCC 13 or newer (`libstdc++` symbols such as `_M_replace_cold` and `__cxa_call_terminate`); Ubuntu 24.04 works, while Debian bookworm (GCC 12) does not. Wurda never downloads the voice pack automatically:

```sh
wurda data install-voice --manifest https://github.com/wurdanet/wurda-voice/releases/download/voice-free-man-2-2026.12.3/manifest.json
# or from a local copy:
wurda data install-voice --from-dir /path/to/voice-pack
```

Remote installs accept `https://` URLs only, verify the minisign signature on `manifest.json`, verify `Content-Range` when resuming `.part` files, check the size and SHA-256 hash of every file, write a `<pack>.verified.json` record next to the pack, print the full synthetic-voice notice, and swap the staged directory into place (two renames with rollback on failure). Local unsigned packs are rejected unless `--allow-unsigned` is passed. Run `wurda data verify-voice` to force a full check later, or `wurda data clear-voice-cache` to empty saved audio files from the system cache folder (`wurda/speak`, override with `WURDA_CACHE`). See [Pronunciation and Speech](voice.md) for limits and licences.

Manual fallback: copy each `.wpk` file and its `.minisig` file directly into the platform data directory (`~/.local/share/wurda` on Linux, `~/Library/Application Support/wurda` on macOS, `%APPDATA%\wurda` on Windows), or into the directory named by `WURDA_DATA`.

To build a local preview pack from the included test fixture subset (`tests/fixture/`, requires `--features authoring`):

1. Compress `tests/fixture/gem-pro-subset.jsonl` via `wurda data extract` (from a `.jsonl.gz`) or standard `zstd`.
2. Update `extract_sha256` in a working copy of `tests/fixture/config/build.toml` to match the compressed `.jsonl.zst` SHA-256.
3. Run `wurda build lexicon --config path/to/build.toml --preview --data-version 2026.10.01-1 --build-date 2026-10-30 --out dist/`.
4. This produces `dist/wurda-lexicon-gem-pro-2026.10.01-1.wpk`; install it with `wurda data install` or pass `--pack dist/wurda-lexicon-gem-pro-2026.10.01-1.wpk`.
