# XML to JSON benchmarks

How long does it take to turn an XML string into compact JSON while keeping attributes, mixed text and child order?

The 2,000-record document took **474 µs** with jsonxml and **4,298 µs** with fast-xml-parser and Node.js. Both produced the same ordered JSON tree.

## Where 0.1.3 saves time

Median microseconds to write a fresh JSON string from a parsed tree. The speedup compares the two Rust versions.

| Input | 0.1.2 | 0.1.3 | Speedup | Node.js on fast-xml-parser's tree |
| --- | ---: | ---: | ---: | ---: |
| Records | 94.88 | 80.25 | 1.18× | 237.71 |
| Mixed | 157.13 | 159.96 | 0.98× | 283.13 |
| Text | 10.71 | 10.33 | 1.04× | 12.29 |
| Namespaces | 2,815.67 | 16.92 | **166.44×** | 78.96 |
| Quotes | 72.46 | 10.88 | **6.66×** | 10.46 |

On the namespace fixture, 500 children share 64 bindings. Version 0.1.2 looked up each binding in the parent for every child. Version 0.1.3 skips those lookups when the opening tag contains no namespace declaration. Including XML parsing, the median fell from 2.782 ms to 0.056 ms (49.4×).

For long strings with occasional quotes, the writer skips clean 32-byte blocks even after the first escape. The mixed fixture contains many short strings and saw little change.

## Breakdown

Times are **p50 / p95 in milliseconds** per document. Each column is measured independently. The last column of timings includes both stages in a single call.

| Input | Library | XML → tree | Tree → JSON | XML → JSON | Output bytes |
| --- | --- | ---: | ---: | ---: | ---: |
| Records | jsonxml | 0.399 / 0.488 | 0.080 / 0.083 | **0.474 / 0.646** | 164,902 |
| | fast-xml-parser | 3.721 / 4.741 | 0.238 / 0.264 | 4.298 / 4.497 | 164,902 |
| | xml-js | 4.024 / 6.633 | 1.239 / 1.284 | 5.278 / 9.878 | 438,950 |
| Mixed | jsonxml | 0.580 / 0.610 | 0.160 / 0.165 | **0.754 / 0.794** | 242,012 |
| | fast-xml-parser | 3.922 / 5.347 | 0.283 / 0.302 | 5.064 / 6.329 | 242,012 |
| | xml-js | 3.378 / 5.796 | 1.277 / 1.466 | 4.762 / 7.025 | 468,060 |
| Text | jsonxml | 0.213 / 0.218 | 0.010 / 0.010 | **0.223 / 0.231** | 140,025 |
| | fast-xml-parser | 0.620 / 1.325 | 0.012 / 0.033 | 0.753 / 1.413 | 140,025 |
| | xml-js | 0.700 / 0.728 | 0.076 / 0.082 | 0.787 / 0.822 | 140,086 |
| Namespaces | jsonxml | 0.039 / 0.042 | 0.017 / 0.018 | **0.056 / 0.057** | 14,937 |
| | fast-xml-parser | 0.323 / 0.372 | 0.079 / 0.095 | 0.382 / 0.402 | 14,937 |
| | xml-js | 0.342 / 0.363 | 0.103 / 0.109 | 0.451 / 0.483 | 38,900 |
| Quotes | jsonxml | 0.213 / 0.222 | 0.011 / 0.011 | **0.224 / 0.229** | 140,305 |
| | fast-xml-parser | 0.644 / 1.323 | 0.010 / 0.019 | 0.743 / 1.403 | 140,305 |
| | xml-js | 0.688 / 0.710 | 0.085 / 0.095 | 0.781 / 0.804 | 140,366 |

### Which tree?

Each library serializes its own parsed tree. On records, `Document::to_json` takes **80 µs** against **238 µs** for `JSON.stringify` on fast-xml-parser's tree. Both generate the complete JSON string on every call.

