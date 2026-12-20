# Wurda v0.3.0 Release Notes

Wurda `0.3.0` is a minor release adding attested-only search, `Core::attests`, inscriptions release verification in `verify_release_pack`, WebAssembly inscription calls in `wurda-wasm`, and a smaller crates.io package (`include` list cutting the `.crate` archive from 288,037 B in `0.2.0` to about 137 KB).

Engine crates (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, `wurda-lexicon-builder`, `wurda-prosody`) stay at `0.1.0`. The signed Proto-Germanic lexicon pack stays at [`2026.10.01-1`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-1), and the signed inscriptions pack stays at [`wurda-inscriptions` `2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1) (both signed with key ID `92C302CDDA0F3753`). `wurda/wasm` (`wurda-wasm`) remains `publish = false` and unpublished.

## What Changed

- **Attested-only search:** Adds `SearchRequest.attested_only` (`#[serde(default)]`) and CLI `wurda search --attested-only` (query optional when `--attested-only` is passed) to list or filter entries attested in the loaded inscriptions pack.
- **`Core::attests(id_or_lemma, language)`:** Moves full attestation lookup (entry metadata, label, accepted attestations, and attribution source) into the SDK facade. `wurda attests` now calls `Core::attests`.
- **Inscriptions release verification:** Extends `wurda::release::verify_release_pack` to verify both lexicon (`WURDAPK\0`) and inscriptions (`WURDAIP\0`) releases against `BUILTIN_RELEASE_PUBKEY`, rejecting manifest `kind` mismatches and unsupported format majors.
- **WebAssembly inscription calls:** Updates the unpublished `wasm/` (`wurda-wasm`) crate with optional inscriptions pack loading in `new Wurda(packs, inscriptions_pack)`, `Wurda.withInscriptions(packs, inscriptions_pack)`, `attestations(id_or_lemma)`, `inscription(id_or_signum)`, and `attested_only` in `SearchRequest` (plus `schemas/cli/requests.schema.json` and `wasm/types.d.ts`).
- **Smaller `.crate` package:** Replaces `exclude` with an explicit `include` list in `Cargo.toml` (`/src/**`, `/docs/wurda-release.pub`, `/README.md`, `/LICENSE`, `/CHANGELOG.md`), excluding tests, mdBook docs, benches, examples, and `wasm/`.

## Breaking changes

`cargo-semver-checks` against `0.2.0` (default features and `--features cli`) reported 1 failing check (`constructible_struct_adds_field`, 207 of 208 checks passing):

- `SearchRequest` (`src/types.rs`): added `attested_only`

Because `0.x` minor bumps allow breaking changes, this release is `0.3.0` instead of `0.2.1`. Callers constructing `SearchRequest` with `SearchRequest::new(...)` or deserializing JSON (`#[serde(default)]`) are unaffected.

The CLI `--json` envelope (`format: 1`) stays backwards-compatible. Comparing `0.2.0` and `0.3.0` on the released packs (`2026.10.01-1` + `2026.12.20-1`) for `entry`, `forms`, `search`, and `attests` across `harjaz`, `wulfaz`, `farnōną`, and `sa` shows only `"wurda": "0.2.0"` -> `"0.3.0"`.

## Example Output (`2026.10.01-1` + `2026.12.20-1` Packs)

### `wurda search --attested-only` (first 10 of 20 shown; 75 total with `--limit 100`)

```txt
after        gem-pro/after-2        adposition                        after, behind                                                                                   attested
alhs         gem-pro/alhs-1         noun, masculine, root-s stem      shelter; building                                                                               attested
aljamarkiz   gem-pro/aljamarkiz-1   adjective, i-stem                 foreign (literally, “other-borderland-ed”)                                                      attested
aljaz        gem-pro/aljaz-1        determiner, ja-stem               other, another, else                                                                            attested
alu          gem-pro/alu-1          noun, neuter, u-stem              beer, ale                                                                                       attested
an           gem-pro/an-1           adverb                            on, onto                                                                                        attested
ansuz        gem-pro/ansuz-1        noun, masculine, u-stem           deity, god                                                                                      attested
Anulô        gem-pro/anulo-1        proper noun, masculine, an-stem   a male given name                                                                               attested
arbijô       gem-pro/arbijo-1       noun, masculine, an-stem          heir                                                                                            attested
arbiją       gem-pro/arbija-1       noun, neuter, ja-stem             heritage, inheritance                                                                           attested
```

### `wurda attests harjaz`

```txt
harjaz  noun, "army; army leader; commander; warrior"  attested
  DR 207    comb, Vimose, Fyn, Denmark        Proto-Norse period, ca 160 (Imer 2007)        harja
  Bo KJ73   runestone, Rö, Bohuslän, Sweden   Proto-Norse period, 160–375/400 (Imer 2007)   in swabaharjaz
Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas
```

## Install

From crates.io:

```sh
cargo install wurda --version 0.3.0 --features cli
```

Include `--features authoring` for `data install`, `build lexicon`, `build inscriptions`, `validate`, `diff`, `sign`, `verify`, and `vectors`.

Or install prebuilt binaries (built with `cli` and `authoring` features) using the GitHub Release installers (`wurda-installer.sh` or `wurda-installer.ps1`) for `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, and `x86_64-pc-windows-msvc`.

Data packs:

- Lexicon pack: download `wurda-lexicon-gem-pro-2026.10.01-1.wpk` and its `.minisig` from [`wurda-lexicon-data` `2026.10.01-1`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-1).
- Inscriptions pack: download `wurda-inscriptions-2026.12.20-1.wpk` and its `.minisig` from [`wurda-inscriptions` `2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1).

```sh
wurda data install wurda-lexicon-gem-pro-2026.10.01-1.wpk
wurda data install wurda-inscriptions-2026.12.20-1.wpk
```
