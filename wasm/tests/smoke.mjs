#!/usr/bin/env node
// Node.js smoke test for wurda-wasm: exercises every Wurda method and verifyRelease,
// validates every returned envelope against schemas/cli/envelope.schema.json,
// and verifies exact parity against `wurda --json`.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

import { assertValidEnvelope, runValidatorSelfTests } from "./schema_validate.mjs";

const require = createRequire(import.meta.url);
const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "..", "..");

function parseArgs(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i += 2) {
    const key = argv[i];
    const val = argv[i + 1];
    if (!key?.startsWith("--") || val === undefined) {
      throw new Error(`Expected --key value pairs, got ${key}`);
    }
    out[key.slice(2)] = val;
  }
  if (!out.pkg || !out.pack || !out.cli) {
    throw new Error("Usage: node wasm/tests/smoke.mjs --pkg <nodejs-dir> --pack <fixture.wpk> --cli <wurda-bin>");
  }
  return out;
}

function runCliJson(cliBin, packPath, args, allowFailure = false) {
  try {
    const stdout = execFileSync(cliBin, ["--json", "--pack", packPath, ...args], {
      encoding: "utf8",
    });
    return JSON.parse(stdout);
  } catch (err) {
    if (allowFailure && err.stdout) {
      return JSON.parse(String(err.stdout));
    }
    throw err;
  }
}

const args = parseArgs(process.argv.slice(2));
const schema = JSON.parse(
  fs.readFileSync(path.join(repoRoot, "schemas/cli/envelope.schema.json"), "utf8"),
);
runValidatorSelfTests(schema);

const pkgEntry = path.resolve(args.pkg, "wurda_wasm.js");
const { Wurda, verifyRelease } = require(pkgEntry);
const packBytes = new Uint8Array(fs.readFileSync(args.pack));

assert.throws(() => new Wurda([]), "empty pack array must throw");
assert.throws(() => new Wurda([new Uint8Array([1, 2, 3])]), "corrupt pack must throw");

const wurda = new Wurda([packBytes]);

const cliParityCases = [
  ["info", () => wurda.info(), ["info"]],
  ["scripts", () => wurda.scripts(), ["scripts"]],
  ["profiles", () => wurda.profiles(), ["profiles"]],
  [
    "search (gloss sword)",
    () => wurda.search({ query: "sword", language: "gem-pro", mode: "auto", limit: 0, typos: true }),
    ["search", "sword"],
  ],
  [
    "search (headword swerda)",
    () => wurda.search({ query: "swerda", language: "gem-pro", mode: "headword", limit: 10, typos: false }),
    ["search", "--mode", "headword", "--limit", "10", "--no-typos", "swerda"],
  ],
  [
    "entry (id)",
    () => wurda.entry({ id_or_lemma: "gem-pro/swerda-1", with_runes: true }),
    ["entry", "gem-pro/swerda-1"],
  ],
  [
    "entry (ambiguous lemma ab)",
    () => wurda.entry({ id_or_lemma: "ab", language: "gem-pro", with_runes: true }),
    ["entry", "ab"],
  ],
  [
    "forms (object)",
    () => wurda.paradigm({ id: "gem-pro/swerda-1" }),
    ["forms", "gem-pro/swerda-1"],
  ],
  [
    "forms (string)",
    () => wurda.paradigm("gem-pro/swerda-1"),
    ["forms", "gem-pro/swerda-1"],
  ],
  [
    "analyse",
    () => wurda.analyse({ form: "swerdamaz", language: "gem-pro" }),
    ["analyse", "swerdamaz"],
  ],
  [
    "write",
    () => wurda.write({ text_or_id: "hundaz", max_alternatives: 4, trace: true }),
    ["write", "hundaz"],
  ],
  [
    "read",
    () => wurda.read({ runes: "ᚺᛁᛚᛞᛁᛉ", pairing: "gem-pro.elder-futhark", max_candidates: 0 }),
    ["read", "ᚺᛁᛚᛞᛁᛉ"],
  ],
  [
    "translit (forward)",
    () => wurda.transliterate({ text: "ᚺᛁᛚᛞᛁᛉ", reverse: false }),
    ["translit", "ᚺᛁᛚᛞᛁᛉ"],
  ],
  [
    "translit (reverse)",
    () => wurda.transliterate({ text: "hildiz", reverse: true }),
    ["translit", "--reverse", "hildiz"],
  ],
  [
    "alliterate",
    () =>
      wurda.alliterate({
        word: "harjaz",
        language: "gem-pro",
        pos: [],
        limit: 0,
        prefix_skip: true,
        same_vowel: false,
        norse: false,
        same_root: false,
      }),
    ["alliterate", "harjaz"],
  ],
  [
    "rhyme",
    () =>
      wurda.rhyme({
        word: "beraną",
        language: "gem-pro",
        pos: [],
        limit: 0,
        prefix_skip: true,
        half: false,
        loose: false,
        same_root: false,
      }),
    ["rhyme", "beraną"],
  ],
  [
    "error (not_found)",
    () => wurda.entry({ id_or_lemma: "gem-pro/missing-1", with_runes: true }),
    ["entry", "gem-pro/missing-1"],
    true,
  ],
];

for (const [label, invoke, cliArgs, allowFailure = false] of cliParityCases) {
  const wasmEnv = invoke();
  assertValidEnvelope(schema, wasmEnv, `wasm ${label}`);
  const cliEnv = runCliJson(args.cli, args.pack, cliArgs, allowFailure);
  assertValidEnvelope(schema, cliEnv, `cli ${label}`);
  assert.deepStrictEqual(wasmEnv, cliEnv, `Mismatch between wasm and CLI for ${label}`);
}

const pairingsEnv = wurda.pairings();
assertValidEnvelope(schema, pairingsEnv, "wasm pairings");
assert.deepStrictEqual(pairingsEnv.result, wurda.profiles().result.pairings);

const etymEnv = wurda.etymology({ id: "gem-pro/swerda-1", max_depth: 2 });
assertValidEnvelope(schema, etymEnv, "wasm etymology");
assert.equal(etymEnv.ok, true);
assert.equal(etymEnv.result.root.id, "gem-pro/swerda-1");

const badReqEnv = wurda.search({ query: "sword", bogus_field: true });
assertValidEnvelope(schema, badReqEnv, "wasm invalid request");
assert.equal(badReqEnv.ok, false);
assert.equal(badReqEnv.error.code, "invalid_input");

const badVerifyEnv = verifyRelease(
  new Uint8Array(Buffer.from("{}")),
  "invalid-sig",
  packBytes,
  "invalid-sig",
);
assertValidEnvelope(schema, badVerifyEnv, "wasm verifyRelease invalid");
assert.equal(badVerifyEnv.ok, false);
assert.equal(badVerifyEnv.error.code, "signature");

console.log(`PASS: ${cliParityCases.length} CLI-parity cases + pairings + etymology + invalid request + verifyRelease`);