For applications that edit a JSON tree first, the Rust benchmark times `stringify(&value)` separately. That path walks owned hash maps and sorts keys. Its medians were 241 µs for records, 299 µs for mixed content, 10.8 µs for text, 25.2 µs for namespaces and 12.3 µs for quotes.

The [driver](../benchmarks/compare.mjs) generates five UTF-8 documents with a single root.

| Fixture | Input bytes | Content |
| --- | ---: | --- |
| Records | 100,903 | 2,000 items with an ID, a zero-padded code and a quantity |
| Mixed | 134,013 | 2,000 paragraphs with attributes, inline markup, whitespace, entities, quotes and Unicode |
| Text | 140,013 | One long ASCII text node |
| Namespaces | 9,178 | 500 prefixed elements under a group declaring 64 namespaces |
| Quotes | 140,153 | One text node with a quote after every 1,000 digits |

## What the numbers cover

- **jsonxml 0.1.3** uses `xml::Document::parse` and `Document::to_json` in a locked Rust release build. The benchmark checks the output byte for byte against the editable tree path.
- **[fast-xml-parser 5.12.1](https://github.com/NaturalIntelligence/fast-xml-parser)** reuses an `XMLParser` with `preserveOrder` enabled. It retains attributes, whitespace and string values. The driver checks the complete JSON tree against jsonxml.
- **[xml-js 1.6.11](https://github.com/nashwaan/xml-js)** uses `xml2js` in non-compact mode. Its native tree stores explicit node types and names. The driver converts that tree to the common shape only for the equality check. Timings include writing its larger native representation.

Both JavaScript libraries use `JSON.stringify`. All three process the same input in memory. Each invocation uses five warm-ups and 31 timed runs per stage, with nearest-rank percentiles. The table reports the median of each percentile across three invocations. Timers exclude process startup, file and pipe I/O, correctness checks and schema validation. Rust drops temporary results as it goes. Node.js manages memory through garbage collection.

These measurements describe the library calls on these fixtures. For a short document sent from another language, launching a subprocess can dominate conversion time. Measure the full call from your application before choosing an integration.

## Reproduce

The run used an Apple M4 on macOS arm64, Rust 1.100.1 and Node.js 26.13.1. Run from the repository root. The JavaScript dependencies are confined to the comparison.

```sh
git worktree add --detach ../jsonxml-0.1.2 v0.1.2
cargo build --release --locked --manifest-path ../jsonxml-0.1.2/Cargo.toml --example bench
export JSONXML_BASELINE="$PWD/../jsonxml-0.1.2/target/release/examples/bench"
cargo build --release --locked --bin jsonxml --example bench
npm ci --prefix benchmarks --ignore-scripts
for run in 1 2 3; do node benchmarks/compare.mjs; done
```

To time just the Rust stages on your own document, run `target/release/examples/bench --xml < input.xml`.

## Editable JSON trees

To compare `jsonxml::stringify` with Node.js `JSON.stringify`, run the standalone [serialization benchmark](../benchmarks/stringify.mjs).

```sh
cargo build --release --locked --example bench
node benchmarks/stringify.mjs
```

Both runtimes parse the same compact JSON before timing. Each call serializes the entire tree. The driver checks the output byte for byte using fixtures with sorted keys, since Rust sorts keys and Node.js preserves insertion order for these objects. Each fixture gets five warm-ups and 101 timed calls. The separate `clone-string` measurement copies a finished Rust string into a fresh allocation to estimate the cost of moving the output bytes.

## Change since 0.1.1

The [serialization change](https://github.com/WordLinea/jsonxml/pull/1) writes keys and strings into the output buffer and skips sorting for single-key objects. For 2,000 pre-parsed copies of the tree from `tests/data/order.xml`, median serialization time fell from **1.656 ms to 0.511 ms** per batch over 101 runs. This measures only `stringify`. The pull request includes the reproduction command.
