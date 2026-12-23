import init, * as engine from "./engine/jsonxml.js";
import { execute } from "./operations.mjs";

try {
  await init();
  self.postMessage({ type: "ready" });
  self.onmessage = ({ data }) => {
    const start = performance.now();
    try {
      const output = execute(engine, data);
      self.postMessage({ id: data.id, output, elapsed: performance.now() - start });
    } catch (error) {
      self.postMessage({ id: data.id, error: String(error?.message || error) });
    }
  };
} catch (error) {
  self.postMessage({ type: "load-error", error: String(error?.message || error) });
}
