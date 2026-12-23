import { existsSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import * as wasm from "../wasm/jsonxml.js";
import { bind } from "./api.js";

function load() {
  const { platform, arch } = process;
  let suffix = "";
  if (platform === "win32") suffix = "-msvc";
  if (platform === "linux") {
    const { header } = process.report.getReport() as { header: { glibcVersionRuntime?: string } };
    suffix = header.glibcVersionRuntime ? "-gnu" : "-musl";
  }
  const binary = new URL(`./jsonxml.${platform}-${arch}${suffix}.node`, import.meta.url);
  if (existsSync(binary)) return createRequire(import.meta.url)(fileURLToPath(binary));

  // A package built on a different platform can still run synchronously.
  const module = readFileSync(new URL("../wasm/jsonxml_bg.wasm", import.meta.url));
  wasm.initSync({ module });
  return wasm;
}

export type { Attributes, Element, OrderedNode, Tree } from "./api.js";
export const { Schema, toJson, toXml } = bind(load());
export type Schema = InstanceType<typeof Schema>;
