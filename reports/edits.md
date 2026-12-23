# Incremental JSON edits

How much does it cost to update one value and get the complete JSON after every change?

On 2,000 records, an edit plus `JSON.stringify` took **214 µs** in Node.js. Rust's `JsonBuffer` took **1.11 µs** to update its bytes and return a borrowed string, or **3.48 µs** with an independent copy. Starting from a parsed tree and including setup and teardown, a 64-edit session averaged **10.71 µs** per edit. See [large documents](large-edits.md) for up to a million records, position effects and peak memory.

## Cost per edit

Median microseconds per edit on an Apple M4. Lower is better. The last column compares Node.js with the indexed buffer returning a borrowed view.

| Document | Bytes | Node.js | Rust, 64 edits including setup | Rust, copy | Rust, borrow | Node / borrow |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2,000 ordered records | 164,902 | 213.99 | 10.71 | 3.48 | 1.11 | 192× |
| 2,000 objects | 140,011 | 101.27 | 11.29 | 2.60 | 0.87 | 117× |
| 1,000 nested objects | 99,781 | 78.39 | 7.39 | 1.53 | 0.59 | 132× |
| 20,000 integers | 107,785 | 64.22 | 16.00 | 1.58 | 0.58 | 110× |
| 9,000 strings | 124,891 | 55.87 | 2.69 | 1.95 | 0.70 | 80× |
| 4,000 Unicode titles | 202,891 | 152.69 | 10.56 | 4.34 | 1.44 | 106× |
| One long text node | 140,025 | 87.96 | 0.22 | 1.86 | 0.045 | 1,959× |

**Borrow** measures a real change followed by `as_str()`. The view refers to the buffer and cannot outlive the next mutation. **Copy** adds `to_owned()` on every edit so each result can be retained. Both start with a prepared buffer. **64 edits including setup** builds the buffer from a parsed value, runs the batch with borrowed output and drops the buffer. Node.js mutates a parsed object and produces a new string each time.

The text case changes a single ASCII byte in place. Its cost differs from replacing a whole string. The other six workloads replace values of different encoded lengths, which moves the suffix of the document. These results measure repeated edits. For a single conversion see the [XML benchmarks](benchmarks.md).

## Setup and tail latency

Setup includes building and dropping one buffer, in µs per document. The remaining columns show p95 of the per-edit batch averages in µs.

| Document | Setup p50 / p95 | Node.js | Rust, 64 edits including setup | Rust, copy | Rust, borrow |
| --- | ---: | ---: | ---: | ---: | ---: |
| Records | 627 / 691 | 218.08 | 12.03 | 3.63 | 1.15 |
| Objects | 671 / 705 | 102.91 | 11.78 | 2.65 | 0.88 |
| Nested | 438 / 467 | 81.23 | 7.77 | 1.57 | 0.67 |
| Integers | 984 / 1,041 | 67.29 | 16.59 | 1.59 | 0.59 |
| Strings | 124 / 127 | 60.98 | 2.92 | 2.03 | 0.70 |
| Unicode | 587 / 630 | 167.07 | 10.83 | 4.66 | 1.46 |
| Text | 11 / 12 | 96.11 | 0.24 | 1.88 | 0.051 |

## Reproduce

Run from the repository root with Rust and Node.js. The recorded run used macOS arm64, Rust 1.100.1 and Node.js 26.13.1.

```sh
cargo build --release --locked --example edits
for run in 1 2 3 4 5; do node benchmarks/edits.mjs; done
```

The [driver](../benchmarks/edits.mjs) picks 32 positions spread evenly through each document. Each batch applies the 32 changes and then restores the original values. Node.js uses pre-resolved parent objects and keys. [Rust](../examples/edits.rs) resolves a JSON Pointer on each edit. The driver checks all 64 intermediate outputs byte for byte outside the timers.

Both sides use five warm-up batches followed by 31 measured batches. Each sample divides batch time by 64. Tables report the median of each nearest-rank percentile across five invocations. Ratios use unrounded timings. Timers exclude parsing the initial input, process startup, output verification and I/O.
