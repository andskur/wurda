#!/usr/bin/env node
// Builds the deterministic 29-entry fixture .wpk using the compiled `wurda` CLI
// (with `authoring` feature). Writes <out>/fixture.wpk and prints its path.

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "..", "..");
const cliBin = process.argv[2];
const outFile = process.argv[3];
if (!cliBin || !outFile) {
  throw new Error("Usage: node wasm/tests/build-fixture.mjs <wurda-bin> <out-wpk>");
}

const fixDir = path.join(repoRoot, "tests/fixture");
const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "wurda-wasm-fixture-"));
try {
  const raw = fs.readFileSync(path.join(fixDir, "gem-pro-subset.jsonl"));
  const gzPath = path.join(tmpDir, "gem-pro-subset.jsonl.gz");
  fs.writeFileSync(gzPath, gzipSync(raw, { mtime: 0 }));

  const repoDir = path.join(tmpDir, "repo");
  fs.mkdirSync(path.join(repoDir, "config"), { recursive: true });
  fs.mkdirSync(path.join(repoDir, "ids"), { recursive: true });
  fs.copyFileSync(path.join(fixDir, "ids/gem-pro.tsv"), path.join(repoDir, "ids/gem-pro.tsv"));

  const zstPath = path.join(repoDir, "gem-pro-subset.jsonl.zst");
  const exOut = JSON.parse(
    execFileSync(cliBin, ["--json", "data", "extract", "--dump", gzPath, "--out", zstPath], {
      encoding: "utf8",
    }),
  );
  const zstSha = exOut.result.extract_sha256;
  const contentSha = exOut.result.extract_content_sha256;

  const cfgRaw = fs.readFileSync(path.join(fixDir, "config/build.toml"), "utf8");
  const cfgPath = path.join(repoDir, "config/build.toml");
  fs.writeFileSync(
    cfgPath,
    cfgRaw.replace(`extract_sha256 = "${contentSha}"`, `extract_sha256 = "${zstSha}"`),
  );

  const distDir = path.join(tmpDir, "dist");
  const buildOut = JSON.parse(
    execFileSync(
      cliBin,
      [
        "--json",
        "build",
        "lexicon",
        "--config",
        cfgPath,
        "--preview",
        "--data-version",
        "2026.10.01-1",
        "--build-date",
        "2026-10-30",
        "--out",
        distDir,
      ],
      { encoding: "utf8" },
    ),
  );
  fs.mkdirSync(path.dirname(path.resolve(outFile)), { recursive: true });
  fs.copyFileSync(buildOut.result.pack_path, outFile);
  console.log(`Built fixture pack: ${outFile}`);
} finally {
  fs.rmSync(tmpDir, { recursive: true, force: true });
}
