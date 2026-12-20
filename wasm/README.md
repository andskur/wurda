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
cp wasm/types.d.ts target/wasm-pkg/web/types.d.ts

# Node.js bundle
wasm-bindgen --target nodejs --out-dir target/wasm-pkg/nodejs target/wasm32-unknown-unknown/release/wurda_wasm.wasm
cp wasm/types.d.ts target/wasm-pkg/nodejs/types.d.ts
```

## TypeScript Types and Smoke Test

Request and response types in `wasm/types.d.ts` are generated from `schemas/cli/envelope.schema.json` and `schemas/cli/requests.schema.json`:

```sh
node wasm/scripts/generate-types.mjs
node wasm/scripts/generate-types.mjs --check
```

Copy `wasm/types.d.ts` next to the generated `wurda_wasm.d.ts` so its re-exports resolve.

`wasm/tests/fixtures/` holds 7 verbatim entries from the pinned `2026-10-01` English Wiktionary extract via `kaikki.org` (`CC BY-SA 4.0`, see `tests/fixture/ATTRIBUTION.md` and `tests/fixture/LICENSE`) so the offline `--with-inscriptions` fixture pairs cleanly with `DR 207` and `Bo KJ73`.

To run the Node.js smoke test (schema validation and exact `wurda --json` parity across all methods, including optional inscriptions packs):

```sh
cargo build --locked --release --features authoring --bin wurda
node wasm/tests/build-fixture.mjs target/release/wurda target/wasm-pkg/fixture.wpk --with-inscriptions target/wasm-pkg/fixture-inscriptions.wpk
node wasm/tests/smoke.mjs --pkg target/wasm-pkg/nodejs --pack target/wasm-pkg/fixture.wpk --inscriptions-pack target/wasm-pkg/fixture-inscriptions.wpk --cli target/release/wurda
```

## Example (Node.js)

```js
import fs from "node:fs";
import { Wurda, verifyRelease } from "./target/wasm-pkg/nodejs/wurda_wasm.js";

const manifest = fs.readFileSync("manifest.json");
const manifestSig = fs.readFileSync("manifest.json.minisig", "utf8");
const pack = fs.readFileSync("wurda-lexicon-gem-pro-2026.10.01-1.wpk");
const packSig = fs.readFileSync("wurda-lexicon-gem-pro-2026.10.01-1.wpk.minisig", "utf8");

// verifyRelease checks both lexicon and inscriptions releases against the built-in Ed25519 key.
const verification = verifyRelease(manifest, manifestSig, pack, packSig);
if (!verification.ok) {
  throw new Error(`${verification.error.code}: ${verification.error.message}`);
}

const wurda = new Wurda([new Uint8Array(pack)]);
// Or load an optional signed inscriptions pack alongside the lexicon pack:
// const wurda = Wurda.withInscriptions([new Uint8Array(pack)], new Uint8Array(inscriptionsPack));
const res = wurda.search({ query: "wolf" });
console.log(res.result.hits);
// List attested entries (empty query with attested_only: true):
// const attested = wurda.search({ query: "", attested_only: true, limit: 100 });
// Look up attestations or an inscription detail record:
// const att = wurda.attestations("gem-pro/harjaz-1");
// const ins = wurda.inscription("DR 207");
```

## Licence

MPL-2.0. See [`../LICENSE`](../LICENSE).
