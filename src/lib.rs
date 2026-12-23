#![doc = include_str!("../docs/guide.md")]
#![forbid(unsafe_code)]

mod engine;
mod json;
mod validator;
pub mod xml;
mod xsd;

pub use engine::Schema;
pub use json::{ChunkedJson, JsonBuffer, parse, stringify};
pub use tinyjson::JsonValue as Value;
pub use validator::Validator;
pub use xsd::{Catalog, Projection, Stats};

/// Fallible result shared by the schema, validation and conversion APIs.
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub(crate) type Object = std::collections::HashMap<String, Value>;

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
