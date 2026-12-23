import * as wasm from "../wasm/jsonxml.js";
import { bind } from "./api.js";

export type { Attributes, Element, OrderedNode, Tree } from "./api.js";
/** Initialize once before using the browser API. Defaults to the adjacent .wasm file. */
export async function init(source?: URL | BufferSource): Promise<void> {
  await wasm.default(source === undefined ? undefined : { module_or_path: source });
}

export const { Schema, toJson, toXml } = bind(wasm);
export type Schema = InstanceType<typeof Schema>;
