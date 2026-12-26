import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as node from "jsonxml-rs";
import * as web from "jsonxml-rs/web";

const xsd = readFileSync(new URL("../../../tests/data/paragraph.xsd", import.meta.url), "utf8");
const input = '<p id="007">往 <b>东</b> 飞 🐦</p>';
await web.init(readFileSync(new URL("../wasm/jsonxml_bg.wasm", import.meta.url)));

for (const [name, api] of Object.entries({ node, web })) {
  test(`${name} preserves mixed content and escapes edits`, () => {
    const tree = api.toJson(input);
    assert.equal(tree[0][":@"]["@_id"], "007");
    assert.equal(api.toXml(tree), input);
    tree[0].p[2]["#text"] = " & west.";
    assert.equal(api.toXml(tree), '<p id="007">往 <b>东</b> &amp; west.</p>');
  });

  test(`${name} reuses a compiled schema and enforces XSD 1.1`, () => {
    const schema = new api.Schema(xsd);
    schema.validate(input);
    assert.equal(schema.jsonSchema().$schema, "https://json-schema.org/draft/2020-12/schema");
    const invalid = "<p><b/></p>";
    assert.throws(() => schema.validate(invalid), /assertion/);
    assert.throws(() => schema.toXml(api.toJson(invalid)), /assertion/);
    assert.equal(schema.toXml(api.toJson(input)), input);
  });

  test(`${name} throws on malformed documents and schemas`, () => {
    assert.throws(() => api.toJson("<p>"));
    assert.throws(() => api.toXml([]), /one root/);
    assert.throws(() => new api.Schema("<"));
  });
}
