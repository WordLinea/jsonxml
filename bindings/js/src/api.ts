export type Attributes = Record<`@_${string}`, string>;
export interface Element {
  ":@"?: Attributes;
  [tag: string]: OrderedNode[] | Attributes | undefined;
}
export type OrderedNode =
  | Element
  | { "#text": string }
  | { "#comment": string }
  | { "#pi": { name: string; value: string } };
export type Tree = Element[];

interface Core {
  toJson(xml: string): string;
  toXml(json: string): string;
  Schema: new (xsd: string) => {
    validate(xml: string): void;
    jsonSchema(): string;
    toXml(json: string): string;
  };
}

export interface Schema {
  /** Throws if the document violates the compiled XSD. */
  validate(xml: string): void;
  /** Generate the Draft 2020-12 JSON Schema for the ordered tree. */
  jsonSchema(): Record<string, unknown>;
  /** Serialize the tree and validate the XML before returning it. */
  toXml(tree: Tree): string;
}

export function bind(core: Core) {
  const Schema: new (xsd: string) => Schema = class {
    #inner;

    constructor(xsd: string) {
      this.#inner = new core.Schema(xsd);
    }

    validate(xml: string): void {
      this.#inner.validate(xml);
    }

    jsonSchema(): Record<string, unknown> {
      return JSON.parse(this.#inner.jsonSchema());
    }

    toXml(tree: Tree): string {
      return this.#inner.toXml(JSON.stringify(tree));
    }
  };
  return {
    Schema,
    toJson: (xml: string): Tree => JSON.parse(core.toJson(xml)),
    toXml: (tree: Tree): string => core.toXml(JSON.stringify(tree)),
  };
}
