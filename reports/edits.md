# Incremental JSON edits

How much does it cost to update one value and get the complete JSON after every change?

On 2,000 records, an edit plus `JSON.stringify` took **214 µs** in Node.js. Rust's `JsonBuffer` took **1.12 µs** to update its bytes and return a borrowed string, or **3.49 µs** with an independent copy. Starting from a parsed tree and including setup and teardown, a 64-edit session averaged **11.26 µs** per edit.

## Cost per edit

Median microseconds per edit on an Apple M4. Lower is better. The last column compares Node.js with the indexed buffer returning a borrowed view.

| Document | Bytes | Node.js | Rust, 64 edits including setup | Rust, copy | Rust, borrow | Node / borrow |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2,000 ordered records | 164,902 | 213.85 | 11.26 | 3.49 | 1.12 | 191× |
| 2,000 objects | 140,011 | 100.39 | 11.35 | 2.45 | 0.87 | 115× |
| 1,000 nested objects | 99,781 | 77.87 | 7.69 | 1.55 | 0.60 | 131× |
| 20,000 integers | 107,785 | 64.09 | 15.70 | 1.58 | 0.58 | 110× |
| 9,000 strings | 124,891 | 53.87 | 2.66 | 1.93 | 0.69 | 78× |
| 4,000 Unicode titles | 202,891 | 155.56 | 10.01 | 4.29 | 1.43 | 109× |
| One long text node | 140,025 | 87.87 | 0.21 | 1.83 | 0.040 | 2,213× |

**Borrow** measures a real change followed by `as_str()`. The view refers to the buffer and cannot outlive the next mutation. **Copy** adds `to_owned()` on every edit so each result can be retained. Both start with a prepared buffer. **64 edits including setup** builds the buffer from a parsed value, runs the batch with borrowed output and drops the buffer. Node.js mutates a parsed object and produces a new string each time.

The text case changes a single ASCII byte in place. Its cost differs from replacing a whole string. The other six workloads replace values of different encoded lengths, which moves the suffix of the document. These results measure repeated edits. For a single conversion see the [XML benchmarks](benchmarks.md).

## Setup and tail latency

Setup includes building and dropping one buffer, in µs per document. The remaining columns show p95 of the per-edit batch averages in µs.

| Document | Setup p50 / p95 | Node.js | Rust, 64 edits including setup | Rust, copy | Rust, borrow |
| --- | ---: | ---: | ---: | ---: | ---: |
| Records | 625 / 652 | 217.19 | 12.67 | 3.55 | 1.15 |
| Objects | 668 / 730 | 101.96 | 12.14 | 2.67 | 0.88 |
| Nested | 455 / 478 | 81.09 | 8.09 | 1.57 | 0.61 |
| Integers | 1,042 / 1,071 | 68.27 | 16.16 | 1.72 | 0.63 |
| Strings | 123 / 127 | 60.10 | 2.89 | 1.97 | 0.71 |
| Unicode | 596 / 604 | 169.90 | 10.45 | 4.58 | 1.50 |
| Text | 11 / 11 | 97.05 | 0.23 | 1.85 | 0.051 |

## Reproduce

Run from the repository root with Rust and Node.js. The recorded run used macOS arm64, Rust 1.100.1 and Node.js 26.13.1.

```sh
cargo build --release --locked --example edits
for run in 1 2 3 4 5; do node benchmarks/edits.mjs; done
```

The [driver](../benchmarks/edits.mjs) picks 32 positions spread evenly through each document. Each batch applies the 32 changes and then restores the original values. Node.js uses pre-resolved parent objects and keys. [Rust](../examples/edits.rs) resolves a JSON Pointer on each edit. The driver checks all 64 intermediate outputs byte for byte outside the timers.

Both sides use five warm-up batches followed by 31 measured batches. Each sample divides batch time by 64. Tables report the median of each nearest-rank percentile across five invocations. Ratios use unrounded timings. Timers exclude parsing the initial input, process startup, output verification and I/O.
