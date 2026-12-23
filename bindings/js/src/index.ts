import { existsSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import * as wasm from "../wasm/jsonxml.js";
import { bind } from "./api.js";

function nativePlatform(): string | undefined {
  const { platform, arch } = process;
  if (platform === "darwin") return `darwin-${arch}`;
  if (platform === "win32") return `win32-${arch}-msvc`;
  if (platform !== "linux") return;

  const { header } = process.report.getReport() as {
    header: { glibcVersionRuntime?: string };
  };
  if (!header.glibcVersionRuntime) return;
  const [major, minor] = header.glibcVersionRuntime.split(".").map(Number);
  if (major > 2 || (major === 2 && minor >= 28)) return `linux-${arch}-gnu`;
}

function load() {
  const platform = nativePlatform();
  if (platform) {
    const binary = new URL(`./jsonxml.${platform}.node`, import.meta.url);
    if (existsSync(binary)) return createRequire(import.meta.url)(fileURLToPath(binary));
  }

  // A package built on a different platform can still run synchronously.
  const module = readFileSync(new URL("../wasm/jsonxml_bg.wasm", import.meta.url));
  wasm.initSync({ module });
  return wasm;
}

export type { Attributes, Element, OrderedNode, Tree } from "./api.js";
export const { Schema, toJson, toXml } = bind(load());
export type Schema = InstanceType<typeof Schema>;
