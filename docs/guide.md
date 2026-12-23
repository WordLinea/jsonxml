# jsonxml guide

**jsonxml** is a safe Rust library and CLI for working with XML in JSON. It keeps text and child elements in a single array so you can edit mixed content without losing the order.

Give it an XML Schema Definition (XSD) file to generate a **Draft 2020-12 JSON Schema** for that tree. Check the structure while editing or generating data, then validate the finished XML against the original XSD.

[Quick start](#try-a-round-trip) · [Rust](#convert-xml-in-rust) · [TypeScript and Python](https://github.com/WordLinea/jsonxml/tree/main/bindings) · [CLI integrations](#use-the-cli-from-other-languages) · [Benchmarks](#benchmarks)

## Install

Use Rust 1.88 or later. Add the library to your Rust project.

```sh
cargo add jsonxml@0.1.2
```

To use the command line, install the binary from crates.io.

```sh
cargo install jsonxml --version 0.1.2 --locked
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

## Use the CLI from other languages

For in-process conversion and reusable schemas, build the [TypeScript and Python packages](https://github.com/WordLinea/jsonxml/tree/main/bindings).

Install the [CLI](#install) on your `PATH`. Pass the document on stdin, read the result from stdout and check the exit status. Diagnostics go to stderr. The examples below use only the standard library.

<details>
<summary><strong>Python</strong> · Edit text without losing inline markup</summary>

```python
import json
import subprocess

def convert(command, data):
    return subprocess.run(
        ["jsonxml", command], input=data, encoding="utf-8",
        stdout=subprocess.PIPE, check=True,
    ).stdout

tree = json.loads(convert("to-json", "<p>Fly <b>due</b> east.</p>"))
tree[0]["p"][2]["#text"] = " west."
print(convert("to-xml", json.dumps(tree)), end="")
# <p>Fly <b>due</b> west.</p>
```

</details>

<details>
<summary><strong>Node.js</strong> · Change an attribute and keep its leading zeros</summary>

```js
import { execFileSync } from "node:child_process";

function convert(command, input) {
  return execFileSync("jsonxml", [command], { input, encoding: "utf8" });
}

const tree = JSON.parse(convert("to-json", '<code id="007">A</code>'));
tree[0][":@"]["@_id"] = "008";
process.stdout.write(convert("to-xml", JSON.stringify(tree)));
// <code id="008">A</code>
```

This synchronous example suits scripts. For a server or large output, use `spawn` and consume stdout and stderr as streams.

</details>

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

Single-document errors return a nonzero exit status. `filter` emits `false` for malformed JSON and continues with the next line.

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

The release build agreed with **41,176 of 41,389 eligible W3C XSD 1.1 expectations (99.49%)**. Four schemas were accepted against an invalid expectation, 104 were rejected against a valid expectation and 105 instances were blocked. Strict wildcard restrictions account for 195 of those 213 differences. See the [test breakdown and reproduction steps](https://github.com/WordLinea/jsonxml/blob/v0.1.2/reports/xsd11.md).

This measures the XML engine. Separately, all 11,547 accepted single-document schemas expected to be valid produced a compilable JSON projection. A successful JSON check still needs a final XML check for XSD semantics.

## Benchmarks

See the [stage breakdown, p95 times and reproduction steps](https://github.com/WordLinea/jsonxml/blob/v0.1.2/reports/benchmarks.md) for library versions and output sizes.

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
