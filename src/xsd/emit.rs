use super::*;
use crate::{Object, Value, obj, put, strings, strval};

fn link(s: &str) -> Value {
    obj([("$ref", strval(format!("#/$defs/{s}")))])
}
fn typed(t: &str) -> Value {
    obj([("type", strval(t))])
}
fn num(n: usize) -> Value {
    Value::Number(n as f64)
}
// Type names can differ even when their projected predicates are identical.
fn intern(rules: &mut Object, pool: &mut HashMap<String, String>, value: Value) -> String {
    let signature = crate::stringify(&value).expect("finite schema constants");
    pool.entry(signature)
        .or_insert_with(|| {
            let name = format!("r{}", rules.len());
            rules.insert(name.clone(), value);
            name
        })
        .clone()
}
fn lexical(s: &Scalar) -> Value {
    let mut v = typed("string");
    if !s.values.is_empty() {
        put(&mut v, "enum", strings(s.values.iter().cloned()));
    } else {
        match s.base.as_str() {
            "boolean" => put(&mut v, "enum", strings(["true", "false", "0", "1"])),
            "NCName" | "ID" | "IDREF" => put(&mut v, "minLength", num(1)),
            "integer" | "int" | "long" | "short" | "byte" | "nonPositiveInteger"
            | "negativeInteger" | "nonNegativeInteger" | "positiveInteger" | "unsignedInt"
            | "unsignedLong" | "unsignedByte" | "unsignedShort" => {
                put(&mut v, "pattern", strval(r"^\s*[+-]?[0-9]+\s*$"))
            }
            _ => {}
        }
    }
    v
}
#[derive(Default)]
struct Shape {
    names: std::collections::BTreeSet<String>,
    wildcard: bool,
    min: usize,
    max: Option<usize>,
    counts: BTreeMap<String, usize>,
}
impl Particle {
    fn shape(&self, schema: &Projection) -> Shape {
        let mut r = Shape {
            min: 1,
            max: Some(1),
            ..Default::default()
        };
        match self.term.as_ref() {
            Term::Element(e) => {
                let name = schema.wire(&e.name, false);
                r.names.insert(name.clone());
                r.counts.insert(name, 1);
            }
            Term::Any => r.wildcard = true,
            Term::Choice(seq) | Term::Sequence(seq) | Term::All(seq) => {
                let choice = matches!(self.term.as_ref(), Term::Choice(_));
                r.min = 0;
                r.max = Some(0);
                for (i, p) in seq.iter().enumerate() {
                    let kid = p.shape(schema);
                    r.names.extend(kid.names);
                    r.wildcard |= kid.wildcard;
                    if choice {
                        r.min = if i == 0 { kid.min } else { r.min.min(kid.min) };
                        r.max = r.max.zip(kid.max).map(|(x, y)| x.max(y));
                        if i == 0 {
                            r.counts = kid.counts;
                        } else {
                            r.counts.retain(|k, v| {
                                *v = (*v).min(*kid.counts.get(k).unwrap_or(&0));
                                *v > 0
                            });
                        }
                    } else {
                        r.min = r.min.saturating_add(kid.min);
                        r.max = r.max.zip(kid.max).and_then(|(x, y)| x.checked_add(y));
                        for (k, n) in kid.counts {
                            let x = r.counts.entry(k).or_default();
                            *x = x.saturating_add(n)
                        }
                    }
                }
            }
        }
        r.min = r.min.saturating_mul(self.min);
        r.max = r.max.zip(self.max).and_then(|(x, y)| x.checked_mul(y));
        if self.min == 0 {
            r.counts.clear()
        } else {
            for n in r.counts.values_mut() {
                *n = n.saturating_mul(self.min);
            }
        }
        r
    }
    fn visit(&self, items: &mut Vec<Element>) {
        match self.term.as_ref() {
            Term::Element(e) => items.push(e.clone()),
            Term::Any => {}
            Term::Sequence(v) | Term::Choice(v) | Term::All(v) => {
                for p in v {
                    p.visit(items)
                }
            }
        }
    }
}
impl Projection {
    fn attributes(&self, t: &Model) -> Value {
        let mut fields = Object::new();
        let mut required = vec![];
        for (name, a) in &t.attrs {
            let k = format!("@_{}", self.wire(name, true));
            let rule = match &a.fixed {
                Some(f) => obj([("const", strval(f))]),
                None => lexical(&a.value),
            };
            if a.required {
                required.push(k.clone())
            }
            fields.insert(k, rule);
        }
        let mut v = typed("object");
        put(&mut v, "properties", Value::Object(fields));
        put(
            &mut v,
            "patternProperties",
            obj([(r"^@_(xmlns(:.+)?|xsi:.+)$", typed("string"))]),
        );
        put(&mut v, "additionalProperties", Value::Boolean(t.any_attr));
        if !required.is_empty() {
            put(&mut v, "required", strings(required));
        }
        v
    }
    fn content(&self, t: &Model) -> Value {
        let mut v = typed("array");
        if t.scalar.is_some() {
            put(&mut v, "maxItems", num(1));
            put(&mut v, "items", link("text"));
            return v;
        }
        let mut shape = t
            .group
            .as_ref()
            .map(|p| p.shape(self))
            .unwrap_or_else(|| Shape {
                max: Some(0),
                ..Default::default()
            });
        if t.mixed {
            shape.names.insert("#text".into());
            shape.max = None;
        }
        if t.open {
            shape.wildcard = true;
            shape.max = None;
        }
        if !shape.wildcard && !shape.names.is_empty() {
            shape.names.insert(":@".into());
            let mut allowed = link("node");
            put(
                &mut allowed,
                "propertyNames",
                obj([("enum", strings(shape.names))]),
            );
            put(&mut v, "items", allowed);
        }
        if shape.min > 0 {
            put(&mut v, "minItems", num(shape.min));
        }
        if let Some(n) = shape.max {
            put(&mut v, "maxItems", num(n));
        }
        if !shape.counts.is_empty() {
            let checks = shape
                .counts
                .into_iter()
                .map(|(k, n)| {
                    obj([
                        ("contains", obj([("required", strings([k]))])),
                        ("minContains", num(n)),
                    ])
                })
                .collect();
            put(&mut v, "allOf", Value::Array(checks));
        }
        v
    }
    /// Project into a recursive Draft 2020-12 schema for the ordered wire representation.
    /// XML-specific sequence and lexical checks remain in the native XSD validator.
    pub fn json_schema(&self) -> Value {
        let mut defs = Object::new();
        defs.insert(
            "text".into(),
            obj([
                ("type", strval("object")),
                ("required", strings(["#text"])),
                ("properties", obj([("#text", typed("string"))])),
                ("additionalProperties", Value::Boolean(false)),
            ]),
        );
        let mut cases = vec![link("text")];
        let mut pool = HashMap::new();
        let mut type_rules = HashMap::new();
        let mut seen_elements = HashSet::new();
        let mut pending = self
            .globals
            .values()
            .filter(|e| split(&e.name).0 == self.target)
            .cloned()
            .collect::<Vec<_>>();
        while let Some(el) = pending.pop() {
            let tag = self.wire(&el.name, false);
            for &model in &el.alternatives {
                pending.push(Element {
                    name: el.name.clone(),
                    model,
                    alternatives: vec![],
                    nillable: el.nillable,
                });
            }
            if !seen_elements.insert((tag.clone(), el.model, el.nillable)) {
                continue;
            }
            let m = &self.models[el.model];
            let (attrs, body) = type_rules.entry(el.model).or_insert_with(|| {
                if let Some(g) = &m.group {
                    g.visit(&mut pending)
                }
                (
                    intern(&mut defs, &mut pool, self.attributes(m)),
                    intern(&mut defs, &mut pool, self.content(m)),
                )
            });
            let mut required = vec![tag.as_str()];
            if m.attrs.values().any(|a| a.required) {
                required.push(":@")
            }
            let content = if el.nillable {
                obj([(
                    "anyOf",
                    Value::Array(vec![
                        link(body),
                        obj([("type", strval("array")), ("maxItems", num(0))]),
                    ]),
                )])
            } else {
                link(body)
            };
            cases.push(obj([
                ("type", strval("object")),
                ("required", strings(required)),
                ("properties", obj([(&tag, content), (":@", link(attrs))])),
                ("additionalProperties", Value::Boolean(false)),
            ]));
        }
        defs.insert(
            "node".into(),
            obj([("type", strval("object")), ("anyOf", Value::Array(cases))]),
        );
        let mut children = link("node");
        put(
            &mut children,
            "propertyNames",
            obj([("enum", strings(std::iter::once(":@").chain(self.roots())))]),
        );
        obj([
            (
                "$schema",
                strval("https://json-schema.org/draft/2020-12/schema"),
            ),
            ("title", strval(&self.title)),
            ("type", strval("array")),
            ("minItems", num(1)),
            ("maxItems", num(1)),
            ("items", children),
            ("$defs", Value::Object(defs)),
        ])
    }
}
