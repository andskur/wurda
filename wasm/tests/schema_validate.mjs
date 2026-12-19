// Zero-dependency Draft 2020-12 JSON Schema subset validator covering every
// keyword used in schemas/cli/envelope.schema.json.

import assert from "node:assert/strict";

function jsonType(value) {
  if (value === null) return "null";
  if (Array.isArray(value)) return "array";
  if (typeof value === "number") return Number.isInteger(value) ? "integer" : "number";
  return typeof value;
}

function matchesType(value, expected) {
  const actual = jsonType(value);
  if (actual === expected) return true;
  if (expected === "number" && actual === "integer") return true;
  return false;
}

function resolveRef(root, ref) {
  if (!ref.startsWith("#/")) {
    throw new Error(`Unsupported $ref: ${ref}`);
  }
  const parts = ref.slice(2).split("/");
  let cur = root;
  for (const part of parts) {
    const key = part.replace(/~1/g, "/").replace(/~0/g, "~");
    if (cur === null || typeof cur !== "object" || !(key in cur)) {
      throw new Error(`Unresolvable $ref: ${ref}`);
    }
    cur = cur[key];
  }
  return cur;
}

export function validateSchema(root, schema, value, ptr = "", errors = []) {
  if (schema.$ref) {
    return validateSchema(root, resolveRef(root, schema.$ref), value, ptr, errors);
  }
  if (schema.const !== undefined && !Object.is(value, schema.const)) {
    errors.push(`${ptr || "/"}: expected const ${JSON.stringify(schema.const)}, got ${JSON.stringify(value)}`);
  }
  if (schema.enum && !schema.enum.some((item) => JSON.stringify(item) === JSON.stringify(value))) {
    errors.push(`${ptr || "/"}: ${JSON.stringify(value)} not in enum ${JSON.stringify(schema.enum)}`);
  }
  if (schema.type !== undefined) {
    const types = Array.isArray(schema.type) ? schema.type : [schema.type];
    if (!types.some((t) => matchesType(value, t))) {
      errors.push(`${ptr || "/"}: expected type ${types.join("|")}, got ${jsonType(value)}`);
      return errors;
    }
  }
  if (typeof value === "string" && schema.minLength !== undefined && value.length < schema.minLength) {
    errors.push(`${ptr || "/"}: string length ${value.length} < minLength ${schema.minLength}`);
  }
  if (typeof value === "number" && schema.minimum !== undefined && value < schema.minimum) {
    errors.push(`${ptr || "/"}: number ${value} < minimum ${schema.minimum}`);
  }
  if (Array.isArray(value) && schema.items) {
    value.forEach((item, i) => validateSchema(root, schema.items, item, `${ptr}/${i}`, errors));
  }
  if (value !== null && typeof value === "object" && !Array.isArray(value)) {
    if (schema.required) {
      for (const req of schema.required) {
        if (!(req in value)) {
          errors.push(`${ptr || "/"}: missing required property '${req}'`);
        }
      }
    }
    if (schema.properties) {
      for (const [key, propSchema] of Object.entries(schema.properties)) {
        if (key in value) {
          validateSchema(root, propSchema, value[key], `${ptr}/${key}`, errors);
        }
      }
    }
    if (schema.additionalProperties === false && schema.properties) {
      for (const key of Object.keys(value)) {
        if (!(key in schema.properties)) {
          errors.push(`${ptr || "/"}: unexpected additional property '${key}'`);
        }
      }
    } else if (schema.additionalProperties && typeof schema.additionalProperties === "object") {
      for (const [key, propVal] of Object.entries(value)) {
        if (!schema.properties || !(key in schema.properties)) {
          validateSchema(root, schema.additionalProperties, propVal, `${ptr}/${key}`, errors);
        }
      }
    }
  }
  if (schema.oneOf) {
    const matches = schema.oneOf.filter((branch) => validateSchema(root, branch, value, ptr, []).length === 0).length;
    if (matches !== 1) {
      errors.push(`${ptr || "/"}: expected exactly 1 oneOf branch to match, got ${matches}`);
    }
  }
  if (schema.not) {
    if (validateSchema(root, schema.not, value, ptr, []).length === 0) {
      errors.push(`${ptr || "/"}: matched forbidden 'not' schema`);
    }
  }
  if (schema.if) {
    const condOk = validateSchema(root, schema.if, value, ptr, []).length === 0;
    if (condOk && schema.then) {
      validateSchema(root, schema.then, value, ptr, errors);
    } else if (!condOk && schema.else) {
      validateSchema(root, schema.else, value, ptr, errors);
    }
  }
  if (schema.allOf) {
    for (const sub of schema.allOf) {
      validateSchema(root, sub, value, ptr, errors);
    }
  }
  return errors;
}

export function assertValidEnvelope(schema, envelope, label) {
  const errors = validateSchema(schema, schema, envelope);
  assert.equal(errors.length, 0, `Schema validation failed for ${label}:\n${errors.join("\n")}`);
}

export function runValidatorSelfTests(schema) {
  const badSearch = {
    format: 1,
    wurda: "0.1.0",
    command: "search",
    ok: true,
    error: null,
    result: { hits: [123], truncated: false },
  };
  assert.ok(validateSchema(schema, schema, badSearch).length > 0, "validator must reject bad search hit");

  const extraKey = {
    format: 1,
    wurda: "0.1.0",
    command: "scripts",
    ok: true,
    error: null,
    result: [],
    unexpected: true,
  };
  assert.ok(validateSchema(schema, schema, extraKey).length > 0, "validator must reject extra top-level key");

  const badOk = {
    format: 1,
    wurda: "0.1.0",
    command: "info",
    ok: true,
    error: null,
    result: null,
  };
  assert.ok(validateSchema(schema, schema, badOk).length > 0, "validator must reject ok:true with null result");
}
