use crate::{Result, Value};
use std::fmt::{self, Write};

/// Parse a JSON value. XML scalar values are always represented by strings.
pub fn parse(input: &str) -> Result<Value> {
    Ok(input.parse::<Value>()?)
}

/// Compact JSON with object keys sorted lexicographically at every level.
pub fn stringify(value: &Value) -> Result<String> {
    let mut out = String::new();
    write_value(&mut out, value)?;
    Ok(out)
}

pub(crate) fn write_value(out: &mut String, value: &Value) -> Result<()> {
    match value {
        Value::String(s) => write_string(out, s)?,
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(out, item)?;
            }
            out.push(']');
        }
        // Ordered XML nodes have one tag and, optionally, an attribute map.
        Value::Object(map) if map.len() <= 1 => write_object(out, map.iter())?,
        Value::Object(map) if map.len() == 2 => {
            let mut entries = map.iter();
            let mut pair = [entries.next().unwrap(), entries.next().unwrap()];
            pair.sort_unstable_by_key(|&(key, _)| key);
            write_object(out, pair.into_iter())?;
        }
        Value::Object(map) => {
            let mut entries: Vec<_> = map.iter().collect();
            entries.sort_unstable_by_key(|&(key, _)| key);
            write_object(out, entries.into_iter())?;
        }
        _ => out.push_str(&value.stringify()?),
    }
    Ok(())
}

fn write_object<'a>(
    out: &mut String,
    entries: impl Iterator<Item = (&'a String, &'a Value)>,
) -> Result<()> {
    out.push('{');
    for (i, (key, value)) in entries.enumerate() {
        if i > 0 {
            out.push(',');
        }
        write_string(out, key)?;
        out.push(':');
        write_value(out, value)?;
    }
    out.push('}');
    Ok(())
}

fn needs_escape(byte: u8) -> bool {
    (byte < 0x20) | (byte == b'"') | (byte == b'\\')
}

// Check whole blocks without branching per byte so LLVM can vectorize the scan.
fn needs_escaping(s: &str) -> bool {
    let (blocks, tail) = s.as_bytes().as_chunks::<32>();
    blocks
        .iter()
        .any(|block| block.iter().fold(false, |any, &b| any | needs_escape(b)))
        || tail.iter().copied().any(needs_escape)
}

#[inline]
pub(crate) fn write_string(out: &mut String, s: &str) -> fmt::Result {
    out.push('"');
    if needs_escaping(s) {
        write_escaped(out, s)?;
    } else {
        out.push_str(s);
    }
    out.push('"');
    Ok(())
}

fn write_escaped(out: &mut String, s: &str) -> fmt::Result {
    let mut start = 0;
    for (i, byte) in s.bytes().enumerate() {
        // Only ASCII bytes need escaping, so both slice boundaries are UTF-8 safe.
        if !needs_escape(byte) {
            continue;
        }
        out.push_str(&s[start..i]);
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
        start = i + 1;
    }
    out.push_str(&s[start..]);
    Ok(())
}
