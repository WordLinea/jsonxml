import { cp, mkdir, rm } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const root = new URL("./", import.meta.url);
const output = new URL("dist/", root);
await rm(output, { recursive: true, force: true });
await mkdir(new URL("engine/", output), { recursive: true });
await cp(new URL("src/", root), output, { recursive: true });
for (const file of ["jsonxml.js", "jsonxml_bg.wasm"]) {
  await cp(new URL(`../bindings/js/wasm/${file}`, root), new URL(`engine/${file}`, output));
}
await cp(new URL("../assets/kingfisher.png", root), new URL("kingfisher.png", output));
await cp(new URL("../LICENSE", root), new URL("LICENSE.txt", output));
console.log(`Built playground at ${fileURLToPath(output)}`);
