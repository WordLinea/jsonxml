import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpus } from "node:os";
import { XMLParser } from "fast-xml-parser";
import xmljs from "xml-js";

const parser = new XMLParser({
  preserveOrder: true,
  ignoreAttributes: false,
  parseTagValue: false,
  trimValues: false,
});

// Only used to compare the content of these fixtures, outside timed runs.
function ordered({ type, text, name, attributes, elements = [] }) {
  if (type === "text") return { "#text": text };
  assert.equal(type, "element");
  const node = { [name]: elements.map(ordered) };
  if (attributes) {
    node[":@"] = Object.fromEntries(
      Object.entries(attributes).map(([key, value]) => ["@_" + key, value]),
    );
  }
  return node;
}

function measure(name, run) {
  for (let i = 0; i < 5; i++) run();
  const times = [];
  for (let i = 0; i < 31; i++) {
    const start = performance.now();
    const result = run();
    times.push(performance.now() - start);
    assert.ok(result);
  }
  times.sort((a, b) => a - b);
  console.log(`${name}: n=31 p50_ms=${times[15].toFixed(6)} p95_ms=${times[29].toFixed(6)}`);
}

const namespaces = Array.from({ length: 64 }, (_, i) => `xmlns:n${i}="urn:n${i}"`);
const children = Array.from({ length: 500 }, (_, i) => `<n0:x>${i}</n0:x>`);
const fixtures = {
  records: Array.from(
    { length: 2000 },
    (_, i) => `<item id="${i}"><code>007</code><qty>${i % 10}</qty></item>`,
  ).join(""),
  mixed: '<p id="007" lang="zh">Fly <b>due</b> east. 你 &amp; 我 "😀"</p>'.repeat(2000),
  text: "Fly due east. ".repeat(10000),
  namespaces: `<group ${namespaces.join(" ")}>${children.join("")}</group>`,
  quotes: ("0123456789".repeat(100) + '"').repeat(140),
};

console.log(process.version, process.platform, process.arch, cpus()[0].model);
for (const [name, body] of Object.entries(fixtures)) {
  const input = `<root>${body}</root>`;
  const options = { input, encoding: "utf8" };
  const json = execFileSync("target/release/jsonxml", ["to-json"], options).trimEnd();
  const expected = JSON.parse(json);
  console.log(`\n${name} input_bytes=${Buffer.byteLength(input)}`);
  if (process.env.JSONXML_BASELINE) {
    console.log("baseline");
    console.log(execFileSync(process.env.JSONXML_BASELINE, ["--xml"], options).trim());
  }
  console.log(`jsonxml output_bytes=${Buffer.byteLength(json)}`);
  console.log(execFileSync("target/release/examples/bench", ["--xml"], options).trim());

  for (const [library, parse] of [
    ["fast-xml-parser", () => parser.parse(input)],
    ["xml-js", () => xmljs.xml2js(input)],
  ]) {
    const tree = parse();
    const output = JSON.stringify(tree);
    const decoded = JSON.parse(output);
    assert.deepEqual(library === "xml-js" ? decoded.elements.map(ordered) : decoded, expected);
    console.log(`${library} output_bytes=${Buffer.byteLength(output)}`);
    measure("parse", parse);
    measure("stringify", () => JSON.stringify(tree));
    measure("xml-to-json", () => JSON.stringify(parse()));
  }
}
