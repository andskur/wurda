#!/usr/bin/env node
// Builds the small Gothic fixture pack from tests/fixture/got with the compiled `wurda` CLI
// (`authoring` feature). Pass `--cross-pack <wpk>` to link its words to a Proto-Germanic pack.

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const [cliBin, outFile, flag, crossPack] = process.argv.slice(2);
if (!cliBin || !outFile || (flag && (flag !== "--cross-pack" || !crossPack))) {
  throw new Error(
    "Usage: node wasm/tests/build-gothic-fixture.mjs <wurda-bin> <out-wpk> [--cross-pack <wpk>]",
  );
}

const fixDir = path.join(repoRoot, "tests/fixture/got");
const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "wurda-gothic-fixture-"));
const run = (...args) =>
  JSON.parse(execFileSync(cliBin, ["--json", "--lang", "got", ...args], { encoding: "utf8" })).result;

try {
  const args = ["build", "lexicon", "--preview"];
  args.push("--config", path.join(fixDir, "config/build.toml"));
  args.push("--extract", path.join(fixDir, "got-subset.jsonl.gz"));
  args.push("--data-version", "2026.12.25-1", "--build-date", "2026-12-25");
  args.push("--text", path.join(fixDir, "verses.xml"), "--out", path.join(tmpDir, "dist"));
  if (crossPack) args.push("--cross-pack", path.resolve(crossPack));
  const built = run(...args);

  fs.mkdirSync(path.dirname(path.resolve(outFile)), { recursive: true });
  fs.copyFileSync(built.pack_path, outFile);
  console.log(`Built Gothic fixture pack: ${outFile} (entries=${built.entries}, forms=${built.forms})`);
} finally {
  fs.rmSync(tmpDir, { recursive: true, force: true });
}
