# `wurda-wasm`

WebAssembly bindings for `wurda::Core` (MPL-2.0, `publish = false`).

Every method on `Wurda` (plus `verifyRelease`) returns the canonical JSON envelope defined in [`../schemas/cli/envelope.schema.json`](../schemas/cli/envelope.schema.json), reusing `wurda::JsonEnvelope` and `wurda::verify_release_pack`.

## Prerequisites

- Rust `1.100.1` with target `wasm32-unknown-unknown`
- `wasm-bindgen-cli` `0.2.130` (matching the pinned `wasm-bindgen = "=0.2.130"` dependency)

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
```

## Build

From the root of the `wurda` repository:

```sh
cargo build --manifest-path wasm/Cargo.toml --target-dir target --locked --release --target wasm32-unknown-unknown

# Browser / Web Worker bundle
wasm-bindgen --target web --out-dir target/wasm-pkg/web target/wasm32-unknown-unknown/release/wurda_wasm.wasm

# Node.js bundle
wasm-bindgen --target nodejs --out-dir target/wasm-pkg/nodejs target/wasm32-unknown-unknown/release/wurda_wasm.wasm
```

## Example (Node.js)

```js
import fs from "node:fs";
import { Wurda, verifyRelease } from "./target/wasm-pkg/nodejs/wurda_wasm.js";

const manifest = fs.readFileSync("manifest.json");
const manifestSig = fs.readFileSync("manifest.json.minisig", "utf8");
const pack = fs.readFileSync("wurda-lexicon-gem-pro-2026.10.01-1.wpk");
const packSig = fs.readFileSync("wurda-lexicon-gem-pro-2026.10.01-1.wpk.minisig", "utf8");

const verification = verifyRelease(manifest, manifestSig, pack, packSig);
if (!verification.ok) {
  throw new Error(`${verification.error.code}: ${verification.error.message}`);
}

const wurda = new Wurda([new Uint8Array(pack)]);
const res = wurda.search({ query: "wolf" });
console.log(res.result.hits);
```

## Licence

MPL-2.0. See [`../LICENSE`](../LICENSE).
