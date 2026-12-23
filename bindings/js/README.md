# jsonxml-rs

Convert XML to editable, ordered JSON in Node.js or the browser. Text and child
elements share an array. Attribute values stay strings.

```ts
import { Schema, toJson, toXml } from "jsonxml-rs";

const tree = toJson('<code id="007">A</code>');
tree[0][":@"]!["@_id"] = "008";
console.log(toXml(tree)); // <code id="008">A</code>

const schema = new Schema(`<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
  <xs:element name="count" type="xs:positiveInteger"/>
</xs:schema>`);
schema.validate("<count>2</count>");
const shape = schema.jsonSchema();
const xml = schema.toXml(toJson("<count>3</count>"));
```

Pass a self-contained XSD string to `Schema`. Reuse the compiled schema to
validate multiple documents. Invalid input throws an error. JSON Schema
describes the tree structure. Call `validate` or `schema.toXml` to enforce
XSD 1.1 assertions.

## Browser

Initialize WebAssembly once before calling the same API.

```ts
import { init, toJson, toXml } from "jsonxml-rs/web";

await init();
console.log(toXml(toJson("<p>Fly <b>due</b> east.</p>")));
```

The default loader resolves `jsonxml_bg.wasm` next to the generated JavaScript.
If your bundler serves it elsewhere, pass its URL to `init`. Node.js loads
the native addon when the package includes a matching build and uses the
bundled WebAssembly module otherwise.
