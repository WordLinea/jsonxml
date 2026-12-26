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
    assert.throws(() => api.toJson(new String("<p/>")), TypeError);
  });

  test(`${name} rejects unpaired surrogates before UTF-8 conversion`, () => {
    const schema = new api.Schema(xsd);
    for (const unit of ["\ud800", "\udfff"]) {
      const xml = `<p><b>${unit}</b></p>`;
      assert.throws(() => api.toJson(xml), /surrogate/);
      assert.throws(() => schema.validate(xml), /surrogate/);
      const tree = [{ p: [{ b: [{ "#text": unit }] }] }];
      assert.throws(() => api.toXml(tree));
      assert.throws(() => schema.toXml(tree));
      const invalidXsd = xsd.replace("<xs:sequence>", `<!--${unit}--><xs:sequence>`);
      assert.throws(() => new api.Schema(invalidXsd), /surrogate/);
    }
    const valid = "<p><b>🐦\ufffd</b></p>";
    assert.equal(schema.toXml(api.toJson(valid)), valid);
  });
}
