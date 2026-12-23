<p align="center">
  <img src="https://raw.githubusercontent.com/WordLinea/jsonxml/v0.1.2/assets/kingfisher.png" width="96" height="96" alt="">
</p>

<h1 align="center">jsonxml</h1>

<p align="center"><strong>Edit XML as JSON without losing the order of text and elements.</strong></p>

<p align="center">
  <a href="https://github.com/WordLinea/jsonxml/actions/workflows/ci.yml"><img src="https://github.com/WordLinea/jsonxml/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://crates.io/crates/jsonxml"><img src="https://img.shields.io/crates/v/jsonxml?color=087f8c" alt="crates.io version"></a>
  <a href="https://www.npmjs.com/package/jsonxml-rs"><img src="https://img.shields.io/npm/v/jsonxml-rs?color=087f8c" alt="npm version"></a>
  <a href="https://pypi.org/project/jsonxml/"><img src="https://img.shields.io/pypi/v/jsonxml?color=087f8c" alt="PyPI version"></a>
  <a href="https://docs.rs/jsonxml/"><img src="https://img.shields.io/docsrs/jsonxml?label=Rust%20API" alt="Rust API documentation"></a>
</p>

<p align="center">
  <a href="https://wordlinea.github.io/jsonxml/"><strong>Open Playground ↗</strong></a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#validation">XSD 1.1</a> ·
  <a href="#benchmarks">Benchmarks</a> ·
  <a href="docs/guide.md">Guide</a> ·
  <a href="https://docs.rs/jsonxml/">Rust API</a>
</p>

![“Fly ”, the bold word “due” and “ east.” stay in order across XML and JSON.](https://raw.githubusercontent.com/WordLinea/jsonxml/v0.1.2/assets/ordered.gif)

**One ordered tree across Rust, TypeScript, Python and the browser.** Convert
XML to editable JSON, generate a JSON Schema from XSD, and validate the finished
XML with the same Rust engine.

**[Try it in your browser →](https://wordlinea.github.io/jsonxml/)** Convert XML
and JSON, validate XML against XSD, or generate a JSON Schema. Your documents
stay in your browser.

| What you need | What jsonxml provides |
| --- | --- |
| Edit documents with inline markup | Text and child elements stay in document order |
| Preserve identifiers and attribute values | Strings stay strings, including `007` |
| Guide structured edits or generation | Draft 2020-12 JSON Schema generated from XSD |
| Check the resulting XML | Reusable XSD 1.1 validation, including XPath assertions |
| Use the same model across runtimes | Rust library, CLI, Node.js, Python and WebAssembly |

## Quick start

In `<p>Fly <b>due</b> east.</p>`, the spaces on either side of the bold word
belong to different text nodes. **jsonxml** keeps all three children in one array.

```json
[{"p": [
  {"#text": "Fly "},
  {"b": [{"#text": "due"}]},
  {"#text": " east."}
]}]
```

| Interface | Install | Example |
| --- | --- | --- |
| TypeScript · Node.js | `npm install jsonxml-rs` | [Edit an attribute](bindings/js/README.md#edit-an-attribute) |
| Browser | `npm install jsonxml-rs` | [Load WebAssembly](bindings/js/README.md#browser) |
| Python | `python -m pip install jsonxml` | [Edit mixed content](bindings/python/README.md#edit-mixed-content) |
| Rust | `cargo add jsonxml` | [Borrow an XML document](docs/guide.md#convert-xml-in-rust) |
| CLI | `cargo install jsonxml --locked` | [Pipe XML through JSON](docs/guide.md#try-a-round-trip) |

Change the last text node and the inline markup stays in place.

```python
from jsonxml import to_json, to_xml

tree = to_json("<p>Fly <b>due</b> east.</p>")
tree[0]["p"][2]["#text"] = " west."
print(to_xml(tree))  # <p>Fly <b>due</b> west.</p>
```

Attributes live under `:@`. Their names start with `@_` and their values stay
strings, so an ID like `007` keeps its leading zeros.

## Validation

Compile an XSD once and reuse it across documents. Generate a Draft 2020-12
JSON Schema to guide edits, then validate the XML to enforce constraints such
as XPath assertions and element order.

```ts
import { Schema, toJson } from "jsonxml-rs";

const schema = new Schema(`<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
  <xs:element name="count" type="xs:positiveInteger"/>
</xs:schema>`);

const shape = schema.jsonSchema();
const xml = schema.toXml(toJson("<count>3</count>"));
```

The XML engine matched **41,176 of 41,389** W3C XSD 1.1 expectations
([99.49%](reports/xsd11.md)). See [validation coverage](docs/guide.md#what-each-check-covers)
for details on JSON Schema approximations and XML round trips.

## Benchmarks

**4.2 million records per second** · **9.1×** the throughput of fast-xml-parser
on the same 2,000-record ordered tree.

| XML input | jsonxml | fast-xml-parser | xml-js |
| --- | ---: | ---: | ---: |
| 2,000 records | **0.474 ms** | 4.298 ms | 5.278 ms |
| 2,000 mixed paragraphs | **0.754 ms** | 5.064 ms | 4.762 ms |
| 140 KB of text | **0.223 ms** | 0.753 ms | 0.787 ms |
| 500 elements inheriting 64 namespaces | **0.056 ms** | 0.382 ms | 0.451 ms |

Apple M4 medians from XML in memory to JSON text.
[Methodology, p95 and reproduction](reports/benchmarks.md)

**Repeated edits in Rust.** Change the first label and read the complete JSON.

| Indexed document | [`JsonBuffer`](docs/guide.md#edit-json-incrementally-in-rust) · borrowed string | Node.js · edit + `JSON.stringify` |
| --- | ---: | ---: |
| 41,797 W3C documents · 47.9 MiB | **0.96 ms** | 104.70 ms |
| 1,000,000 objects · 122 MiB | **2.90 ms** | 53.79 ms |

**Open a million records in 69 ms.** [`JsonBuffer::from_json`](docs/guide.md#edit-json-incrementally-in-rust)
indexes a 122 MiB string in place. Peak RSS was **157 MiB** to open it and
**522 MiB** in the full editing benchmark.

[Indexing and memory](reports/indexing.md) · [Chunked output](reports/large-edits.md) · [64-edit sessions](reports/edits.md)

## Development

The Rust core and its eight locked dependencies forbid unsafe Rust. The
[language bindings](bindings/README.md) have their own Cargo workspace.

```sh
cargo test --locked
cargo test --locked --example w3c
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for binding checks, bug reports and pull
requests. Ask usage questions and share integrations in
[Discussions](https://github.com/WordLinea/jsonxml/discussions), or report a
reproducible bug through the [issue forms](https://github.com/WordLinea/jsonxml/issues/new/choose).
Report vulnerabilities through the [security policy](SECURITY.md).

## License

[MIT + NO CLAUDE](LICENSE) permits commercial use subject to the exclusions
in Section 2. Redistributed copies must retain the notices and exclusions.
