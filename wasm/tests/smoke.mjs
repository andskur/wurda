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
    throw new Error(
      "Usage: node wasm/tests/smoke.mjs --pkg <nodejs-dir> --pack <fixture.wpk> --cli <wurda-bin> [--inscriptions-pack <ins.wpk>] [--inscriptions-manifest <manifest.json> --inscriptions-manifest-sig <manifest.minisig> --inscriptions-pack-sig <pack.minisig>] [--expect-attested-count <N>]",
    );
  }
  return out;
}

function runCliJson(cliBin, packPaths, args, allowFailure = false) {
  const packArgs = packPaths.flatMap((p) => ["--pack", p]);
  try {
    const stdout = execFileSync(cliBin, ["--json", ...packArgs, ...args], {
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
const { Wurda, verifyPack, verifyRelease } = require(pkgEntry);
const packBytes = new Uint8Array(fs.readFileSync(args.pack));

assert.throws(() => new Wurda([]), "empty pack array must throw");
assert.throws(() => new Wurda([new Uint8Array([1, 2, 3])]), "corrupt pack must throw");

const wurda = new Wurda([packBytes]);

const cliParityCases = [
  ["info", () => wurda.info(), ["info"]],
  ["scripts", () => wurda.scripts(), ["scripts"]],
  ["bindrunes (elder-futhark)", () => wurda.bindrunes("elder-futhark"), ["bindrunes", "elder-futhark"]],
  ["bindrunes (medieval-runes)", () => wurda.bindrunes({ script: "medieval-runes" }), ["bindrunes", "medieval-runes"]],
  ["bindrunes (staveless empty)", () => wurda.bindrunes("younger-futhark.staveless"), ["bindrunes", "younger-futhark.staveless"]],
  ["profiles", () => wurda.profiles(), ["profiles"]],
  ["rune (ᚠ, no rune-lore pack)", () => wurda.rune({ query: "ᚠ" }), ["rune", "ᚠ"]],
  [
    "rune (fehu elder-futhark, no rune-lore pack)",
    () => wurda.rune({ query: "fehu", script: "elder-futhark" }),
    ["rune", "fehu", "--script", "elder-futhark"],
  ],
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
    "search (attested_only without inscriptions pack)",
    () =>
      wurda.search({
        query: "",
        language: "gem-pro",
        mode: "auto",
        limit: 20,
        typos: true,
        attested_only: true,
      }),
    ["search", "--attested-only", "--limit", "20"],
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
    "write (non long-branch)",
    () =>
      wurda.write({
        text_or_id: "konungʀ",
        pairing: "non.younger-futhark.long-branch",
        max_alternatives: 4,
        trace: true,
      }),
    ["--pairing", "non.younger-futhark.long-branch", "write", "konungʀ"],
  ],
  [
    "write (non staveless)",
    () =>
      wurda.write({
        text_or_id: "steinn",
        pairing: "non.younger-futhark.staveless",
        max_alternatives: 4,
        trace: false,
      }),
    ["--pairing", "non.younger-futhark.staveless", "write", "steinn", "--no-trace"],
  ],
  [
    "write (medieval bindrunes on)",
    () =>
      wurda.write({
        text_or_id: "Sigurðr ok Arnar",
        pairing: "non.medieval-runes",
        max_alternatives: 0,
        trace: false,
        bindrunes: true,
      }),
    ["--pairing", "non.medieval-runes", "write", "Sigurðr ok Arnar", "--alternatives", "0", "--no-trace", "--bindrunes"],
  ],
  [
    "write (staveless bindrunes refused)",
    () =>
      wurda.write({
        text_or_id: "steinn",
        pairing: "non.younger-futhark.staveless",
        max_alternatives: 0,
        trace: false,
        bindrunes: true,
      }),
    ["--pairing", "non.younger-futhark.staveless", "write", "steinn", "--alternatives", "0", "--no-trace", "--bindrunes"],
    true,
  ],
  [
    "read (ZWJ ignored)",
    () => wurda.read({ runes: "ᛆ\u200Dᚱ", pairing: "non.medieval-runes", max_candidates: 5 }),
    ["--pairing", "non.medieval-runes", "read", "ᛆ\u200Dᚱ", "--max", "5"],
  ],
  [
    "translit (ZWJ ignored)",
    () => wurda.transliterate({ text: "ᛆ\u200Dᚱ", script: "medieval-runes", reverse: false }),
    ["--pairing", "non.medieval-runes", "translit", "ᛆ\u200Dᚱ"],
  ],
  [
    "read",
    () => wurda.read({ runes: "ᚺᛁᛚᛞᛁᛉ", pairing: "gem-pro.elder-futhark", max_candidates: 0 }),
    ["read", "ᚺᛁᛚᛞᛁᛉ"],
  ],
  [
    "read (non without dictionary)",
    () =>
      wurda.read({
        runes: "ᚴᚢᚾᚢᚴᛦ",
        pairing: "non.younger-futhark.long-branch",
        max_candidates: 5,
      }),
    ["--pairing", "non.younger-futhark.long-branch", "read", "ᚴᚢᚾᚢᚴᛦ", "--max", "5"],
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
    "compare",
    () =>
      wurda.compare({
        words: ["dagaz", "hundaz", "swerdą", "gōdaz"],
        language: "gem-pro",
      }),
    ["compare", "dagaz", "hundaz", "swerdą", "gōdaz"],
  ],
  [
    "compare (ambiguous)",
    () =>
      wurda.compare({
        words: ["ab", "dagaz"],
        language: "gem-pro",
      }),
    ["compare", "ab", "dagaz"],
  ],
  [
    "compare (not_found)",
    () => wurda.compare({ words: ["missingword", "dagaz"] }),
    ["compare", "missingword", "dagaz"],
    true,
  ],
  [
    "compare (duplicate)",
    () => wurda.compare({ words: ["dagaz", "gem-pro/dagaz-1"] }),
    ["compare", "dagaz", "gem-pro/dagaz-1"],
    true,
  ],
  [
    "metres",
    () => wurda.metres(),
    ["metre", "--list"],
  ],
  [
    "metre (gem-pro given breaks)",
    () =>
      wurda.metre({
        text: "ek hlewagastiz holtijaz\nhorna tawido",
        language: "gem-pro",
      }),
    ["metre", "--lang", "gem-pro", "ek hlewagastiz holtijaz\nhorna tawido"],
  ],
  [
    "metre (gem-pro no breaks)",
    () =>
      wurda.metre({
        text: "ek hlewagastiz holtijaz horna tawido",
        language: "gem-pro",
      }),
    ["metre", "--lang", "gem-pro", "ek hlewagastiz holtijaz horna tawido"],
  ],
  [
    "metre (non fornyrdislag)",
    () =>
      wurda.metre({
        text: "Ár var alda\nþar er Ymir bygði\nvara sandr né sær\nné svalar unnir\njǫrð fannsk æva\nné upphiminn\ngap var ginnunga\nen gras hvergi",
        language: "non",
        metre: "fornyrdislag",
      }),
    [
      "metre",
      "--lang",
      "non",
      "--metre",
      "fornyrdislag",
      "Ár var alda\nþar er Ymir bygði\nvara sandr né sær\nné svalar unnir\njǫrð fannsk æva\nné upphiminn\ngap var ginnunga\nen gras hvergi",
    ],
  ],
  [
    "metre (invalid missing input)",
    () => wurda.metre({ language: "gem-pro" }),
    ["metre", "--lang", "gem-pro"],
    true,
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
  const cliEnv = runCliJson(args.cli, [args.pack], cliArgs, allowFailure);
  assertValidEnvelope(schema, cliEnv, `cli ${label}`);
  assert.deepStrictEqual(wasmEnv, cliEnv, `Mismatch between wasm and CLI for ${label}`);
}

const noInsAtt = wurda.attestations("gem-pro/swerda-1");
assertValidEnvelope(schema, noInsAtt, "wasm attestations without pack");
assert.equal(noInsAtt.ok, false);
assert.equal(noInsAtt.error.code, "not_available");

const noInsDet = wurda.inscription("DR 207");
assertValidEnvelope(schema, noInsDet, "wasm inscription without pack");
assert.equal(noInsDet.ok, false);
assert.equal(noInsDet.error.code, "not_available");

const noInsList = wurda.inscriptions();
assertValidEnvelope(schema, noInsList, "wasm inscriptions without pack");
assert.equal(noInsList.ok, false);
assert.equal(noInsList.error.code, "not_available");

const pairingsEnv = wurda.pairings();
assertValidEnvelope(schema, pairingsEnv, "wasm pairings");
assert.deepStrictEqual(pairingsEnv.result, wurda.profiles().result.pairings);

const etymEnv = wurda.etymology({ id: "gem-pro/swerda-1", max_depth: 2 });
assertValidEnvelope(schema, etymEnv, "wasm etymology");
assert.equal(etymEnv.ok, true);
assert.equal(etymEnv.result.root.id, "gem-pro/swerda-1");

const metreWordsEnv = wurda.metre({
  language: "gem-pro",
  metre: "germanic_long_line",
  words: [
    { form: "ek", entry_id: "gem-pro/ek-1" },
    { form: "hlewagastiz" },
    { form: "holtijaz", line_break_after: true },
    { form: "horna" },
    { form: "tawido" },
  ],
});
assertValidEnvelope(schema, metreWordsEnv, "wasm metre words");
assert.equal(metreWordsEnv.ok, true);
assert.equal(metreWordsEnv.result.source.kind, "composition");
assert.equal(metreWordsEnv.result.metres[0].verdict, "fits");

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

let insChecks = 0;
if (args["inscriptions-pack"]) {
  const insBytes = new Uint8Array(fs.readFileSync(args["inscriptions-pack"]));
  const wIns = Wurda.withInscriptions([packBytes], insBytes);
  const wCtor = new Wurda([packBytes], insBytes);
  assert.deepStrictEqual(wIns.info(), wCtor.info(), "withInscriptions and constructor must match");

  const insParityCases = [
    ["info (with inscriptions)", () => wIns.info(), ["info"]],
    ["attests (harjaz by id)", () => wIns.attestations("gem-pro/harjaz-1"), ["attests", "gem-pro/harjaz-1"]],
    ["attests (harjaz by lemma)", () => wIns.attestations("harjaz"), ["attests", "harjaz"]],
    ["attests (swerda none)", () => wIns.attestations("gem-pro/swerda-1"), ["attests", "gem-pro/swerda-1"]],
    ["inscription (DR 207)", () => wIns.inscription("DR 207"), ["inscription", "DR 207"]],
    ["inscription (dr-207)", () => wIns.inscription("dr-207"), ["inscription", "dr-207"]],
    ["entry (harjaz)", () => wIns.entry({ id_or_lemma: "gem-pro/harjaz-1", with_runes: true }), ["entry", "gem-pro/harjaz-1"]],
    [
      "search (attested_only empty)",
      () =>
        wIns.search({
          query: "",
          language: "gem-pro",
          mode: "auto",
          limit: 100,
          typos: true,
          attested_only: true,
        }),
      ["search", "--attested-only", "--limit", "100"],
    ],
    [
      "search (attested_only harjaz)",
      () =>
        wIns.search({
          query: "harjaz",
          language: "gem-pro",
          mode: "auto",
          limit: 20,
          typos: true,
          attested_only: true,
        }),
      ["search", "--attested-only", "--limit", "20", "harjaz"],
    ],
    [
      "error (inscription not found)",
      () => wIns.inscription("XX 999"),
      ["inscription", "XX 999"],
      true,
    ],
    [
      "metre (inscription DR 12)",
      () => wIns.metre({ inscription: "DR 12", language: "gem-pro" }),
      ["metre", "--lang", "gem-pro", "--inscription", "DR 12"],
    ],
  ];

  for (const [label, invoke, cliArgs, allowFailure = false] of insParityCases) {
    const wasmEnv = invoke();
    assertValidEnvelope(schema, wasmEnv, `wasm ${label}`);
    const cliEnv = runCliJson(args.cli, [args.pack, args["inscriptions-pack"]], cliArgs, allowFailure);
    assertValidEnvelope(schema, cliEnv, `cli ${label}`);
    assert.deepStrictEqual(wasmEnv, cliEnv, `Mismatch between wasm and CLI for ${label}`);
    insChecks += 1;
  }

  const harjazAtt = wIns.attestations("gem-pro/harjaz-1");
  assert.equal(harjazAtt.result.attestations.length, 2);
  assert.equal(harjazAtt.result.attestations[0].signum, "DR 207");
  assert.equal(harjazAtt.result.attestations[0].kind, "direct");
  assert.equal(harjazAtt.result.attestations[0].transliteration, "harja");
  assert.equal(harjazAtt.result.attestations[0].runes, "ᚺᚨᚱᛃᚨ");
  assert.deepStrictEqual(harjazAtt.result.attestations[0].token_span, { start: 0, end: 5 });
  assert.ok(harjazAtt.result.attestations[0].token_runes_span);
  assert.equal(harjazAtt.result.attestations[1].signum, "Bo KJ73");
  assert.equal(harjazAtt.result.attestations[1].kind, "compound");
  const kjTr = harjazAtt.result.attestations[1].transliteration;
  const kjSpan = harjazAtt.result.attestations[1].token_span;
  assert.equal(Buffer.from(kjTr, "utf8").subarray(kjSpan.start, kjSpan.end).toString("utf8"), "swabaharjaz");
  const kjRunes = harjazAtt.result.attestations[1].runes;
  const kjRunesSpan = harjazAtt.result.attestations[1].token_runes_span;
  assert.equal(
    Buffer.from(kjRunes, "utf8").subarray(kjRunesSpan.start, kjRunesSpan.end).toString("utf8"),
    "ᛊᚹᚨᛒᚨᚺᚨᚱᛃᚨᛉ",
  );

  const listEnv = wIns.inscriptions();
  assertValidEnvelope(schema, listEnv, "wasm inscriptions list");
  assert.equal(listEnv.ok, true);
  assert.ok(listEnv.result.inscriptions.length >= 2);
  const listDr207 = listEnv.result.inscriptions.find((row) => row.id === "dr-207");
  assert.ok(listDr207, "expected dr-207 in inscriptions()");
  assert.equal(listDr207.signum, "DR 207");
  assert.equal(listDr207.runes, "ᚺᚨᚱᛃᚨ");
  assert.ok(listDr207.attests_count >= 1);
  insChecks += 1;

  const dr207 = wIns.inscription("DR 207");
  assert.equal(dr207.result.runes, "ᚺᚨᚱᛃᚨ");
  assert.equal(dr207.result.object.object_type_en, "comb");
  assert.equal(dr207.result.object.material_en, "bone");
  assert.deepStrictEqual(dr207.result.tokens[0].span, { start: 0, end: 5 });
  assert.ok(dr207.result.tokens[0].runes_span);
  assert.ok(dr207.result.readings.some((r) => r.kind === "english" && r.text === "Harja."));
  assert.ok(
    dr207.result.tokens.some((t) => t.links.some((l) => l.entry === "gem-pro/harjaz-1")),
  );

  const swerdaAtt = wIns.attestations("gem-pro/swerda-1");
  assert.equal(swerdaAtt.ok, true);
  assert.equal(swerdaAtt.result.attestations.length, 0);
  assert.equal(swerdaAtt.result.label.kind, "reconstructed");

  const allAttested = wIns.search({
    query: "",
    language: "gem-pro",
    mode: "auto",
    limit: 100,
    typos: true,
    attested_only: true,
  });
  assert.ok(allAttested.result.hits.length >= 2);
  assert.ok(allAttested.result.hits.every((h) => h.label.kind === "attested"));
  assert.ok(allAttested.result.hits.some((h) => h.entry_id === "gem-pro/harjaz-1"));
  if (args["expect-attested-count"] !== undefined) {
    assert.equal(
      allAttested.result.hits.length,
      Number(args["expect-attested-count"]),
      "unexpected attested_only entry count",
    );
  }

  if (
    args["inscriptions-manifest"] &&
    args["inscriptions-manifest-sig"] &&
    args["inscriptions-pack-sig"]
  ) {
    const manifestBytes = new Uint8Array(fs.readFileSync(args["inscriptions-manifest"]));
    const manifestSig = fs.readFileSync(args["inscriptions-manifest-sig"], "utf8");
    const packSig = fs.readFileSync(args["inscriptions-pack-sig"], "utf8");

    const okVerify = verifyRelease(manifestBytes, manifestSig, insBytes, packSig);
    assertValidEnvelope(schema, okVerify, "wasm verifyRelease inscriptions ok");
    assert.equal(okVerify.ok, true);
    assert.equal(okVerify.result.pack_name, "inscriptions-gmq-pro");
    assert.equal(okVerify.result.data_version, "2026.12.20-1");

    const tamperedPack = new Uint8Array(insBytes);
    tamperedPack[tamperedPack.length - 1] ^= 0x01;
    const badPackVerify = verifyRelease(manifestBytes, manifestSig, tamperedPack, packSig);
    assertValidEnvelope(schema, badPackVerify, "wasm verifyRelease inscriptions tampered pack");
    assert.equal(badPackVerify.ok, false);
    assert.equal(badPackVerify.error.code, "pack_hash");

    const tamperedManifest = new Uint8Array(manifestBytes);
    tamperedManifest[0] ^= 0x01;
    const badManifestVerify = verifyRelease(tamperedManifest, manifestSig, insBytes, packSig);
    assertValidEnvelope(schema, badManifestVerify, "wasm verifyRelease inscriptions tampered manifest");
    assert.equal(badManifestVerify.ok, false);
    assert.equal(badManifestVerify.error.code, "signature");

    const badSigVerify = verifyRelease(manifestBytes, manifestSig, insBytes, "invalid-sig");
    assertValidEnvelope(schema, badSigVerify, "wasm verifyRelease inscriptions tampered sig");
    assert.equal(badSigVerify.ok, false);
    assert.equal(badSigVerify.error.code, "signature");

    const okPackVerify = verifyPack(insBytes, packSig);
    assertValidEnvelope(schema, okPackVerify, "wasm verifyPack inscriptions ok");
    assert.equal(okPackVerify.ok, true);
    assert.equal(okPackVerify.result.size, insBytes.length);

    const badPackOnly = verifyPack(tamperedPack, packSig);
    assertValidEnvelope(schema, badPackOnly, "wasm verifyPack inscriptions tampered pack");
    assert.equal(badPackOnly.ok, false);
    assert.equal(badPackOnly.error.code, "signature");

    const badPackSigOnly = verifyPack(insBytes, "invalid-sig");
    assertValidEnvelope(schema, badPackSigOnly, "wasm verifyPack inscriptions invalid sig");
    assert.equal(badPackSigOnly.ok, false);
    assert.equal(badPackSigOnly.error.code, "signature");
    insChecks += 7;
  }

  // Name builder parity cases when the fixture lexicon pack carries NAME_ELEMENTS.
  const nameElementsEnv = wIns.nameElements();
  assertValidEnvelope(schema, nameElementsEnv, "wasm nameElements");
  if (nameElementsEnv.ok) {
    const nameParityCases = [
      ["name (elements)", () => wIns.nameElements(), ["name", "--elements"], false],
      ["name (hlewaz gastiz)", () => wIns.buildName("hlewaz", "gastiz", false), ["name", "hlewaz", "gastiz"], false],
      ["name (swebaz harjaz)", () => wIns.buildName("swebaz", "harjaz", false), ["name", "swebaz", "harjaz"], false],
      ["name (harjaz gastiz)", () => wIns.buildName("harjaz", "gastiz", false), ["name", "harjaz", "gastiz"], false],
      ["name (ansuz wulfaz)", () => wIns.buildName("ansuz", "wulfaz", false), ["name", "ansuz", "wulfaz"], false],
      ["name (dagaz gastiz guessed)", () => wIns.buildName("dagaz", "gastiz", false), ["name", "dagaz", "gastiz"], false],
      ["name (ansuz wulfaz female)", () => wIns.buildName("ansuz", "wulfaz", true), ["name", "ansuz", "wulfaz", "--female"], false],
      ["name (verb refused)", () => wIns.buildName("beraną", "gastiz", false), ["name", "beraną", "gastiz"], true],
      ["name (riks female refused)", () => wIns.buildName("ansuz", "rīks", true), ["name", "ansuz", "rīks", "--female"], true],
      ["name (ambiguous waldaz)", () => wIns.buildName("waldaz", "gastiz", false), ["name", "waldaz", "gastiz"], true],
    ];
    for (const [label, invoke, cliArgs, allowFailure] of nameParityCases) {
      const wasmEnv = invoke();
      assertValidEnvelope(schema, wasmEnv, `wasm ${label}`);
      const cliEnv = runCliJson(args.cli, [args.pack, args["inscriptions-pack"]], cliArgs, allowFailure);
      assertValidEnvelope(schema, cliEnv, `cli ${label}`);
      assert.deepStrictEqual(wasmEnv, cliEnv, `Mismatch between wasm and CLI for ${label}`);
      insChecks += 1;
    }
    assert.equal(wIns.buildName("hlewaz", "gastiz").result.label, "attested");
    assert.equal(wIns.buildName("hlewaz", "gastiz").result.carved_runes, "ᚺᛚᛖᚹᚨᚷᚨᛊᛏᛁᛉ");
  } else {
    assert.equal(nameElementsEnv.error.code, "not_available");
    insChecks += 1;
  }
}

console.log(
  `PASS: ${cliParityCases.length} CLI-parity cases + pairings + etymology + invalid request + verifyRelease` +
    (insChecks > 0 ? ` + ${insChecks} inscriptions checks` : ""),
);
