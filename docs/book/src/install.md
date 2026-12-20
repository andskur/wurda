# Installation and Data Packs

## Building from Source

Engine dependencies resolve from `crates.io`:

```sh
git clone https://github.com/andskur/wurda.git
cd wurda

# Build the user CLI (`search`, `entry`, `forms`, `analyse`, `alliterate`, `rhyme`, `attests`, `inscription`, `write`, `read`, `translit`, `scripts`, `profiles`, `info`)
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

The v0.1 production Ed25519 release public key (Key ID `92C302CDDA0F3753`, see [docs/wurda-release.pub](https://github.com/andskur/wurda/blob/main/docs/wurda-release.pub)) is embedded in the CLI as `BUILTIN_RELEASE_PUBKEY`:

- Packs and release manifests accompanied by a `.minisig` signature are verified automatically against the embedded release key without passing `--pubkey`.
- Any pack with a `.minisig` that fails verification against the embedded key is rejected with exit code `6`.
- For non-release keys (such as local test keys), pass `wurda verify <FILE> --pubkey <FILE>`.
- Unsigned development or preview `.wpk` packs (with no sibling `.minisig`) load and install with an informational warning on stderr (suppressed by `-q` / `--quiet`).

### Obtaining a Pack or Building a Preview Pack

Download the signed Proto-Germanic lexicon pack from [`2026.10.01-1`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-1) in `wurda-lexicon-data` (`4,713,081 B` format `2.0` `.wpk`, verified automatically against the embedded key `92C302CDDA0F3753`), and optionally the signed Proto-Norse inscriptions pack from [`2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1) in `wurda-inscriptions` (`213,032 B` format `1.0` `.wpk`, verified against the same embedded key), or build a local preview pack from `tests/fixture/` (or your own `wurda-lexicon-data` checkout) with `wurda build lexicon --preview`.

Once you have the `.wpk` and `.minisig` files:

```sh
wurda data install path/to/wurda-lexicon-gem-pro-2026.10.01-1.wpk
wurda data install path/to/wurda-inscriptions-2026.12.20-1.wpk
```

To build a local preview pack from the included test fixture subset (`tests/fixture/`):

1. Compress `tests/fixture/gem-pro-subset.jsonl` via `wurda data extract` (from a `.jsonl.gz`) or standard `zstd`.
2. Update `extract_sha256` in a working copy of `tests/fixture/config/build.toml` to match the compressed `.jsonl.zst` SHA-256.
3. Run `wurda build lexicon --config path/to/build.toml --preview --data-version 2026.10.01-1 --build-date 2026-10-30 --out dist/`.
4. This produces `dist/wurda-lexicon-gem-pro-2026.10.01-1.wpk`; install it with `wurda data install` or pass `--pack dist/wurda-lexicon-gem-pro-2026.10.01-1.wpk`.
