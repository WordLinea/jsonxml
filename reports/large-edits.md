# Editing up to a million records

These are the 0.1.4 results. See [opening large JSON documents](indexing.md) for the current memory and build-time comparison.

Changing the first name in a 122 MiB array took **2.90 ms** with a prepared `JsonBuffer` and **53.79 ms** with an object update and `JSON.stringify` in Node.js. The Rust buffer moved most of the document to make room. Editing the last name took **0.125 µs** in the same buffer.

Consumers that accept separate slices can use [chunked output](../docs/guide.md#stream-a-large-document). Changing that first name and enumerating all the slices took **1.29 µs** after setup. Reading, joining or sending 122 MiB takes additional time.

## Change the first record

Medians in **milliseconds** for one length-changing edit. Each runtime starts with a parsed document. The Rust columns use a prepared index. Borrow returns the complete JSON as a contiguous UTF-8 string valid until mutation. Copy also creates an independent string, so the caller can retain previous versions.

| Input | Records | Node.js | Rust, borrow | Rust, copy |
| --- | ---: | ---: | ---: | ---: |
| Objects · 1 MiB | 8,192 | 0.338 | 0.018 | 0.034 |
| Objects · 10 MiB | 81,920 | 3.543 | 0.155 | 0.311 |
| Objects · 100 MiB | 819,200 | 42.099 | 2.374 | 5.021 |
| Objects · 122 MiB | 1,000,000 | 53.789 | 2.900 | 6.057 |
| Ordered JSON · 1 MiB | 4,096 | 0.420 | 0.015 | 0.032 |
| Ordered JSON · 10 MiB | 40,960 | 4.312 | 0.159 | 0.321 |
| Ordered JSON · 100 MiB | 409,600 | 47.560 | 2.293 | 4.910 |
| W3C manifest · 47.9 MiB | 41,797 | 104.698 | 0.958 | 2.268 |

## Position and output format

Medians in **microseconds**. The first three columns change the length of a label. The last overwrites the first label with the same number of bytes. Chunked output visits every chunk and passes its pointer and length to `black_box`. It never assembles a new string.

| Input | Output | First | Middle | Last | Same size |
| --- | --- | ---: | ---: | ---: | ---: |
| Million objects | Node.js | 53,789 | 51,237 | 50,857 | 51,369 |
| | Borrow | 2,900 | 1,298 | 0.125 | 0.083 |
| | Copy | 6,057 | 4,470 | 3,086 | 2,924 |
| | Chunks | 1.29 | 1.42 | 1.71 | 0.56 |
| Ordered · 100 MiB | Node.js | 47,560 | 47,617 | 47,839 | 47,691 |
| | Borrow | 2,293 | 1,028 | 0.167 | 0.104 |
| | Copy | 4,910 | 3,647 | 2,376 | 2,382 |
| | Chunks | 1.23 | 1.67 | 1.42 | 0.52 |
| W3C manifest | Node.js | 104,698 | 104,708 | 104,762 | 104,725 |
| | Borrow | 958 | 249 | 0.167 | 0.125 |
| | Copy | 2,268 | 1,440 | 1,128 | 1,118 |
| | Chunks | 0.96 | 1.23 | 0.71 | 0.33 |

## Setup and memory

Build measures creating the buffer from the parsed Rust value. Split measures converting it into roughly 64 KiB UTF-8 chunks once. The index stores child lengths, offsets and object keys. For a million objects, setup alone cost about five Node.js serializations. For a single result, use the [one-shot API](../docs/guide.md#convert-xml-in-rust).

| Input | Build ms | Split ms | Rust peak RSS, MiB | Node.js peak RSS, MiB |
| --- | ---: | ---: | ---: | ---: |
| Objects · 1 MiB | 2.71 | 0.02 | 16 | 56 |
| Objects · 10 MiB | 20.45 | 0.66 | 151 | 176 |
| Objects · 100 MiB | 218.94 | 6.21 | 1,492 | 921 |
| Million objects | 258.16 | 7.47 | 1,821 | 1,141 |
| Ordered · 1 MiB | 1.21 | 0.04 | 19 | 62 |
| Ordered · 10 MiB | 12.97 | 0.65 | 175 | 154 |
| Ordered · 100 MiB | 127.36 | 5.96 | 1,727 | 1,037 |
| W3C manifest | 103.78 | 2.94 | 1,156 | 896 |

Peak RSS covers the whole receiving process, including input, parsing, setup, verification and all output modes tested in that process. Rust drops the source tree after building its index. The generator runs separately. Setup and memory are single observations.

## Reproduce

Measured on Apple M4, 24 GiB RAM, macOS arm64, Rust 1.100.1 and Node.js 26.13.1. Run sequentially from the repository root. The largest runs need several GiB of free memory. Remove `/usr/bin/time -l` on systems without the macOS timer.

```sh
cargo build --release --locked --example edits
run_case() {
  node benchmarks/large.mjs "$@" | /usr/bin/time -l target/release/examples/edits --large
  node benchmarks/large.mjs "$@" | /usr/bin/time -l node benchmarks/large.mjs --node
}
for n in 8192 81920 819200 1000000; do run_case objects "$n"; done
for n in 4096 40960 409600; do run_case ordered "$n"; done
```

The [generator](../benchmarks/large.mjs) pads the note field to keep each row at 128 bytes for objects or 256 bytes for ordered nodes, including a separator. The W3C manifest contains the ordered trees of all parseable XML and XSD files in the [pinned test suite](xsd11.md), with an editable filename on each entry. Its 50,195,345 bytes include the path prefix below.

```sh
git clone https://github.com/w3c/xsdtests.git target/verify-buffer/xsdtests
git -C target/verify-buffer/xsdtests checkout 7bc3365c652a322f3d762021b3879eb92dae7e30
manifest() {
  find target/verify-buffer/xsdtests -type f \( -name '*.xml' -o -name '*.xsd' \) |
    LC_ALL=C sort | target/release/examples/edits --corpus
}
manifest | /usr/bin/time -l target/release/examples/edits --large
manifest | /usr/bin/time -l node benchmarks/large.mjs --node
```

Each process verifies the changed and restored documents outside the timed region. Each sample averages one change and its reversal. Both runners warm up for five pairs, then report p50 and p95 in µs over 31 pairs. Node.js pre-resolves the parent and key. [Rust](../examples/edits.rs) resolves a JSON Pointer on every edit. Timings exclude I/O and parsing. For repeated edits with setup included, see the [64-edit measurements](edits.md).
