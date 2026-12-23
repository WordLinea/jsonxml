# Opening large JSON documents

For a 128,000,001-byte array of one million records, `JsonBuffer::from_json` validated and indexed the original UTF-8 string in **69 ms** with **157 MiB** peak RSS. An equal-length edit to every row brought peak RSS to **157 MiB** and took another **358 ms** in total, including construction of one million JSON Pointers.

## Same editing workload

This run retains the input for byte comparisons, grows and restores labels at the beginning, middle and end, takes owned copies and tests chunked output. The [0.1.4 report](large-edits.md) describes the fixtures. We reran the old code on the same machine.

| Constructor | Build | Peak RSS | First edit at start | Warm edit at start | Warm edit at end |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0.1.4 · `new(&value)` | 270.80 ms | 1,821 MiB | — | 2.85 ms | 0.104 µs |
| 0.1.5 · `new(&value)` | 129.48 ms | 1,522 MiB | 2.89 ms | 2.83 ms | 0.125 µs |
| 0.1.5 · `from_json(text)` | 69.69 ms | 522 MiB | 8.63 ms | 2.83 ms | 0.125 µs |

**Build** starts with the constructor's argument ready. Preparing a parsed `Value`, building the buffer and dropping the tree took **967 ms** together in 0.1.5. Keeping a reference copy for verification and building the buffer directly took **77 ms** together. The original 0.1.4 run reported 258 ms for the constructor alone.

**First edit** grows the first label by eight bytes. The direct benchmark passes an exact-size copy, so the first growth can reallocate the string and move all trailing bytes. The first edit at a previously untouched last row took 8.71 µs on the direct path. For large documents with frequent length changes, use [chunked output](../docs/guide.md#stream-a-large-document).

**Peak RSS** covers the entire receiving process. A separate phase check on 0.1.4 measured 126 MiB for the input alone, 1,128 MiB after parsing, and 1,579 MiB with both the parsed tree and index alive. The full benchmark also allocates independent snapshots and splits the output into chunks.

## How it works

The direct path validates the input in one pass and reuses its allocation. Arrays use a linear-time construction of the prefix sums that track child offsets. Object keys are stored only for indexed containers. Small nested containers are validated immediately and expanded on first access. Wide parents retain up to 64 recently expanded small children, keeping a sweep from rebuilding the entire tree in memory.

Use `new(&value)` for a tree you already hold or when you want sorted keys and compact JSON. Use `from_json(text)` for existing JSON text. It keeps the original key order, internal spacing and number spelling.

## Other large inputs

Single runs of the same full editing benchmark. The W3C manifest contains 41,797 ordered XML trees.

| Input | 0.1.4 from value | 0.1.5 from value | 0.1.5 from text |
| --- | ---: | ---: | ---: |
| 100 MiB ordered JSON · build | 152.86 ms | 86.63 ms | 52.16 ms |
| Peak RSS | 1,727 MiB | 1,467 MiB | 415 MiB |
| 47.9 MiB W3C manifest · build | 105.97 ms | 90.29 ms | 57.01 ms |
| Peak RSS | 1,156 MiB | 982 MiB | 254 MiB |

## Reproduce

Measured on an Apple M4 with 24 GiB RAM, macOS arm64, Rust 1.100.1 and Node.js 26.13.1. The million-record numbers are medians of three separate processes per mode. Cold timings take the first change at each position. Warm timings take the median of 31 change-and-restore pairs after five warm-ups. The generator runs in a separate process. Exclude I/O from the timings and use the macOS timer's maximum resident set size in bytes for memory.

```sh
git worktree add --detach ../jsonxml-0.1.4 v0.1.4
cargo build --release --locked --example edits --manifest-path ../jsonxml-0.1.4/Cargo.toml
cargo build --release --locked --example edits
measure_rows() {
  node benchmarks/large.mjs objects 1000000 | /usr/bin/time -l "$@"
}
for run in 1 2 3; do
  measure_rows ../jsonxml-0.1.4/target/release/examples/edits --large
  measure_rows target/release/examples/edits --large
  measure_rows target/release/examples/edits --large-json
  measure_rows target/release/examples/edits --open
  measure_rows target/release/examples/edits --open 1000000
done
```

For ordered JSON, substitute `node benchmarks/large.mjs ordered 409600` as the generator. The [manifest command](large-edits.md#reproduce) supplies the W3C input. Run the first three modes for each. The optional row count after `--open` is for the flat objects fixture.
