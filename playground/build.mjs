import { cp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";

const root = new URL("./", import.meta.url);
const output = new URL("dist/", root);
await rm(output, { recursive: true, force: true });
await mkdir(new URL("engine/", output), { recursive: true });
await cp(new URL("src/", root), output, { recursive: true });
const stylesheet = await readFile(new URL("style.css", output));
const revision = createHash("sha256").update(stylesheet).digest("hex").slice(0, 12);
const html = await readFile(new URL("index.html", output), "utf8");
await writeFile(new URL("index.html", output), html.replace('href="./style.css"', `href="./style.css?v=${revision}"`));
for (const file of ["jsonxml.js", "jsonxml_bg.wasm"]) {
  await cp(new URL(`../bindings/js/wasm/${file}`, root), new URL(`engine/${file}`, output));
}
await cp(new URL("../assets/kingfisher.png", root), new URL("kingfisher.png", output));
await cp(new URL("../LICENSE", root), new URL("LICENSE.txt", output));
console.log(`Built playground at ${fileURLToPath(output)}`);
