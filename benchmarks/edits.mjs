// Run after cargo build --release --locked --example edits.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpus } from "node:os";

const rows = (n, make) => Array.from({ length: n }, (_, i) => make(i));
const fixtures = [
  ["records", [{
    root: rows(2000, (i) => ({
      ":@": { "@_id": String(i) },
      item: [{ code: [{ "#text": "007" }] }, { qty: [{ "#text": String(i % 10) }] }],
    })),
  }], 2000, (i) => [`/0/root/${i}/item/0/code/0/#text`, "replacement"]],
  ["objects", rows(2000, (i) => ({
    active: i % 3 !== 0, id: i, name: "user" + i, note: i % 3 === 0 ? "hello" : null,
    score: (i + 1) * 0.25,
  })), 2000, (i) => [`/${i}/name`, "updated user " + i]],
  ["nested", rows(1000, (i) => ({
    description: "Report " + i, id: i, meta: { a: 2, b: 1, flag: true },
    tags: ["one", "two", "three"],
  })), 1000, (i) => [`/${i}/meta/flag`, false]],
  ["integers", rows(20000, (i) => i - 10000), 20000, (i) => [`/${i}`, 100000 + i]],
  ["strings", rows(9000, (i) => "input #" + i), 9000, (i) => [`/${i}`, "result #" + i]],
  ["unicode", rows(4000, (i) => ({ id: i, title: '“你好”\n"hello" 🌍' })), 4000,
    (i) => [`/${i}/title`, "修改 " + i]],
  ["text", [{ root: [{ "#text": "Fly due east. ".repeat(10000) }] }], 140000,
    (i) => ["/0/root/0/#text", "X", i]],
];

console.log(process.version, process.platform, process.arch, cpus()[0].model);
for (const [name, fixture, size, change] of fixtures) {
  const input = JSON.stringify(fixture);
  const tree = JSON.parse(input);
  const edits = rows(32, (i) => {
    const [path, value, index = null] = change(Math.floor(size * (i + 0.5) / 32));
    return [path, value, index];
  });
  const undo = edits.map(([path, , index]) => {
    const old = path.slice(1).split("/").reduce((v, k) => v[k], tree);
    return [path, index == null ? old : old[index], index];
  });
  const batch = [...edits, ...undo];
  const commands = batch.map(([path, value, index]) => {
    const keys = path.slice(1).split("/");
    const key = keys.pop();
    const parent = keys.reduce((v, k) => v[k], tree);
    return () => {
      parent[key] = index == null
        ? value
        : parent[key].slice(0, index) + value + parent[key].slice(index + 1);
      return JSON.stringify(tree);
    };
  });
  let consumed = 0;
  const samples = [];
  for (let i = -5; i < 31; i++) {
    const start = performance.now();
    for (const run of commands) consumed += run().length;
    const elapsed = performance.now() - start;
    if (i >= 0) samples.push(elapsed * 1000 / batch.length);
  }
  assert.ok(consumed > 0);
  samples.sort((a, b) => a - b);
  const result = execFileSync("target/release/examples/edits", {
    input: JSON.stringify({ tree, edits: batch }),
    maxBuffer: 32 * 1024 * 1024,
    encoding: "utf8",
  }).trimEnd().split(/\r?\n/);
  for (const run of commands) assert.equal(result.shift(), run());
  assert.equal(JSON.stringify(tree), input);
  console.log(name, Buffer.byteLength(input), "bytes, p50 / p95 µs");
  console.log("node", samples[15].toFixed(4), samples[29].toFixed(4));
  console.log(result.join("\n"));
}
