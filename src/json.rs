use crate::{Result, Value};
use std::{
    fmt::{self, Write},
    ops::Range,
};

mod buffer;
pub use buffer::{ChunkedJson, JsonBuffer};

/// Parse a JSON value. XML scalar values are always represented by strings.
pub fn parse(input: &str) -> Result<Value> {
    Ok(input.parse::<Value>()?)
}

/// Compact JSON with object keys sorted lexicographically at every level.
pub fn stringify(value: &Value) -> Result<String> {
    let mut out = String::new();
    write_value::<()>(&mut out, value)?;
    Ok(out)
}

// Both paths use the same encoder. One-shot serialization records no offsets.
trait Index: Sized {
    fn new(value: &Value) -> Self;
    fn defer_children(&self) -> bool {
        false
    }
    fn push(&mut self, key: Option<&str>, span: Range<usize>, child: Self);
}

impl Index for () {
    fn new(_: &Value) {}
    fn push(&mut self, _: Option<&str>, _: Range<usize>, _: Self) {}
}

fn write_value<I: Index>(out: &mut String, value: &Value) -> Result<I> {
    let mut index = I::new(value);
    if index.defer_children() {
        write_value::<()>(out, value)?;
        return Ok(index);
    }
    match value {
        Value::Null => out.push_str("null"),
        Value::Boolean(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) if n.is_finite() => {
            // Preserve negative zero and the shortest decimal spelling of large floats.
            let integer = *n as i64;
            if n.abs() < (1_u64 << 53) as f64 && n.to_bits() == (integer as f64).to_bits() {
                write!(out, "{integer}")?;
            } else {
                write!(out, "{n}")?;
            }
        }
        Value::String(s) => write_string(out, s)?,
        Value::Array(items) => {
            let base = out.len();
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                let start = out.len() - base;
                let child = write_value(out, item)?;
                index.push(None, start..out.len() - base, child);
            }
            out.push(']');
        }
        // Small objects dominate both ordered XML nodes and tabular records.
        Value::Object(map) if map.len() <= 1 => write_object(out, map.iter(), &mut index)?,
        Value::Object(map) if map.len() <= 8 => {
            let mut entries = map.iter();
            let mut slots = [entries.next().unwrap(); 8];
            let members = &mut slots[..map.len()];
            for (slot, entry) in members[1..].iter_mut().zip(entries) {
                *slot = entry;
            }
            members.sort_unstable_by_key(|&(key, _)| key);
            write_object(out, members.iter().copied(), &mut index)?;
        }
        Value::Object(map) => {
            let mut entries: Vec<_> = map.iter().collect();
            entries.sort_unstable_by_key(|&(key, _)| key);
            write_object(out, entries.into_iter(), &mut index)?;
        }
        Value::Number(_) => out.push_str(&value.stringify()?),
    }
    Ok(index)
}

fn write_object<'a>(
    out: &mut String,
    entries: impl Iterator<Item = (&'a String, &'a Value)>,
    index: &mut impl Index,
) -> Result<()> {
    let base = out.len();
    out.push('{');
    for (i, (key, value)) in entries.enumerate() {
        if i > 0 {
            out.push(',');
        }
        write_string(out, key)?;
        out.push(':');
        let start = out.len() - base;
        let child = write_value(out, value)?;
        index.push(Some(key), start..out.len() - base, child);
    }
    out.push('}');
    Ok(())
}

fn needs_escape(byte: u8) -> bool {
    (byte < 0x20) | (byte == b'"') | (byte == b'\\')
}

#[inline]
pub(crate) fn write_string(out: &mut String, s: &str) -> fmt::Result {
    out.push('"');
    if s.len() < 32 && !s.bytes().any(needs_escape) {
        out.push_str(s);
    } else {
        write_escaped(out, s)?;
    }
    out.push('"');
    Ok(())
}

fn write_escaped(out: &mut String, s: &str) -> fmt::Result {
    let mut start = 0;
    for (n, bytes) in s.as_bytes().chunks(32).enumerate() {
        // A branchless test lets LLVM skip a full block between escapes.
        if bytes.len() == 32 && !bytes.iter().fold(false, |any, &b| any | needs_escape(b)) {
            continue;
        }
        for (i, &byte) in bytes.iter().enumerate() {
            if !needs_escape(byte) {
                continue;
            }
            // Block boundaries can split a code point. Escape positions cannot.
            let pos = n * 32 + i;
            if start != pos {
                out.push_str(&s[start..pos]);
            }
            match byte {
                b'"' => out.push_str("\\\""),
                b'\\' => out.push_str("\\\\"),
                b'\n' => out.push_str("\\n"),
                b'\r' => out.push_str("\\r"),
                b'\t' => out.push_str("\\t"),
                0x08 => out.push_str("\\b"),
                0x0c => out.push_str("\\f"),
                _ => write!(out, "\\u{byte:04x}")?,
            }
            start = pos + 1;
        }
    }
    out.push_str(&s[start..]);
    Ok(())
}
