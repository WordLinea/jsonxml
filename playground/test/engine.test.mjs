import { test } from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import init, * as engine from "../dist/engine/jsonxml.js";
import { execute, MAX_BYTES } from "../src/operations.mjs";
import { samples } from "../src/samples.mjs";

await init({ module_or_path: await readFile(new URL("../dist/engine/jsonxml_bg.wasm", import.meta.url)) });

test("every example converts and round-trips through the actual browser engine", () => {
  for (const sample of Object.values(samples)) {
    const tree = execute(engine, { mode: "convert", direction: "xml", input: sample.xml });
    const xml = execute(engine, { mode: "convert", direction: "json", input: tree });
    assert.deepEqual(JSON.parse(engine.toJson(xml)), JSON.parse(tree));
  }
});

test("mixed text order and leading-zero identifiers survive", () => {
  const tree = JSON.parse(execute(engine, { mode: "convert", direction: "xml", input: samples.mixed.xml }));
  assert.deepEqual(tree[0].p, [{ "#text": "Fly " }, { b: [{ "#text": "due" }] }, { "#text": " east." }]);
  assert.match(engine.toJson(samples.attributes.xml), /007/);
});

test("every sample validates and generates a Draft 2020-12 schema", () => {
  for (const sample of Object.values(samples)) {
    assert.doesNotThrow(() => execute(engine, { mode: "validate", input: sample.xml, xsd: sample.xsd }));
    const shape = JSON.parse(execute(engine, { mode: "schema", input: sample.xsd }));
    assert.equal(shape.$schema, "https://json-schema.org/draft/2020-12/schema");
  }
});

test("invalid XML, JSON, schema and failed assertions produce errors", () => {
  assert.throws(() => execute(engine, { mode: "convert", direction: "xml", input: "<p>" }));
  assert.throws(() => execute(engine, { mode: "convert", direction: "json", input: "{" }));
  assert.throws(() => execute(engine, { mode: "schema", input: "<x/>" }));
  assert.throws(() => execute(engine, { mode: "validate", input: "<p><b/></p>", xsd: samples.mixed.xsd }));
});

test("oversized documents and missing inputs are rejected", () => {
  assert.throws(() => execute(engine, { mode: "convert", direction: "xml", input: "x".repeat(MAX_BYTES + 1) }), /2 MB/);
  assert.throws(() => execute(engine, { mode: "convert", direction: "xml", input: " " }), /Add a document/);
  assert.throws(() => execute(engine, { mode: "validate", input: "<p/>", xsd: "" }), /Add an XSD/);
});

test("unpaired surrogates are rejected before the Wasm conversion", () => {
  const convert = (input) => execute(engine, { mode: "convert", direction: "xml", input });
  assert.throws(() => convert("<p>\ud800</p>"), /surrogate/);
  assert.throws(() => execute(engine, {
    mode: "validate", input: "<p/>", xsd: "<schema>\udfff</schema>",
  }), /surrogate/);
  assert.equal(JSON.parse(convert("<p>🐦\ufffd</p>"))[0].p[0]["#text"], "🐦\ufffd");
});
