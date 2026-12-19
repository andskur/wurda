#!/usr/bin/env node
// Generates wasm/types.d.ts deterministically from schemas/cli JSON Schemas.
// Zero external dependencies. Pass --check to fail on drift.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "..", "..");
const envelopePath = path.join(repoRoot, "schemas/cli/envelope.schema.json");
const requestsPath = path.join(repoRoot, "schemas/cli/requests.schema.json");
const outPath = path.join(repoRoot, "wasm/types.d.ts");

function refName(ref) {
  const prefix = "#/$defs/";
  if (!ref.startsWith(prefix)) {
    throw new Error(`Unsupported $ref: ${ref}`);
  }
  return ref.slice(prefix.length);
}

function formatKey(key) {
  return /^[A-Za-z_$][A-Za-z0-9_$]*$/.test(key) ? key : JSON.stringify(key);
}

function schemaToTs(schema, indent = "") {
  if (schema.$ref) {
    return refName(schema.$ref);
  }
  if (schema.const !== undefined) {
    return JSON.stringify(schema.const);
  }
  if (schema.enum) {
    return schema.enum.map((v) => JSON.stringify(v)).join(" | ");
  }
  if (schema.oneOf) {
    return schema.oneOf.map((branch) => schemaToTs(branch, indent)).join(" | ");
  }
  if (Array.isArray(schema.type)) {
    return schema.type.map((t) => primitiveOrComposite({ ...schema, type: t }, indent)).join(" | ");
  }
  return primitiveOrComposite(schema, indent);
}

function primitiveOrComposite(schema, indent) {
  switch (schema.type) {
    case "string":
      return "string";
    case "integer":
    case "number":
      return "number";
    case "boolean":
      return "boolean";
    case "null":
      return "null";
    case "array": {
      const itemTs = schema.items ? schemaToTs(schema.items, indent) : "unknown";
      const wrapped = itemTs.includes(" | ") ? `(${itemTs})` : itemTs;
      return `${wrapped}[]`;
    }
    case "object": {
      const props = schema.properties ?? {};
      const keys = Object.keys(props);
      if (keys.length === 0) {
        if (schema.additionalProperties && typeof schema.additionalProperties === "object") {
          return `Record<string, ${schemaToTs(schema.additionalProperties, indent)}>`;
        }
        return "Record<string, unknown>";
      }
      const req = new Set(schema.required ?? []);
      const innerIndent = `${indent}  `;
      const lines = keys.map((key) => {
        const opt = req.has(key) ? "" : "?";
        const val = schemaToTs(props[key], innerIndent);
        return `${innerIndent}${formatKey(key)}${opt}: ${val};`;
      });
      return `{\n${lines.join("\n")}\n${indent}}`;
    }
    default:
      throw new Error(`Unsupported schema node: ${JSON.stringify(schema)}`);
  }
}

function emitDefs(defs) {
  return Object.entries(defs).map(([name, schema]) => {
    const body = schemaToTs(schema, "");
    if (schema.type === "object" && !schema.oneOf && body.startsWith("{\n")) {
      return `export interface ${name} ${body}`;
    }
    return `export type ${name} = ${body};`;
  });
}

function generate() {
  const envelopeSchema = JSON.parse(fs.readFileSync(envelopePath, "utf8"));
  const requestsSchema = JSON.parse(fs.readFileSync(requestsPath, "utf8"));
  const commands = envelopeSchema.properties.command.enum.map((c) => JSON.stringify(c)).join(" | ");

  const chunks = [
    "// GENERATED FILE - DO NOT EDIT.",
    "// Run `node wasm/scripts/generate-types.mjs` after editing schemas/cli/*.schema.json.",
    "",
    `export type WurdaCommand = ${commands};`,
    "",
    "export interface EnvelopeOk<T, C extends WurdaCommand = WurdaCommand> {",
    "  format: 1;",
    "  wurda: string;",
    "  command: C;",
    "  ok: true;",
    "  result: T;",
    "  error: null;",
    "}",
    "",
    "export interface EnvelopeErr<C extends WurdaCommand = WurdaCommand> {",
    "  format: 1;",
    "  wurda: string;",
    "  command: C;",
    "  ok: false;",
    "  result: null;",
    "  error: WurdaError;",
    "}",
    "",
    "export type Envelope<T, C extends WurdaCommand = WurdaCommand> = EnvelopeOk<T, C> | EnvelopeErr<C>;",
    "",
    "// --- Response types from schemas/cli/envelope.schema.json ---",
    "",
    ...emitDefs(envelopeSchema.$defs).map((line) => `${line}\n`),
    "// --- Request types from schemas/cli/requests.schema.json ---",
    "",
    ...emitDefs(requestsSchema.$defs).map((line) => `${line}\n`),
  ];

  return chunks.join("\n").replace(/\n{3,}/g, "\n\n");
}

const generated = generate();
if (process.argv.includes("--check")) {
  if (!fs.existsSync(outPath)) {
    console.error(`Missing ${path.relative(repoRoot, outPath)}; run node wasm/scripts/generate-types.mjs`);
    process.exit(1);
  }
  const existing = fs.readFileSync(outPath, "utf8");
  if (existing !== generated) {
    console.error(`${path.relative(repoRoot, outPath)} is out of date; run node wasm/scripts/generate-types.mjs`);
    process.exit(1);
  }
  console.log("wasm/types.d.ts is up to date.");
} else {
  fs.writeFileSync(outPath, generated, "utf8");
  console.log(`Wrote ${path.relative(repoRoot, outPath)} (${generated.length} bytes).`);
}
