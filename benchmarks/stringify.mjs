// Run after cargo build --release --locked --example bench.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpus } from "node:os";

const rows = (length, make) => Array.from({ length }, (_, i) => make(i));

// Use sorted keys so both serializers produce byte-identical JSON.
const fixtures = {
  records: [
    {
      root: rows(2000, (i) => ({
        ":@": { "@_id": String(i) },
        item: [{ code: [{ "#text": "007" }] }, { qty: [{ "#text": String(i % 10) }] }],
      })),
    },
  ],
  objects: rows(2000, (i) => ({
    active: i % 3 !== 0,
    id: i,
    name: "user" + i,
    note: i % 3 === 0 ? "hello" : null,
    score: (i + 1) * 0.25,
  })),
  nested: rows(1000, (i) => ({
    description: "Report " + i,
    id: i,
    meta: { a: 2, b: 1, flag: true },
    tags: ["one", "two", "three"],
  })),
  integers: rows(20000, (i) => i - 10000),
  strings: rows(9000, (i) => "input #" + i),
  unicode: rows(4000, (i) => ({ id: i, title: '“你好”\n"hello" 🌍' })),
  text: [{ root: [{ "#text": "Fly due east. ".repeat(10000) }] }],
};

console.log(process.version, process.platform, process.arch, cpus()[0].model);
for (const [name, fixture] of Object.entries(fixtures)) {
  const input = JSON.stringify(fixture);
  const tree = JSON.parse(input);
  const samples = [];
  for (let i = -5; i < 101; i++) {
    const start = performance.now();
    const json = JSON.stringify(tree);
    const elapsed = performance.now() - start;
    assert.equal(json.length, input.length);
    if (i >= 0) samples.push(elapsed);
  }
  samples.sort((a, b) => a - b);
  const result = execFileSync(process.argv[2] ?? "target/release/examples/bench", ["--json"], {
    input,
    encoding: "utf8",
  }).trimEnd().split(/\r?\n/);
  assert.equal(JSON.stringify(tree), input);
  assert.equal(result.pop(), "matches_input=true");
  console.log("\n" + name, Buffer.byteLength(input), "bytes");
  console.log(`JSON.stringify: n=101 p50_ms=${samples[50].toFixed(6)} p95_ms=${samples[95].toFixed(6)}`);
  console.log(result.join("\n"));
}
