# Installation and Data Packs

## Building from Source

`Cargo.toml` resolves the three engine crates via sibling path dependencies (`../wurda-alphabet`, `../wurda-morphology`, and `../wurda-lexicon`). Clone `wurda` alongside those three sibling repositories in the same parent directory and check out the commits pinned in [ci.yml](https://github.com/andskur/wurda/blob/main/.github/workflows/ci.yml) before building:

```sh
git clone https://github.com/andskur/wurda.git
git clone https://github.com/andskur/wurda-alphabet.git
git clone https://github.com/andskur/wurda-morphology.git
git clone https://github.com/andskur/wurda-lexicon.git
git -C wurda-alphabet checkout 42e0f0626bdbb77fb8cfcdc4acdabec7fa03d798
git -C wurda-morphology checkout b5c0bd341cb14ff15b9c8aaf7032fae7e81b07f4
git -C wurda-lexicon checkout 518d7b8a7b71d2400a3bc8f22574472910cd23bf
cd wurda

# Build the user CLI (`search`, `entry`, `forms`, `analyse`, `write`, `read`, `translit`, `scripts`, `profiles`, `info`)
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

The `wurda` CLI makes no network calls in v0.1.

### Pack Discovery Order

1. `--pack <FILE>` (repeatable): loads the exact `.wpk` file(s) given on the command line and bypasses directory scanning.
2. `--data <DIR>`: scans the specified directory for `.wpk` files in deterministic sorted order.
3. `WURDA_DATA`: environment variable pointing to a data directory when `--data` is omitted.
4. Platform default data directory:
   - Linux: `~/.local/share/wurda`
   - macOS: `~/Library/Application Support/wurda`
   - Windows: `%APPDATA%\wurda`

Runic and metadata commands (`write` on text, `translit`, `scripts`, `profiles`, `info`, and `read --pairing none`) also work without any installed pack using the rules compiled into `wurda-alphabet` and `wurda-morphology`.

### Signature Verification Status in v0.1 Pre-Releases

Production release public-key embedding (`BUILTIN_RELEASE_PUBKEY`) is currently `None` pending final key rotation before the v0.1 release. Therefore:

- If a `.minisig` signature file sits next to a `.wpk` in `--data` or is passed to `wurda data install`, the CLI refuses to load or install it (exit code `6`) because no built-in key is embedded to verify it yet.
- For signed artifacts today, verify explicitly with `wurda verify <FILE> --pubkey <FILE>`.
- Unsigned development or preview `.wpk` packs (with no sibling `.minisig`) load and install with an informational warning on stderr (suppressed by `-q` / `--quiet`).

### Obtaining a Pack or Building a Preview Pack

No signed production lexicon pack release is published yet. Currently there is only the unsigned draft tag [`v2026.10.01-1-draft`](https://github.com/andskur/wurda-lexicon-data/releases/tag/v2026.10.01-1-draft) in `wurda-lexicon-data`, alongside building a local preview pack from `tests/fixture/` (or your own `wurda-lexicon-data` checkout) with `wurda build lexicon --preview`.

Once you have a built or draft `.wpk` file:

```sh
wurda data install path/to/wurda-lexicon-gem-pro-2026.10.01-1.wpk
```

To build a local preview pack from the included test fixture subset (`tests/fixture/`):

1. Compress `tests/fixture/gem-pro-subset.jsonl` via `wurda data extract` (from a `.jsonl.gz`) or standard `zstd`.
2. Update `extract_sha256` in a working copy of `tests/fixture/config/build.toml` to match the compressed `.jsonl.zst` SHA-256.
3. Run `wurda build lexicon --config path/to/build.toml --preview --data-version 2026.10.01-1 --build-date 2026-10-30 --out dist/`.
4. This produces `dist/wurda-lexicon-gem-pro-2026.10.01-1.wpk`; install it with `wurda data install` or pass `--pack dist/wurda-lexicon-gem-pro-2026.10.01-1.wpk`.
