// Pipe the generator into a separate Rust or Node process for clean RSS measurements.
import assert from "node:assert/strict";
import { once } from "node:events";
import { readFileSync } from "node:fs";

const label = (i) => "item-" + String(i).padStart(8, "0");

async function generate(kind, count) {
  assert.ok(["objects", "ordered"].includes(kind) && Number.isSafeInteger(count) && count > 0);
  const ordered = kind === "ordered";
  const record = (i, note) => ordered
    ? { ":@": { "@_id": String(i) }, item: [{ "#text": label(i) }, { note: [{ "#text": note }] }] }
    : { active: i % 2 === 0, id: i, name: label(i), note };
  const width = ordered ? 256 : 128;
  const cases = [
    ["first", 0], ["middle", Math.floor(count / 2)], ["last", count - 1], ["same-size", 0],
  ].map(([name, i]) => [
    name, ordered ? `/0/root/${i}/item/0/#text` : `/${i}/name`,
    label(i), name === "same-size" ? "edit-00000000" : "updated-" + label(i),
  ]);
  console.error(kind, count, "rows", count * width + (ordered ? 12 : 1), "bytes");
  process.stdout.write(JSON.stringify(cases) + "\n");
  let chunk = ordered ? '[{"root":[' : "[";
  for (let i = 0; i < count; i++) {
    const row = record(i, "");
    const note = "x".repeat(width - 1 - JSON.stringify(row).length);
    if (ordered) row.item[1].note[0]["#text"] = note;
    else row.note = note;
    chunk += (i ? "," : "") + JSON.stringify(row);
    if (chunk.length >= 65536) {
      if (!process.stdout.write(chunk)) await once(process.stdout, "drain");
      chunk = "";
    }
  }
  process.stdout.write(chunk + (ordered ? "]}]" : "]"));
}

function benchmark() {
  const [header, source] = readFileSync(0, "utf8").split("\n");
  const tree = JSON.parse(source);
  for (const [name, path, old, value] of JSON.parse(header)) {
    const keys = path.slice(1).split("/");
    const key = keys.pop();
    const parent = keys.reduce((v, k) => v[k], tree);
    const run = (next) => {
      parent[key] = next;
      return JSON.stringify(tree);
    };
    assert.ok(run(value) === source.replace(old, value));
    assert.ok(run(old) === source);
    const times = [];
    for (let i = -5; i < 31; i++) {
      const start = performance.now();
      const bytes = run(value).length + run(old).length;
      const us = (performance.now() - start) * 1000 / 2;
      assert.equal(bytes, 2 * source.length + value.length - old.length);
      if (i >= 0) times.push(us);
    }
    times.sort((a, b) => a - b);
    console.log(name, times[15].toFixed(3), times[29].toFixed(3));
  }
}

if (process.argv[2] === "--node") benchmark();
else await generate(process.argv[2], Number(process.argv[3]));
