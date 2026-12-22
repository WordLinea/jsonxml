# XML to JSON benchmarks

How long does it take to turn an XML string into compact JSON while keeping attributes, mixed text and child order?

The 2,000-record document took **491.5 µs** with jsonxml and **4,406.8 µs** with fast-xml-parser and Node.js. That works out to 4.07 million records per second for jsonxml and 454,000 for fast-xml-parser. Both produced the same ordered JSON tree.

## Breakdown

Times are **p50 / p95 in milliseconds** per document. Each column is measured independently. The last column of timings includes both stages in a single call.

| Input | Library | XML → tree | Tree → JSON | XML → JSON | Output bytes |
| --- | --- | ---: | ---: | ---: | ---: |
| Records | jsonxml | 0.406 / 0.427 | 0.090 / 0.106 | **0.492 / 0.536** | 164,902 |
| | fast-xml-parser | 3.785 / 5.026 | 0.243 / 0.266 | 4.407 / 4.610 | 164,902 |
| | xml-js | 4.092 / 6.641 | 1.226 / 1.293 | 5.380 / 8.191 | 438,950 |
| Mixed | jsonxml | 0.611 / 0.657 | 0.160 / 0.174 | **0.768 / 0.812** | 242,012 |
| | fast-xml-parser | 3.899 / 5.390 | 0.282 / 0.311 | 5.178 / 6.555 | 242,012 |
| | xml-js | 3.445 / 5.897 | 1.308 / 1.418 | 4.800 / 7.395 | 468,060 |
| Text | jsonxml | 0.214 / 0.233 | 0.011 / 0.014 | **0.224 / 0.242** | 140,025 |
| | fast-xml-parser | 0.723 / 1.425 | 0.012 / 0.029 | 0.788 / 1.467 | 140,025 |
| | xml-js | 0.714 / 0.760 | 0.088 / 0.105 | 0.801 / 0.874 | 140,086 |

### Which tree?

Each library serializes its own parsed tree. On records, `Document::to_json` takes **90 µs** against **243 µs** for `JSON.stringify` on fast-xml-parser's tree. Both generate the complete JSON string on every call.

For applications that edit a JSON tree first, the Rust benchmark also times `stringify(&value)` separately. That path walks owned hash maps and sorts keys. Its medians were **247 µs** for records, **310 µs** for mixed content and **10.9 µs** for text. Node.js was faster on the first two editable trees.

The [driver](../benchmarks/compare.mjs) generates three UTF-8 documents with a single root.

| Fixture | Input bytes | Content |
| --- | ---: | --- |
| Records | 100,903 | 2,000 items with an ID, a zero-padded code and a quantity |
| Mixed | 134,013 | 2,000 paragraphs with attributes, inline markup, whitespace, entities, quotes and Unicode |
| Text | 140,013 | One long ASCII text node |

## What the numbers cover

- **jsonxml 0.1.2** uses `xml::Document::parse` and `Document::to_json` in a locked Rust release build. The benchmark checks the output byte for byte against the editable tree path.
- **[fast-xml-parser 5.12.1](https://github.com/NaturalIntelligence/fast-xml-parser)** reuses an `XMLParser` with `preserveOrder` enabled. It retains attributes, whitespace and string values. The driver checks the complete JSON tree against jsonxml.
- **[xml-js 1.6.11](https://github.com/nashwaan/xml-js)** uses `xml2js` in non-compact mode. Its native tree stores explicit node types and names. The driver converts that tree to the common shape only for the equality check. Timings include writing its larger native representation.

Both JavaScript libraries use `JSON.stringify`. All three process the same input in memory. Each invocation uses five warm-ups and 31 timed runs per stage, with nearest-rank percentiles. The table reports the median of each percentile across three invocations. Timers exclude process startup, file and pipe I/O, correctness checks and schema validation. Rust drops temporary results as it goes. Node.js manages memory through garbage collection.

These measurements describe the library calls on these fixtures. For a short document sent from another language, launching a subprocess can dominate conversion time. Measure the full call from your application before choosing an integration.

## Reproduce

The run used an Apple M4 on macOS arm64, Rust 1.100.1 and Node.js 26.13.1. Run from the repository root. The JavaScript dependencies are confined to the comparison.

```sh
cargo build --release --locked --bin jsonxml --example bench
npm ci --prefix benchmarks --ignore-scripts
for run in 1 2 3; do node benchmarks/compare.mjs; done
```

To time just the Rust stages on your own document, run `target/release/examples/bench --xml < input.xml`.

## Change since 0.1.1

The [serialization change](https://github.com/WordLinea/jsonxml/pull/1) writes keys and strings into the output buffer and skips sorting for single-key objects. For 2,000 pre-parsed copies of the tree from `tests/data/order.xml`, median serialization time fell from **1.656 ms to 0.511 ms** per batch over 101 runs. This measures only `stringify`. The pull request includes the reproduction command.
