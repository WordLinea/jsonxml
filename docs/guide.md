# jsonxml guide

**jsonxml** is a safe Rust library and CLI for working with XML in JSON. It keeps text and child elements in a single array so you can edit mixed content without losing the order.

Give it an XML Schema Definition (XSD) file to generate a **Draft 2020-12 JSON Schema** for that tree. Check the structure while editing or generating data, then validate the finished XML against the original XSD.

[Quick start](#try-a-round-trip) · [Rust](#convert-xml-in-rust) · [TypeScript and Python](#typescript-and-python) · [Go](#use-the-cli-from-other-languages) · [CLI](#cli) · [Benchmarks](#benchmarks)

## Install

Use Rust 1.88 or later. Add the library to your Rust project.

```sh
cargo add jsonxml@0.1.6
```

To use the command line, install the binary from crates.io.

```sh
cargo install jsonxml --version 0.1.6 --locked
```

## Try a round trip

```sh
printf '%s' '<p>Fly <b>due</b> east.</p>' | jsonxml to-json
```

```json
[{"p": [
  {"#text": "Fly "},
  {"b": [{"#text": "due"}]},
  {"#text": " east."}
]}]
```

The outer array holds one root. Each element contains its children in document order. Attributes live under `:@` with an `@_` prefix. Values stay strings, so a code like `007` keeps its leading zeros. The `to-xml` command expects the same ordered tree that `to-json` produces.

```sh
printf '%s' '<code id="007">A</code>' | jsonxml to-json | jsonxml to-xml
# <code id="007">A</code>
```

## Convert XML in Rust

Use `xml::Document` when you need JSON text. It borrows the XML input and writes JSON directly from the parsed nodes. Use `xml::from_str` for an editable tree.

```rust
use jsonxml::{stringify, xml};

let document = xml::Document::parse("<p>Fly <b>due</b> east.</p>")?;
let json = document.to_json()?;
assert_eq!(json, stringify(&document.to_value())?);
# jsonxml::Result::Ok(())
```

## Edit JSON incrementally in Rust

When you need JSON after every edit, build a `JsonBuffer` once. If you already have JSON text, give it the owned string. The buffer validates and indexes the bytes in place, skipping the intermediate `Value` tree.

```rust
use jsonxml::{JsonBuffer, Value};

let input = String::from(r#"[{"id":"007","status":"new"}]"#);
let mut doc = JsonBuffer::from_json(input)?;
doc.replace("/0/status", &Value::String("sent".into()))?;
assert_eq!(doc.as_str(), r#"[{"id":"007","status":"sent"}]"#);
# jsonxml::Result::Ok(())
```

`from_json` trims outer whitespace and preserves key order, whitespace inside containers and number spelling. It accepts up to 256 nested containers. For repeated keys, JSON Pointers address the last occurrence. A replacement uses the same compact encoding as `stringify`.

If you already have a `Value`, use `JsonBuffer::new` to get compact output with sorted keys. Both constructors index large containers up front and expand small nested ones on demand. [Setup time and memory](https://github.com/WordLinea/jsonxml/blob/v0.1.5/reports/indexing.md) include the first edit and a sweep across a million rows.

```rust
use jsonxml::{JsonBuffer, Value, parse, xml};

let mut doc = JsonBuffer::new(&xml::from_str(r#"<p id="007">Fly <b>due</b> east.</p>"#)?)?;
doc.replace("/0/:@/@_id", &Value::String("008".into()))?;
doc.replace_text("/0/p/2/#text", 1..5, "west")?;

let json = doc.as_str(); // Borrow the complete result until the next edit.
assert_eq!(xml::to_string(&parse(json)?)?, r#"<p id="008">Fly <b>due</b> west.</p>"#);
let owned = doc.into_string(); // Move the same allocation out of the buffer.
# jsonxml::Result::Ok(())
```

`replace` accepts a JSON Pointer to an existing value. Use an empty pointer for the root, `~1` for a slash and `~0` for a tilde in a key. Replace a whole container to add or remove members. `replace_text` takes UTF-8 byte offsets in the decoded string. Invalid edits leave the buffer unchanged.

Borrowing the output costs O(1). A change in encoded length can move the remaining bytes. For strings with JSON escapes, a text edit decodes and re-encodes that string. Use `doc.as_str().to_owned()` if you need an independent snapshot across future edits.

For one result after many edits, change a `Value` and call `stringify` once. This avoids the index and its storage for each child and object key. [Compare the costs](https://github.com/WordLinea/jsonxml/blob/v0.1.4/reports/edits.md).

### Stream a large document

If the destination accepts slices, split the buffer once. A growing field near the start of a large document then moves bytes within the affected chunks. Iterate the chunks in order to write the complete JSON.

```rust
use jsonxml::{JsonBuffer, Value};
use std::io::Write;

let mut doc = JsonBuffer::from_json(r#"{"status":"new"}"#.into())?.into_chunked();
doc.replace("/status", &Value::String("processed".into()))?;
let mut out = std::io::stdout().lock();
for part in doc.chunks() {
    out.write_all(part.as_bytes())?;
}
# jsonxml::Result::Ok(())
```

Splitting a large buffer copies the text into UTF-8 chunks once. Each slice can end inside a JSON token. Locating an edit scans chunk lengths, and edits spanning several chunks rebuild the affected region. Borrowing slices avoids joining them. Reading or transmitting every byte still takes time proportional to the document size. [Large-document measurements](https://github.com/WordLinea/jsonxml/blob/v0.1.4/reports/large-edits.md).

## Use a schema in Rust

This schema requires one bold element. An XSD 1.1 assertion also requires the text inside it to have at least one character.

```rust
use jsonxml::{Schema, Validator, xml};

fn main() -> jsonxml::Result<()> {
    let schema = Schema::compile(r#"
        <xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
          <xs:element name="p">
            <xs:complexType mixed="true">
              <xs:sequence>
                <xs:element name="b" type="xs:string"/>
              </xs:sequence>
              <xs:assert test="string-length(b) gt 0"/>
            </xs:complexType>
          </xs:element>
        </xs:schema>"#)?;

    let shape = Validator::compile(&schema.json_schema()?)?;
    let input = "<p>Fly <b>due</b> east.</p>";
    let tree = xml::from_str(input)?;
    shape.validate(&tree)?;
    assert_eq!(schema.to_xml(&tree)?, input);

    // The tree has the right structure. The XPath assertion catches the empty text.
    let empty = xml::from_str("<p>Fly <b/> east.</p>")?;
    assert!(shape.is_valid(&empty));
    assert!(schema.to_xml(&empty).is_err());
    Ok(())
}
```

Compile `Schema` and `Validator` once and reuse them across threads. Use `schema.validate_xml(input)?` to check an XML string directly, or `schema.to_xml(&tree)?` to validate before returning XML.

## TypeScript and Python

The [npm package](https://github.com/WordLinea/jsonxml/tree/main/bindings/js)
and [Python package](https://github.com/WordLinea/jsonxml/tree/main/bindings/python)
use the same ordered tree. Both take a self-contained XSD string. For an XSD
that imports local files, use the [CLI](#cli) or [Rust catalog](#offline-resolution).

| Operation | TypeScript | Python |
| --- | --- | --- |
| Parse XML | `toJson(xml)` | `to_json(xml)` |
| Serialize a tree | `toXml(tree)` | `to_xml(tree)` |
| Compile an XSD | `new Schema(xsd)` | `Schema(xsd)` |
| Validate XML | `schema.validate(xml)` | `schema.validate(xml)` |
| Generate JSON Schema | `schema.jsonSchema()` | `schema.json_schema()` |
| Serialize and validate | `schema.toXml(tree)` | `schema.to_xml(tree)` |

## Use the CLI from other languages

Install the [CLI](#install) on your `PATH`. Pass the document on stdin, read the result from stdout and check the exit status. Diagnostics go to stderr.

<details>
<summary><strong>Go</strong> · Decode attributes into a typed struct</summary>

```go
package main

import (
	"encoding/json"
	"fmt"
	"log"
	"os"
	"os/exec"
	"strings"
)

func main() {
	cmd := exec.Command("jsonxml", "to-json")
	cmd.Stdin = strings.NewReader(`<code id="007">A</code>`)
	cmd.Stderr = os.Stderr
	data, err := cmd.Output()
	if err != nil {
		log.Fatal(err)
	}

	var tree []struct {
		Attrs map[string]string `json:":@"`
	}
	if err := json.Unmarshal(data, &tree); err != nil {
		log.Fatal(err)
	}
	fmt.Println(tree[0].Attrs["@_id"]) // 007
}
```

</details>

For batch validation, run `jsonxml filter FILE.schema.json` once and send one compact JSON tree per line. Close stdin after the last line and collect the results in input order.

## CLI

Run this example in a checkout of the repository. The sample XSD includes a local file and imports a second namespace through the catalog.

```sh
XSD=tests/data/shipment.xsd
CATALOG=tests/data/catalog.json
jsonxml schema "$XSD" "$CATALOG" > shipment.schema.json
jsonxml validate "$XSD" "$CATALOG" < tests/data/order.xml
jsonxml to-json < tests/data/order.xml > order.json
jsonxml check shipment.schema.json < order.json
jsonxml to-xml "$XSD" "$CATALOG" < order.json
jsonxml filter shipment.schema.json < order.json
```

| Command | What it does |
| --- | --- |
| `schema FILE.xsd [catalog.json]` | Write the structural JSON Schema to stdout and projection notes to stderr. |
| `validate FILE.xsd [catalog.json]` | Check XML from stdin against XSD 1.1. |
| `to-json` | Read XML and emit a single ordered JSON tree. |
| `check FILE.schema.json` | Validate one JSON tree from stdin. |
| `to-xml [FILE.xsd [catalog.json]]` | Encode one tree and apply XSD validation when supplied. |
| `filter FILE.schema.json` | Compile once and emit `true` or `false` for each line of JSON. |

Single-document errors return a nonzero exit status. `filter` emits `false` for each line containing malformed JSON or invalid UTF-8 and continues with the next line.

Local JSON Schema `$ref` fragments are percent-decoded once before resolving JSON Pointer escapes. In `#/$defs/a%20b` the key is `a b`. Buffer edit pointers use plain JSON Pointer syntax, so `/a%20b` selects the literal key `a%20b`.

## What each check covers

| Layer | Coverage and limits |
| --- | --- |
| **XML validation** | [Nimloth 0.3.0](https://docs.rs/nimloth-xsd/0.3.0/nimloth_xsd/) checks the XSD grammar, element order, typed values, facets, identity constraints, type alternatives and XPath assertions. |
| **XSD to JSON Schema** | The projection describes elements, attributes, recursion and occurrence constraints. It approximates sequences, wildcard content and types that depend on context. Use one entry schema with its includes and imports. Read `schema.projection()?.diagnostics()` for notes. |
| **JSON validation** | The compiled validator supports the projection's subset of Draft 2020-12. It indexes alternatives by required keys. Local references, object and array rules, counted `contains`, composition, conditionals, enums, bounds and regex-lite patterns are supported. Unknown assertion keywords return an error. Numbers use `f64`. |
| **XML round trips** | The codec keeps text, child order, attributes, comments, processing instructions and namespace bindings inside the root. Attribute order, entity spelling and CDATA boundaries can change. Keep the original bytes for signed documents. |

The projection uses local element names for the entry namespace and schema prefixes for other namespaces. Alternate prefixes, comments, processing instructions and indentation text in element-only content can fall outside that JSON shape. For existing XML, use `validate_xml` directly.

### Offline resolution

Use trusted schema files and catalogs. `Schema::from_path` resolves relative imports and includes from the containing XSD. A catalog maps URIs to local paths relative to the catalog file, for example `{"urn:library:tags":"tags.xsd"}`. The resolver performs no network requests.

`Schema::from_paths` accepts an ordered set of entry documents for XML validation. `validate_xml` ignores schema locations supplied by instances. For a trusted local collection, `validate_local(path, root)` also resolves hints within that directory or through explicit catalog mappings.

## Compatibility

The release build agreed with **41,176 of 41,389 eligible W3C XSD 1.1 expectations (99.49%)**. Four schemas were accepted against an invalid expectation, 104 were rejected against a valid expectation and 105 instances were blocked. Strict wildcard restrictions account for 195 of those 213 differences. See the [test breakdown and reproduction steps](https://github.com/WordLinea/jsonxml/blob/v0.1.6/reports/xsd11.md).

This measures the XML engine. Separately, all 11,547 accepted single-document schemas expected to be valid produced a compilable JSON projection. A successful JSON check still needs a final XML check for XSD semantics.

## Benchmarks

See the [stage breakdown, p95 times and reproduction steps](https://github.com/WordLinea/jsonxml/blob/v0.1.3/reports/benchmarks.md) for library versions and output sizes.

### Run your own benchmarks

Measure conversion on one XML document from stdin.

```sh
cargo run --release --locked --example bench -- --xml < tests/data/order.xml
```

The crate and its eight locked dependencies forbid unsafe Rust. To test the crate and benchmark validation, start in the repository root with `shipment.schema.json` and `order.json` from the CLI example.

```sh
cargo test --locked
cargo test --locked --example w3c
cargo clippy --all-targets --locked -- -D warnings
cargo run --release --locked --example bench -- \
  shipment.schema.json tests/data/shipment.xsd tests/data/catalog.json < order.json
```

For your own workload, supply one complete ordered tree per line. The benchmark reports p50 and p95 milliseconds per batch for pre-parsed JSON checks, JSON parsing plus validation, JSON serialization (`stringify`), XML serialization (`serialize`) and XML parsing plus XSD validation. It reports compilation and projection time separately.

## License

jsonxml is available under the [MIT + NO CLAUDE License (MITNC-1.0)](https://github.com/WordLinea/jsonxml/blob/v0.1.2/LICENSE). Independent users and companies may use, modify and sell the software. The license excludes Anthropic and the parties and systems defined in Section 2. Redistributed copies and derivatives must retain the required notices and the exclusion.
