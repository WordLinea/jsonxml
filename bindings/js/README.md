# jsonxml-rs

Edit XML as ordered JSON in Node.js and browsers. Text nodes and elements
share an array, so inline markup stays in place when you change the text.

Pass XML and XSD as JavaScript strings. Unpaired UTF-16 surrogates cause
an error before conversion to UTF-8.

[Guide](https://github.com/WordLinea/jsonxml/blob/main/docs/guide.md) · [Source](https://github.com/WordLinea/jsonxml) · [License](https://github.com/WordLinea/jsonxml/blob/main/LICENSE)

```sh
npm install jsonxml-rs
```

## Edit an attribute

The `:@` object holds attributes. Each key starts with `@_` and each value
is a string, including IDs with leading zeros.

```ts
import { toJson, toXml } from "jsonxml-rs";

const tree = toJson('<code id="007">A</code>');
const attrs = tree[0][":@"];
if (attrs) attrs["@_id"] = "008";
console.log(toXml(tree)); // <code id="008">A</code>
```

## Validate with XSD

Compile a self-contained XSD once. Use `validate` for XML you already have
and `schema.toXml` to validate an edited tree as you serialize it.

```ts
import { Schema, toJson } from "jsonxml-rs";

const schema = new Schema(`<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
  <xs:element name="count" type="xs:positiveInteger"/>
</xs:schema>`);
schema.validate("<count>2</count>");
const shape = schema.jsonSchema();
const xml = schema.toXml(toJson("<count>3</count>"));
```

`jsonSchema()` returns a Draft 2020-12 schema for the JSON structure.
Only the XML checks enforce XSD 1.1 assertions. Invalid XML or a failed
assertion throws an error.

## Browser

Initialize WebAssembly once before calling the same API.

```ts
import { init, toJson, toXml } from "jsonxml-rs/web";

await init();
console.log(toXml(toJson("<p>Fly <b>due</b> east.</p>")));
```

The default loader resolves `jsonxml_bg.wasm` next to the generated JavaScript.
If your bundler serves it elsewhere, pass a `URL` or the module bytes to `init`.

## Runtime support

Node.js 20.19+ uses a native addon on macOS, Windows and Linux (glibc 2.28+)
for x64 and ARM64. Other targets use the bundled WebAssembly module.
All conversion and validation calls are synchronous.
