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

fn write_value(out: &mut String, value: &Value) -> Result<()> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Boolean(b) => out.push_str(if *b { "true" } else { "false" }),
        // Delegate invalid numbers to preserve tinyjson's public error type.
        Value::Number(n) if !n.is_finite() => out.push_str(&value.stringify()?),
        Value::Number(n) => write_number(out, *n)?,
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
    }
    Ok(())
}

fn write_number(out: &mut String, n: f64) -> fmt::Result {
    // The exact integer range preserves decimal spelling. Compare bits to keep -0.
    const MAX_SAFE_INTEGER: f64 = ((1_u64 << 53) - 1) as f64;
    let integer = n as i64;
    if n.abs() <= MAX_SAFE_INTEGER && n.to_bits() == (integer as f64).to_bits() {
        write!(out, "{integer}")
    } else {
        write!(out, "{n}")
    }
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

fn is_plain(bytes: &[u8]) -> bool {
    !bytes.iter().fold(false, |any, &b| any | needs_escape(b))
}

#[inline]
pub(crate) fn write_string(out: &mut String, s: &str) -> fmt::Result {
    out.push('"');
    let (blocks, tail) = s.as_bytes().as_chunks::<8>();
    if s.len() < 32
        && blocks.iter().all(|block| is_plain(block))
        && !tail.iter().copied().any(needs_escape)
    {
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
        if bytes.len() == 32 && is_plain(bytes) {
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
