# Swift Package

Wurda builds native Apple platform binaries via the unpublished UniFFI crate `wurda-ffi` in `swift/`, attaching `WurdaFFI.xcframework.zip` and its SHA-256 checksum to each `wurda` GitHub Release. The Swift package wrapper is being published separately in [`wurdanet/wurda-swift`](https://github.com/wurdanet/wurda-swift) once `v0.4.1` is live.

## Supported Platforms and Slices

| Slice | Rust target(s) | Minimum OS |
| --- | --- | --- |
| iOS device | `aarch64-apple-ios` | iOS 16.0 |
| iOS simulator | `aarch64-apple-ios-sim` + `x86_64-apple-ios` | iOS 16.0 |
| macOS | `aarch64-apple-darwin` + `x86_64-apple-darwin` | macOS 13.0 |
| watchOS device | `aarch64-apple-watchos` | watchOS 27.0 |
| watchOS simulator | `aarch64-apple-watchos-sim` | watchOS 27.0 |

### Why watchOS starts at 27.0

Stable Rust ships `aarch64-apple-watchos` and `aarch64-apple-watchos-sim` and does not ship `arm64_32-apple-watchos`. No nightly toolchain is used.

In Xcode 27's `watchOSDevice.xcspec` (`XCBuild.framework` / `SwiftBuild.framework`), `arm64_32` carries `DeploymentTargetRange = ( "0", "27" )`. Apps targeting watchOS 26 or earlier must include `arm64_32`. Starting with watchOS 27.0, Apple dropped the remaining `arm64_32` watches (Series 8, SE 2nd gen, and Ultra 1st gen), so standard watchOS 27.0+ builds require only `arm64`.

## Architecture

- UniFFI `0.33.0` proc-macros (no UDL) export one `WurdaCore` object plus `verify_release` and `verify_pack`.
- Requests and responses cross the boundary as canonical JSON strings via `wurda::bindings::call`, the same dispatcher used by `wurda-wasm`. No core type in `wurda` carries UniFFI annotations.

## Planned Swift Package

The companion Swift package (`wurdanet/wurda-swift`) is released separately after `wurda v0.4.1` attaches `WurdaFFI.xcframework.zip` and `WurdaFFI.xcframework.zip.sha256` to GitHub Releases. Until `wurdanet/wurda-swift` publishes its `0.4.1` release, build the XCFramework locally from this repository:

```sh
./swift/scripts/build-xcframework.sh
```

The script outputs `WurdaFFI.xcframework`, `WurdaFFI.xcframework.zip`, `WurdaFFI.xcframework.zip.sha256`, and `bindings/wurda_ffi.swift` (checked in CI against `swift/generated/wurda_ffi.swift`).

## Data Packs and Verification

Neither `wurda` nor its Apple bindings ship data files. Supply the signed `.wpk` pack and its sibling `.minisig` file at runtime, and verify detached signatures against the built-in Ed25519 release public key (`92C302CDDA0F3753`) via `verify_pack` or `verify_release` before calling `WurdaCore::open`.

## Licences and Attribution

- Code (`wurda` and `wurda-swift`): MPL-2.0.
- Lexicon pack: CC BY-SA 4.0 (`English Wiktionary contributors via kaikki.org (wiktextract; Tatu Ylonen, LREC 2022) and Wurda contributors, CC BY-SA 4.0`).
- Inscriptions pack: ODbL-1.0 AND DbCL-1.0 (`Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas`).

See [Attribution and Licences](attribution-and-licenses.md) for full details.
