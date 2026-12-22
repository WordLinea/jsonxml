//! Compiled JSON Schema predicates with local references and required-key dispatch.
use crate::{Object, Result, Value, string};
use regex_lite::Regex;
use std::collections::{HashMap, HashSet};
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
            active: HashMap::new(),
            patterns: HashMap::new(),
        };
        let root = c.reference("#", 0)?;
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
    active: Table,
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
    fn reference(&mut self, s: &str, depth: usize) -> Result<Id> {
        if let Some(&id) = self.refs.get(s) {
            if self.active.get(s) == Some(&depth) {
                return Err(format!("non-consuming reference cycle {s}").into());
            }
            return Ok(id);
        }
        let mut v = self.root;
        if s != "#" {
            for part in s
                .strip_prefix("#/")
                .ok_or("expected local JSON pointer")?
                .split('/')
            {
                let token = part.replace("~1", "/").replace("~0", "~");
                v = match v {
                    Value::Object(m) => m.get(&token),
                    Value::Array(a) => token.parse::<usize>().ok().and_then(|i| a.get(i)),
                    _ => None,
                }
                .ok_or_else(|| format!("unresolved reference {s}"))?;
            }
        }
        self.refs.insert(s.into(), self.rules.len());
        self.active.insert(s.into(), depth);
        let id = self.build(v, depth)?;
        self.active.remove(s);
        Ok(id)
    }
    fn build(&mut self, v: &Value, depth: usize) -> Result<Id> {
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
                "$ref" => Test::Ref(self.reference(text(x)?, depth)?),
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
                "items" => Test::Items(self.build(x, depth + 1)?),
                "contains" => Test::Contains(
                    self.build(x, depth + 1)?,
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
                                object
                                    .fields
                                    .insert(key.clone(), self.build(rule, depth + 1)?);
                            }
                        }
                        "patternProperties" => {
                            for (key, rule) in map(x)? {
                                object
                                    .patterns
                                    .push((self.regex(key)?, self.build(rule, depth + 1)?))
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
                                object.names = Some(self.build(x, depth + 1)?)
                            }
                        }
                        _ => object.other = Some(self.build(x, depth + 1)?),
                    }
                    continue;
                }
                "not" => Test::Not(self.build(x, depth)?),
                "if" => Test::If(
                    self.build(x, depth)?,
                    m.get("then").map(|v| self.build(v, depth)).transpose()?,
                    m.get("else").map(|v| self.build(v, depth)).transpose()?,
                ),
                "allOf" => {
                    for rule in arr(x)? {
                        tests.push(Test::Ref(self.build(rule, depth)?))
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
                        let n = self.build(rule, depth)?;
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
