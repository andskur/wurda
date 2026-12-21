# Swift Package

Wurda provides native Apple platform bindings through the public Swift package [`andskur/wurda-swift`](https://github.com/andskur/wurda-swift), backed by the unpublished UniFFI crate `wurda-ffi` in `swift/` and the `WurdaFFI.xcframework.zip` release asset attached to each `wurda` GitHub Release.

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
- `Models.swift` is generated from `schemas/cli/envelope.schema.json` and `schemas/cli/requests.schema.json` with `Codable`, `Sendable`, camelCase property names, union enums, and `.unknown(String)` fallback cases for future enum values.
- `Wurda` is a `Sendable` class with synchronous throwing methods matching Rust operations. No linguistic rules, labels, limits, or error codes are added in Swift.

## Adding the Package

Add `https://github.com/andskur/wurda-swift` at version `0.4.1` or later in Xcode or `Package.swift`:

```swift
dependencies: [
    .package(url: "https://github.com/andskur/wurda-swift", from: "0.4.1"),
]
```

## Data Packs and Verification

Neither `wurda` nor `wurda-swift` ships data files. Bundle the signed `.wpk` pack and its sibling `.minisig` file as app resources, or store downloaded packs in `Application Support/wurda/`.

```swift
import Foundation
import Wurda

guard let lexiconURL = Bundle.main.url(
    forResource: "wurda-lexicon-gem-pro-2026.10.01-2",
    withExtension: "wpk"
) else {
    fatalError("Missing lexicon pack")
}
let inscriptionsURL = Bundle.main.url(
    forResource: "wurda-inscriptions-2026.12.20-1",
    withExtension: "wpk"
)

let wurda = try Wurda(lexicon: lexiconURL, inscriptions: inscriptionsURL)
let hits = try wurda.search(SearchRequest(query: "wolf", limit: 3))
let runes = try wurda.write(WriteRequest(textOrId: "wulfaz"))
let name = try wurda.buildName(NameRequest(first: "hlewaz", second: "gastiz"))
```

Opening by URL defaults to `verify: .signed`, which verifies each sibling `.minisig` against the built-in Ed25519 release public key (`92C302CDDA0F3753`) before opening the pack with hash checks enabled. Missing or invalid signatures throw `WurdaError` with `code == .signature`. Passing `verify: .developmentOnly` lets an unsigned pack open with a warning printed to stderr.

Opening from raw `Data` checks internal pack hashes only; verify signatures first with `Wurda.verifyPack(_:signature:)` or `Wurda.verifyRelease(manifest:manifestSig:pack:packSig:)`.

## Licences and Attribution

- Code (`wurda` and `wurda-swift`): MPL-2.0.
- Lexicon pack: CC BY-SA 4.0 (`English Wiktionary contributors via kaikki.org (wiktextract; Tatu Ylonen, LREC 2022) and Wurda contributors, CC BY-SA 4.0`).
- Inscriptions pack: ODbL-1.0 AND DbCL-1.0 (`Based on the Scandinavian Runic-text Database, Uppsala University (ODbL), https://www.uu.se/institution/nordiska-sprak/forskning/projekt/samnordisk-runtextdatabas`).

See [Attribution and Licences](attribution-and-licenses.md) for full details.
