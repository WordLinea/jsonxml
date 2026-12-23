<p align="center">
  <img src="https://raw.githubusercontent.com/WordLinea/jsonxml/v0.1.2/assets/kingfisher.png" width="96" height="96" alt="">
</p>

<h1 align="center">jsonxml</h1>

<p align="center"><strong>XML ↔ ordered JSON</strong> · XSD 1.1 validation · JSON Schema generation</p>

<p align="center">
  <a href="https://crates.io/crates/jsonxml/0.1.2">crates.io</a> ·
  <a href="https://docs.rs/jsonxml/0.1.2/jsonxml/">Rust</a> ·
  <a href="https://github.com/WordLinea/jsonxml/tree/main/bindings">TypeScript · Python</a> ·
  <a href="https://github.com/WordLinea/jsonxml/blob/v0.1.2/docs/guide.md#use-the-cli-from-other-languages">Go</a> ·
  <a href="https://github.com/WordLinea/jsonxml/blob/v0.1.2/docs/guide.md#cli">CLI</a> ·
  <a href="https://github.com/WordLinea/jsonxml/releases/tag/v0.1.2">v0.1.2</a>
</p>

![“Fly ”, the bold word “due” and “ east.” stay in order across XML and JSON.](https://raw.githubusercontent.com/WordLinea/jsonxml/v0.1.2/assets/ordered.gif)

## 4 million records per second

XML → JSON on 2,000 records. **9.0×** the throughput of fast-xml-parser with the same ordered JSON tree.

| XML input | jsonxml | fast-xml-parser | xml-js |
| --- | ---: | ---: | ---: |
| 2,000 records | **0.492 ms** | 4.407 ms | 5.380 ms |
| 2,000 mixed paragraphs | **0.768 ms** | 5.178 ms | 4.800 ms |
| 140 KB of text | **0.224 ms** | 0.788 ms | 0.801 ms |

Apple M4 · In-memory medians · [Stages, p95 and reproduction](https://github.com/WordLinea/jsonxml/blob/v0.1.2/reports/benchmarks.md)

**[99.49% W3C XSD 1.1 agreement](https://github.com/WordLinea/jsonxml/blob/v0.1.2/reports/xsd11.md)** · 41,176 / 41,389 expectations · **8/8** locked dependencies forbid unsafe Rust

## Try it

```sh
cargo install jsonxml --version 0.1.2 --locked
printf '%s' '<p>Fly <b>due</b> east.</p>' | jsonxml to-json
```

```json
[{"p":[{"#text":"Fly "},{"b":[{"#text":"due"}]},{"#text":" east."}]}]
```

[Add to Rust](https://github.com/WordLinea/jsonxml/blob/v0.1.2/docs/guide.md#install) · [Round trip](https://github.com/WordLinea/jsonxml/blob/v0.1.2/docs/guide.md#try-a-round-trip) · [Validate with XSD](https://github.com/WordLinea/jsonxml/blob/v0.1.2/docs/guide.md#use-a-schema-in-rust)

## [MIT + NO CLAUDE](https://github.com/WordLinea/jsonxml/blob/v0.1.2/LICENSE)

Commercial use welcome. Section 2 excludes Anthropic and the other parties and systems it defines.
