# Wurda v0.4.1 Release Notes

Wurda `0.4.1` is a patch release that adds the unpublished UniFFI Swift FFI crate (`wurda-ffi`), builds and attaches `WurdaFFI.xcframework.zip` and its SHA-256 checksum to GitHub Releases for `andskur/wurda-swift`, and documents the Swift package.

Engine crates remain at `wurda-alphabet 0.1.0`, `wurda-morphology 0.2.0`, `wurda-lexicon 0.2.0`, `wurda-lexicon-builder 0.2.0`, and `wurda-prosody 0.1.0`. The signed Proto-Germanic lexicon pack remains [`2026.10.01-2`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-2) (format `2.1`, `4,733,478 B`), and the signed inscriptions pack remains [`2026.12.20-1`](https://github.com/andskur/wurda-inscriptions/releases/tag/2026.12.20-1) (both signed with key ID `92C302CDDA0F3753`). Both `wurda/wasm` (`wurda-wasm`) and `wurda/swift` (`wurda-ffi`) remain `publish = false` and unpublished on crates.io.

## What Changed

- **UniFFI Swift FFI crate (`swift/`, `wurda-ffi`):** Exports a single `WurdaCore` object (`open` and `call`) delegating to `wurda::bindings::call`, plus `verify_release` and `verify_pack`, using UniFFI `0.33.0` proc-macros with no UDL and no UniFFI annotations on core `wurda` types.
- **XCFramework build and release assets:** `swift/scripts/build-xcframework.sh` builds five stripped slices (`ios-arm64` iOS 16+, `ios-arm64_x86_64-simulator` iOS 16+, `macos-arm64_x86_64` macOS 13+, `watchos-arm64` watchOS 27.0+, and `watchos-arm64-simulator` watchOS 27.0+) using `xcode-27` (`xcrun --find strip -S`). Each `v*` tag attaches `WurdaFFI.xcframework.zip` and `WurdaFFI.xcframework.zip.sha256` alongside the 16 cargo-dist release assets.
- **CI and documentation:** Added `.github/workflows/swift.yml` (format, clippy, `cargo-deny`, generated Swift freshness diff, `<= 16,873,117 B` zip size gate, `45` conformance cases on macOS and iOS Simulator), added `docs/book/src/swift.md` to the mdBook, and removed unused `allow-git` entries from `deny.toml`.

## Compatibility

There are no breaking changes to `wurda`'s public Rust API, CLI flags, or JSON envelope (`format: 1`). Conformance vectors update only the `"wurda"` version string from `"0.4.0"` to `"0.4.1"`.

## Install and Verify

### Rust CLI

```sh
cargo install wurda --version 0.4.1 --features cli --locked

curl -fLO https://github.com/andskur/wurda-lexicon-data/releases/download/2026.10.01-2/wurda-lexicon-gem-pro-2026.10.01-2.wpk
curl -fLO https://github.com/andskur/wurda-lexicon-data/releases/download/2026.10.01-2/wurda-lexicon-gem-pro-2026.10.01-2.wpk.minisig
curl -fLO https://github.com/andskur/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk
curl -fLO https://github.com/andskur/wurda-inscriptions/releases/download/2026.12.20-1/wurda-inscriptions-2026.12.20-1.wpk.minisig

wurda data install wurda-lexicon-gem-pro-2026.10.01-2.wpk
wurda data install wurda-inscriptions-2026.12.20-1.wpk

wurda name hlewaz gastiz
```

### Swift XCFramework

`WurdaFFI.xcframework.zip` and `WurdaFFI.xcframework.zip.sha256` are attached to this GitHub Release for consumption by the companion Swift package `andskur/wurda-swift`, which is published separately once `v0.4.1` is live. See [docs/book/src/swift.md](book/src/swift.md) for slices, minimum OS versions, and local build instructions.
