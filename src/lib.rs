#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod engine;
mod validator;
pub mod xml;
mod xsd;

pub use engine::Schema;
pub use tinyjson::JsonValue as Value;
pub use validator::Validator;
pub use xsd::{Catalog, Projection, Stats};

/// Fallible result shared by the schema, validation and conversion APIs.
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub(crate) type Object = std::collections::HashMap<String, Value>;

/// Parse a JSON value. XML scalar values are always represented by strings.
pub fn parse(input: &str) -> Result<Value> {
    Ok(input.parse::<Value>()?)
}

/// Stable, compact JSON. Object member order has no XML semantics.
pub fn stringify(value: &Value) -> Result<String> {
    fn write(out: &mut String, value: &Value) -> Result<()> {
        match value {
            Value::Array(v) => {
                out.push('[');
                for (i, item) in v.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write(out, item)?;
                }
                out.push(']');
            }
            Value::Object(map) => {
                let mut keys: Vec<_> = map.keys().collect();
                keys.sort_unstable();
                out.push('{');
                for (i, key) in keys.into_iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&Value::String(key.clone()).stringify()?);
                    out.push(':');
                    write(out, &map[key])?;
                }
                out.push('}');
            }
            _ => out.push_str(&value.stringify()?),
        }
        Ok(())
    }
    let mut out = String::new();
    write(&mut out, value)?;
    Ok(out)
}

pub(crate) fn obj<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::Object(
        entries
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
    )
}
pub(crate) fn strval(s: impl Into<String>) -> Value {
    Value::String(s.into())
}
pub(crate) fn strings(values: impl IntoIterator<Item = impl Into<String>>) -> Value {
    Value::Array(values.into_iter().map(strval).collect())
}
pub(crate) fn put(v: &mut Value, k: &str, x: Value) {
    if let Value::Object(m) = v {
        m.insert(k.to_owned(), x);
    } else {
        unreachable!("schema object")
    }
}
pub(crate) fn string(v: &Value) -> Option<&str> {
    v.get::<String>().map(String::as_str)
}
