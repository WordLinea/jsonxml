export const MAX_BYTES = 2 * 1024 * 1024;
const unpairedSurrogate = /[\uD800-\uDFFF]/u;

export function execute(engine, { mode, direction, input, xsd }) {
  if (unpairedSurrogate.test(input) || unpairedSurrogate.test(xsd || "")) {
    throw new Error("Unpaired surrogate in document or schema.");
  }
  const encoder = new TextEncoder();
  if (encoder.encode(input).length + encoder.encode(xsd || "").length > MAX_BYTES) {
    throw new Error("This playground accepts up to 2 MB of input and schema combined. Use the library or CLI for larger documents.");
  }
  if (!input.trim()) throw new Error("Add a document to get started.");
  if (mode === "convert") {
    return direction === "xml"
      ? JSON.stringify(JSON.parse(engine.toJson(input)), null, 2)
      : engine.toXml(input);
  }
  if (mode === "schema") {
    const schema = new engine.Schema(input);
    try {
      return JSON.stringify(JSON.parse(schema.jsonSchema()), null, 2);
    } finally {
      schema.free();
    }
  }
  if (mode === "validate") {
    if (!xsd?.trim()) throw new Error("Add an XSD schema to validate this document.");
    const schema = new engine.Schema(xsd);
    try {
      schema.validate(input);
      return JSON.stringify(JSON.parse(engine.toJson(input)), null, 2);
    } finally {
      schema.free();
    }
  }
  throw new Error("Choose a supported operation.");
}
