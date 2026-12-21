#!/usr/bin/env node
// Builds the deterministic 29-entry fixture .wpk using the compiled `wurda` CLI
// (with `authoring` feature). Pass `--with-inscriptions <out-ins-wpk>` to include
// the verbatim extra entries required by DR 207, DR 12, Bo KJ73, and the name
// builder fixture, plus a matching fixture inscriptions pack.

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "..", "..");

function parseArgs(argv) {
  const cliBin = argv[0];
  const outFile = argv[1];
  let outIns = null;
  for (let i = 2; i < argv.length; i += 2) {
    if (argv[i] === "--with-inscriptions" && argv[i + 1]) {
      outIns = argv[i + 1];
    } else {
      throw new Error(`Unexpected argument: ${argv[i]}`);
    }
  }
  if (!cliBin || !outFile) {
    throw new Error(
      "Usage: node wasm/tests/build-fixture.mjs <wurda-bin> <out-wpk> [--with-inscriptions <out-ins-wpk>]",
    );
  }
  return { cliBin, outFile, outIns };
}

function mergeTsv(basePath, extraPath) {
  const baseLines = fs.readFileSync(basePath, "utf8").trimEnd().split("\n");
  const header = baseLines[0];
  const rows = new Set(baseLines.slice(1).filter(Boolean));
  const extraLines = fs.readFileSync(extraPath, "utf8").trimEnd().split("\n");
  for (const line of extraLines.slice(1)) {
    if (line.trim()) rows.add(line);
  }
  const sorted = Array.from(rows).sort();
  return [header, ...sorted].join("\n") + "\n";
}

const { cliBin, outFile, outIns } = parseArgs(process.argv.slice(2));
const fixDir = path.join(repoRoot, "tests/fixture");
const wasmFixDir = path.join(repoRoot, "wasm/tests/fixtures");
const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "wurda-wasm-fixture-"));

try {
  let raw = fs.readFileSync(path.join(fixDir, "gem-pro-subset.jsonl"), "utf8");
  if (outIns) {
    const extra = fs.readFileSync(path.join(wasmFixDir, "inscriptions-lexicon-extra.jsonl"), "utf8");
    raw = `${raw.trimEnd()}\n${extra.trimEnd()}\n`;
  }
  const gzPath = path.join(tmpDir, "gem-pro-subset.jsonl.gz");
  fs.writeFileSync(gzPath, gzipSync(Buffer.from(raw, "utf8"), { mtime: 0 }));

  const repoDir = path.join(tmpDir, "repo");
  fs.mkdirSync(path.join(repoDir, "config"), { recursive: true });
  fs.mkdirSync(path.join(repoDir, "ids"), { recursive: true });
  const idsOut = path.join(repoDir, "ids/gem-pro.tsv");
  if (outIns) {
    fs.writeFileSync(
      idsOut,
      mergeTsv(
        path.join(fixDir, "ids/gem-pro.tsv"),
        path.join(wasmFixDir, "inscriptions-ids-extra.tsv"),
      ),
      "utf8",
    );
    fs.mkdirSync(path.join(repoDir, "data/gem-pro"), { recursive: true });
    fs.copyFileSync(
      path.join(wasmFixDir, "name-elements.yaml"),
      path.join(repoDir, "data/gem-pro/name-elements.yaml"),
    );
  } else {
    fs.copyFileSync(path.join(fixDir, "ids/gem-pro.tsv"), idsOut);
  }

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
  const updatedCfg = cfgRaw
    .replace(/extract_sha256\s*=\s*"[^"]+"/, `extract_sha256 = "${zstSha}"`)
    .replace(/extract_content_sha256\s*=\s*"[^"]+"/, `extract_content_sha256 = "${contentSha}"`);
  if (!updatedCfg.includes(zstSha) || !updatedCfg.includes(contentSha)) {
    throw new Error("Failed to substitute extract checksums in fixture config/build.toml");
  }
  fs.writeFileSync(cfgPath, updatedCfg, "utf8");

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
  const absOutFile = path.resolve(outFile);
  fs.mkdirSync(path.dirname(absOutFile), { recursive: true });
  fs.copyFileSync(buildOut.result.pack_path, absOutFile);
  console.log(`Built fixture pack: ${outFile} (content_sha256=${contentSha})`);

  if (outIns) {
    const goldenDir = path.join(fixDir, "inscriptions-golden");
    const corpusDir = path.join(tmpDir, "inscriptions-corpus");
    fs.mkdirSync(path.join(corpusDir, "inscriptions"), { recursive: true });
    fs.cpSync(path.join(goldenDir, "config"), path.join(corpusDir, "config"), { recursive: true });
    fs.cpSync(path.join(goldenDir, "schemas"), path.join(corpusDir, "schemas"), { recursive: true });
    fs.copyFileSync(path.join(goldenDir, "reviewers.yaml"), path.join(corpusDir, "reviewers.yaml"));
    fs.copyFileSync(path.join(goldenDir, "LICENSE"), path.join(corpusDir, "LICENSE"));
    fs.copyFileSync(path.join(goldenDir, "ATTRIBUTION.md"), path.join(corpusDir, "ATTRIBUTION.md"));
    for (const file of ["dr-207.json", "bo-kj73.json"]) {
      fs.copyFileSync(
        path.join(goldenDir, "inscriptions", file),
        path.join(corpusDir, "inscriptions", file),
      );
    }
    fs.copyFileSync(
      path.join(wasmFixDir, "dr-12.json"),
      path.join(corpusDir, "inscriptions", "dr-12.json"),
    );

    const insDistDir = path.join(tmpDir, "ins-dist");
    const insOut = JSON.parse(
      execFileSync(
        cliBin,
        [
          "--json",
          "build",
          "inscriptions",
          "--corpus",
          corpusDir,
          "--lexicon",
          absOutFile,
          "--out",
          insDistDir,
          "--data-version",
          "2026.12.19-fixture",
        ],
        { encoding: "utf8" },
      ),
    );
    const absOutIns = path.resolve(outIns);
    fs.mkdirSync(path.dirname(absOutIns), { recursive: true });
    fs.copyFileSync(insOut.result.pack_path, absOutIns);
    console.log(
      `Built fixture inscriptions pack: ${outIns} (inscriptions=${insOut.result.inscriptions}, attested=${insOut.result.attested_entries})`,
    );
  }
} finally {
  fs.rmSync(tmpDir, { recursive: true, force: true });
}
