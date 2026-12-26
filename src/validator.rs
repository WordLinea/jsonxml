//! Compiled JSON Schema predicates with local references and required-key dispatch.
use crate::{
    Object, Result, Value,
    json::{array_index, pointer_key},
    string,
};
use regex_lite::Regex;
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
};
type Id = usize;
type Check = std::result::Result<(), String>;
type Table = HashMap<String, Id>;

#[derive(Default)]
struct ObjectRules {
    required: Vec<String>,
    fields: Table,
    patterns: Vec<(Regex, Id)>,
    other: Option<Id>,
    names: Option<Id>,
    allowed_names: Option<HashSet<String>>,
}
#[derive(Default)]
struct Union {
    exclusive: bool,
    indexed: HashMap<String, Vec<Id>>,
    fallback: Vec<Id>,
}
enum Test {
    Never,
    Ref(Id),
    Types(Vec<String>),
    Enum(Vec<Value>),
    Pattern(Regex),
    Range(String, f64),
    Object(ObjectRules),
    Items(Id),
    Contains(Id, usize, Option<usize>),
    Union(Union),
    Not(Id),
    If(Id, Option<Id>, Option<Id>),
}
/// Thread-safe validator for the JSON Schema profile described in the README.
pub struct Validator {
    rules: Vec<Vec<Test>>,
    root: Id,
}
fn is_type(v: &Value, t: &str) -> bool {
    match v {
        Value::Boolean(_) => t == "boolean",
        Value::Null => t == "null",
        Value::Number(n) => t == "number" || t == "integer" && n.fract() == 0.0,
        Value::String(_) => t == "string",
        Value::Array(_) => t == "array",
        Value::Object(_) => t == "object",
    }
}
fn at(s: &str, msg: String) -> String {
    format!("/{}{}", s.replace('~', "~0").replace('/', "~1"), msg)
}
impl Validator {
    /// Compile the supported JSON Schema keywords and local references once.
    /// Unknown assertion keywords and unresolved references return errors.
    pub fn compile(schema: &Value) -> Result<Self> {
        let mut c = Compiler {
            root: schema,
            rules: vec![],
            refs: HashMap::new(),
            patterns: HashMap::new(),
        };
        let root = c.reference("#")?;
        c.check_progress()?;
        Ok(Self {
            root,
            rules: c.rules,
        })
    }
    /// Check a parsed JSON value and report the location of a failing constraint.
    pub fn validate(&self, value: &Value) -> Result<()> {
        self.run(self.root, value)
            .map_err(|msg| format!("invalid document{msg}").into())
    }
    /// Check a parsed JSON value when only a pass or fail decision is needed.
    pub fn is_valid(&self, value: &Value) -> bool {
        self.run(self.root, value).is_ok()
    }
    fn run(&self, id: Id, v: &Value) -> Check {
        for op in &self.rules[id] {
            match (op, v) {
                (Test::Never, _) => return Err(": forbidden value".into()),
                (Test::Ref(i), _) => self.run(*i, v)?,
                (Test::Types(types), _) if !types.iter().any(|t| is_type(v, t)) => {
                    return Err(format!(": expected {types:?}"));
                }
                (Test::Enum(options), _) if !options.contains(v) => {
                    return Err(": value outside enumeration".into());
                }
                (Test::Pattern(re), Value::String(s)) if !re.is_match(s) => {
                    return Err(": pattern mismatch".into());
                }
                (Test::Range(k, n), _) => {
                    let actual = match (k.as_str(), v) {
                        ("minItems" | "maxItems", Value::Array(a)) => a.len() as f64,
                        ("minProperties" | "maxProperties", Value::Object(m)) => m.len() as f64,
                        ("minLength" | "maxLength", Value::String(s)) => s.chars().count() as f64,
                        ("minimum" | "maximum", Value::Number(x)) => *x,
                        _ => continue,
                    };
                    let valid = if k.starts_with("min") {
                        actual >= *n
                    } else {
                        actual <= *n
                    };
                    if !valid {
                        return Err(format!(": violates {k} {n}"));
                    }
                }
                (Test::Object(o), Value::Object(m)) => {
                    for name in &o.required {
                        if !m.contains_key(name) {
                            return Err(format!(": missing {name}"));
                        }
                    }
                    for (key, x) in m {
                        if o.allowed_names
                            .as_ref()
                            .is_some_and(|set| !set.contains(key))
                        {
                            return Err(at(key, ": invalid property name".into()));
                        }
                        if let Some(n) = o.names {
                            self.run(n, &Value::String(key.clone()))
                                .map_err(|e| at(key, e))?
                        }
                        if let Some(n) = o.fields.get(key) {
                            self.run(*n, x).map_err(|e| at(key, e))?;
                            continue;
                        }
                        let mut matched = false;
                        for (re, n) in &o.patterns {
                            if re.is_match(key) {
                                matched = true;
                                self.run(*n, x).map_err(|e| at(key, e))?
                            }
                        }
                        if !matched && let Some(n) = o.other {
                            self.run(n, x).map_err(|e| at(key, e))?
                        }
                    }
                }
                (Test::Items(n), Value::Array(a)) => {
                    for (i, item) in a.iter().enumerate() {
                        self.run(*n, item).map_err(|e| format!("/{i}{e}"))?
                    }
                }
                (Test::Contains(n, min, max), Value::Array(a)) => {
                    let mut count = 0;
                    for x in a {
                        if self.is_match(*n, x) {
                            count += 1;
                        }
                        if count >= *min && max.is_none() {
                            break;
                        }
                    }
                    if count < *min || max.is_some_and(|m| count > m) {
                        return Err(": contains count mismatch".into());
                    }
                }
                (Test::Union(u), _) => {
                    let candidates = v
                        .get::<Object>()
                        .into_iter()
                        .flat_map(|m| m.keys())
                        .filter_map(|k| u.indexed.get(k))
                        .flatten();
                    let mut ok = false;
                    let mut best = None;
                    for i in candidates.chain(&u.fallback) {
                        match self.run(*i, v) {
                            Ok(()) if ok => return Err(": multiple oneOf branches matched".into()),
                            Ok(()) => {
                                ok = true;
                                if !u.exclusive {
                                    break;
                                }
                            }
                            Err(e) => {
                                if best.as_ref().is_none_or(|p: &String| {
                                    e.matches('/').count() > p.matches('/').count()
                                }) {
                                    best = Some(e)
                                }
                            }
                        }
                    }
                    if !ok {
                        return Err(best.unwrap_or_else(|| ": no matching alternative".into()));
                    }
                }
                (Test::Not(n), _) if self.is_match(*n, v) => {
                    return Err(": matched negation".into());
                }
                (Test::If(cond, yes, no), _) => {
                    if let Some(n) = if self.is_match(*cond, v) { yes } else { no } {
                        self.run(*n, v)?
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    fn is_match(&self, i: Id, v: &Value) -> bool {
        self.run(i, v).is_ok()
    }
}
struct Compiler<'a> {
    root: &'a Value,
    rules: Vec<Vec<Test>>,
    refs: Table,
    patterns: HashMap<String, Regex>,
}
fn arr(v: &Value) -> Result<&[Value]> {
    Ok(v.get::<Vec<Value>>().ok_or("expected schema array")?)
}
fn map(v: &Value) -> Result<&Object> {
    Ok(v.get::<Object>().ok_or("expected schema object")?)
}
fn text(v: &Value) -> Result<&str> {
    Ok(string(v).ok_or("expected schema string")?)
}
fn names(v: &Value) -> Result<Vec<String>> {
    arr(v)?.iter().map(|s| Ok(text(s)?.to_owned())).collect()
}
fn number(v: &Value) -> Result<f64> {
    Ok(*v.get::<f64>().ok_or("expected number")?)
}
fn count(v: &Value) -> Result<usize> {
    let n = number(v)?;
    if n < 0. || n.fract() != 0. {
        return Err("expected non-negative integer".into());
    }
    Ok(n as usize)
}
impl Compiler<'_> {
    fn regex(&mut self, s: &str) -> Result<Regex> {
        if let Some(p) = self.patterns.get(s) {
            return Ok(p.clone());
        }
        let re = Regex::new(s)?;
        self.patterns.insert(s.into(), re.clone());
        Ok(re)
    }
    // A cached reference can be reached both through a child and at the
    // current instance. Check the complete graph of same-instance calls.
    fn check_progress(&self) -> Result<()> {
        fn calls(tests: &[Test], mut visit: impl FnMut(Id)) {
            for op in tests {
                match op {
                    Test::Ref(n) | Test::Not(n) => visit(*n),
                    Test::If(cond, yes, no) => {
                        visit(*cond);
                        for n in yes.iter().chain(no) {
                            visit(*n);
                        }
                    }
                    Test::Union(u) => {
                        for n in u.indexed.values().flatten().chain(&u.fallback) {
                            visit(*n);
                        }
                    }
                    _ => {}
                }
            }
        }
        // Topologically remove rules with no incoming calls. Any remaining
        // cycle can recurse without descending into a child value.
        let mut incoming = vec![0usize; self.rules.len()];
        for tests in &self.rules {
            calls(tests, |id| incoming[id] += 1);
        }
        let mut ready: Vec<_> = (0..incoming.len()).filter(|&i| incoming[i] == 0).collect();
        while let Some(i) = ready.pop() {
            calls(&self.rules[i], |id| {
                incoming[id] -= 1;
                if incoming[id] == 0 {
                    ready.push(id);
                }
            });
        }
        if incoming.iter().any(|&n| n > 0) {
            return Err("non-consuming reference cycle".into());
        }
        Ok(())
    }

    fn reference(&mut self, s: &str) -> Result<Id> {
        // A $ref is a URI fragment. Decode it once before splitting the JSON
        // Pointer and applying ~0 and ~1 to the individual tokens (RFC 6901 §6).
        let fragment = s.strip_prefix('#').ok_or("expected local JSON pointer")?;
        let pointer = if fragment.contains('%') {
            Cow::Owned(
                nimloth_xdm::uri::percent_decode(fragment).ok_or("invalid URI escape in $ref")?,
            )
        } else {
            Cow::Borrowed(fragment)
        };
        if let Some(&id) = self.refs.get(pointer.as_ref()) {
            return Ok(id);
        }
        let mut v = self.root;
        if !pointer.is_empty() {
            for part in pointer
                .strip_prefix('/')
                .ok_or("expected local JSON pointer")?
                .split('/')
            {
                v = match v {
                    Value::Object(m) => pointer_key(part).and_then(|key| m.get(key.as_ref())),
                    Value::Array(a) => array_index(part).and_then(|i| a.get(i)),
                    _ => None,
                }
                .ok_or_else(|| format!("unresolved reference {s}"))?;
            }
        }
        self.refs.insert(pointer.into_owned(), self.rules.len());
        self.build(v)
    }
    fn build(&mut self, v: &Value) -> Result<Id> {
        let id = self.rules.len();
        self.rules.push(Vec::new());
        if let Value::Boolean(b) = v {
            if !b {
                self.rules[id].push(Test::Never)
            }
            return Ok(id);
        }
        let m = map(v)?;
        let mut tests = vec![];
        let mut object = ObjectRules::default();
        let mut has_object = false;
        for (k, x) in m {
            let t = match k.as_str() {
                "$schema" | "$defs" | "definitions" | "title" | "description" | "default"
                | "examples" | "$comment" | "readOnly" | "writeOnly" | "deprecated" | "format"
                | "minContains" | "maxContains" | "then" | "else" => continue,
                "$ref" => Test::Ref(self.reference(text(x)?)?),
                "type" => {
                    let ts = if let Some(t) = string(x) {
                        vec![t.into()]
                    } else {
                        names(x)?
                    };
                    if ts.is_empty()
                        || ts.iter().any(|t| {
                            !matches!(
                                t.as_str(),
                                "object"
                                    | "array"
                                    | "string"
                                    | "number"
                                    | "integer"
                                    | "boolean"
                                    | "null"
                            )
                        })
                    {
                        return Err("invalid schema type".into());
                    }
                    Test::Types(ts)
                }
                "minProperties" | "maxProperties" | "minLength" | "maxLength" | "minItems"
                | "maxItems" => Test::Range(k.clone(), count(x)? as f64),
                "minimum" | "maximum" => Test::Range(k.clone(), number(x)?),
                "enum" => {
                    let a = arr(x)?;
                    if a.is_empty() {
                        return Err("empty enum".into());
                    }
                    Test::Enum(a.to_vec())
                }
                "const" => Test::Enum(vec![x.clone()]),
                "pattern" => Test::Pattern(self.regex(text(x)?)?),
                "items" => Test::Items(self.build(x)?),
                "contains" => Test::Contains(
                    self.build(x)?,
                    m.get("minContains").map(count).transpose()?.unwrap_or(1),
                    m.get("maxContains").map(count).transpose()?,
                ),
                "required"
                | "properties"
                | "patternProperties"
                | "propertyNames"
                | "additionalProperties" => {
                    has_object = true;
                    match k.as_str() {
                        "required" => object.required = names(x)?,
                        "properties" => {
                            for (key, rule) in map(x)? {
                                object.fields.insert(key.clone(), self.build(rule)?);
                            }
                        }
                        "patternProperties" => {
                            for (key, rule) in map(x)? {
                                object.patterns.push((self.regex(key)?, self.build(rule)?))
                            }
                        }
                        "propertyNames" => {
                            if let Some(m) = x.get::<Object>()
                                && m.len() == 1
                                && let Some(e) = m.get("enum")
                            {
                                let opts = arr(e)?;
                                if opts.is_empty() {
                                    return Err("empty property name enum".into());
                                }
                                object.allowed_names = Some(
                                    opts.iter().filter_map(string).map(String::from).collect(),
                                );
                            } else {
                                object.names = Some(self.build(x)?)
                            }
                        }
                        _ => object.other = Some(self.build(x)?),
                    }
                    continue;
                }
                "not" => Test::Not(self.build(x)?),
                "if" => Test::If(
                    self.build(x)?,
                    m.get("then").map(|v| self.build(v)).transpose()?,
                    m.get("else").map(|v| self.build(v)).transpose()?,
                ),
                "allOf" => {
                    for rule in arr(x)? {
                        tests.push(Test::Ref(self.build(rule)?))
                    }
                    continue;
                }
                "anyOf" | "oneOf" => {
                    let mut union = Union {
                        exclusive: k == "oneOf",
                        ..Default::default()
                    };
                    let branches = arr(x)?;
                    let mut frequency: HashMap<&str, usize> = HashMap::new();
                    for rule in branches {
                        if let Some(req) = rule
                            .get::<Object>()
                            .and_then(|m| m.get("required"))
                            .and_then(Value::get::<Vec<Value>>)
                        {
                            for key in req.iter().filter_map(string) {
                                *frequency.entry(key).or_default() += 1
                            }
                        }
                    }
                    for rule in branches {
                        let n = self.build(rule)?;
                        // Each indexed branch has exactly one dispatch key. All keys
                        // present on the instance are visited, including collisions.
                        let key = rule
                            .get::<Object>()
                            .filter(|o| o.get("type").and_then(string) == Some("object"))
                            .and_then(|o| o.get("required"))
                            .and_then(|v| v.get::<Vec<Value>>())
                            .and_then(|a| a.iter().filter_map(string).min_by_key(|k| frequency[k]));
                        if let Some(k) = key {
                            union.indexed.entry(k.into()).or_default().push(n)
                        } else {
                            union.fallback.push(n)
                        }
                    }
                    Test::Union(union)
                }
                _ => return Err(format!("unsupported JSON Schema keyword: {k}").into()),
            };
            tests.push(t)
        }
        if has_object {
            // Known property names are constants. Evaluate overlapping patterns
            // once and attach every matching rule to the field.
            for (key, slot) in &mut object.fields {
                let mut matched = object
                    .patterns
                    .iter()
                    .filter(|(re, _)| re.is_match(key))
                    .peekable();
                if matched.peek().is_some() {
                    let mut combined = vec![Test::Ref(*slot)];
                    combined.extend(matched.map(|(_, id)| Test::Ref(*id)));
                    *slot = self.rules.len();
                    self.rules.push(combined)
                } else if let [Test::Ref(n)] = self.rules[*slot].as_slice() {
                    *slot = *n
                }
            }
            tests.push(Test::Object(object))
        }
        self.rules[id] = tests;
        Ok(id)
    }
}
