# Wurda Swift FFI (`wurda-ffi`)

This crate exposes `wurda::Core`, `verify_release_pack`, and `verify_pack_signature` to Apple platforms through UniFFI `0.33.0` (proc-macros, no UDL). It is private (`publish = false`) and backs the public Swift package `wurdanet/wurda-swift`.

## Slices and Minimum OS Versions

| Slice | Rust target(s) | Minimum OS |
| --- | --- | --- |
| iOS device | `aarch64-apple-ios` | iOS 16.0 |
| iOS simulator | `aarch64-apple-ios-sim` + `x86_64-apple-ios` (`lipo`) | iOS 16.0 |
| macOS | `aarch64-apple-darwin` + `x86_64-apple-darwin` (`lipo`) | macOS 13.0 |
| watchOS device | `aarch64-apple-watchos` | watchOS 27.0 |
| watchOS simulator | `aarch64-apple-watchos-sim` | watchOS 27.0 |

### watchOS arm64-only decision

Stable Rust ships `aarch64-apple-watchos` and `aarch64-apple-watchos-sim`, and does not ship `arm64_32-apple-watchos`. No nightly toolchain is used.

In Xcode 27.2's `watchOSDevice.xcspec` (`XCBuild.framework` / `SwiftBuild.framework`), `arm64_32` has `DeploymentTargetRange = ( "0", "27" )`. Apps targeting watchOS 26 or earlier must include both `arm64` and `arm64_32` slices to pass App Store validation (`ITMS-90733`). Starting with watchOS 27, Apple dropped the remaining `arm64_32` watches (Series 8, SE 2nd gen, Ultra 1st gen), leaving only native `arm64` watches (Series 9 and newer, SE 3, Ultra 2 and newer).

## Building Locally

```sh
./swift/scripts/build-xcframework.sh
```

The script builds all seven Rust targets in release mode, runs `uniffi-bindgen` for Swift, combines the simulator and macOS universal slices with `lipo`, produces `WurdaFFI.xcframework` with `xcodebuild -create-xcframework`, zips it to `WurdaFFI.xcframework.zip`, and writes `WurdaFFI.xcframework.zip.sha256` with the SwiftPM checksum.
