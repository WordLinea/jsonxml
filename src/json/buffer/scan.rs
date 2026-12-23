//! Validate a UTF-8 document and collect byte ranges without building a Value tree.
use super::{Children, DEFER_LIMIT, Layout, needs_escape};
use crate::{Result, Value, parse};
use std::ops::Range;

pub(super) fn whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

pub(super) fn index(text: &str) -> Result<Layout> {
    let mut cursor = Cursor {
        text,
        pos: 0,
        pending: Vec::new(),
    };
    let layout = cursor.value(0)?;
    if cursor.pos != text.len() {
        return Err("trailing JSON data".into());
    }
    Ok(layout)
}

struct Cursor<'a> {
    text: &'a str,
    pos: usize,
    // Short sibling containers reuse the same scratch space.
    pending: Vec<(Option<&'a str>, Range<usize>, Layout)>,
}

impl<'a> Cursor<'a> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.pos).copied()
    }

    fn eat(&mut self, byte: u8) -> bool {
        if self.peek() != Some(byte) {
            return false;
        }
        self.pos += 1;
        true
    }

    fn space(&mut self) {
        while self.peek().is_some_and(|b| whitespace(b as char)) {
            self.pos += 1;
        }
    }

    fn value(&mut self, depth: usize) -> Result<Layout> {
        match self.peek() {
            Some(b'[' | b'{') => self.container(depth),
            Some(b'"') => Ok(Layout::Text(self.string()?.1)),
            Some(b'-' | b'0'..=b'9') => {
                self.eat(b'-');
                if !self.eat(b'0') {
                    self.digits()?;
                }
                if self.eat(b'.') {
                    self.digits()?;
                }
                if self.eat(b'e') || self.eat(b'E') {
                    if !self.eat(b'-') {
                        self.eat(b'+');
                    }
                    self.digits()?;
                }
                Ok(Layout::Scalar)
            }
            _ => {
                for literal in ["true", "false", "null"] {
                    if self.text[self.pos..].starts_with(literal) {
                        self.pos += literal.len();
                        return Ok(Layout::Scalar);
                    }
                }
                Err(format!("expected JSON value at byte {}", self.pos).into())
            }
        }
    }

    fn digits(&mut self) -> Result<()> {
        let start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if start == self.pos {
            return Err("expected digit".into());
        }
        Ok(())
    }

    // Return the source token and its decoded UTF-8 length. Only keys in
    // containers that keep an index need an owned copy.
    fn string(&mut self) -> Result<(&'a str, usize)> {
        let start = self.pos;
        if !self.eat(b'"') {
            return Err("expected JSON string".into());
        }
        let mut decoded = 0;
        loop {
            let bytes = &self.text.as_bytes()[self.pos..];
            let mut clean = 0;
            for block in bytes.as_chunks::<16>().0 {
                if block
                    .iter()
                    .fold(false, |found, &b| found | needs_escape(b))
                {
                    break;
                }
                clean += 16;
            }
            let n = bytes[clean..]
                .iter()
                .position(|&b| needs_escape(b))
                .ok_or("unterminated string")?;
            self.pos += clean + n;
            decoded += clean + n;
            if self.eat(b'"') {
                return Ok((&self.text[start..self.pos], decoded));
            }
            if !self.eat(b'\\') {
                return Err("unescaped control character".into());
            }
            match self.peek() {
                Some(b'u') => decoded += self.unicode_len()?,
                Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => {
                    self.pos += 1;
                    decoded += 1;
                }
                _ => return Err("invalid string escape".into()),
            }
        }
    }

    fn code_unit(&mut self) -> Result<u16> {
        let hex = self
            .text
            .get(self.pos..self.pos + 4)
            .ok_or("short Unicode escape")?;
        if !hex.as_bytes().iter().all(u8::is_ascii_hexdigit) {
            return Err("invalid Unicode escape".into());
        }
        self.pos += 4;
        Ok(u16::from_str_radix(hex, 16)?)
    }

    fn unicode_len(&mut self) -> Result<usize> {
        self.pos += 1; // u
        let unit = self.code_unit()?;
        if let Some(c) = char::from_u32(unit.into()) {
            return Ok(c.len_utf8());
        }
        if (0xd800..=0xdbff).contains(&unit)
            && self.eat(b'\\')
            && self.eat(b'u')
            && (0xdc00..=0xdfff).contains(&self.code_unit()?)
        {
            return Ok(4);
        }
        Err("unpaired UTF-16 surrogate".into())
    }

    fn container(&mut self, depth: usize) -> Result<Layout> {
        if depth >= 256 {
            return Err("JSON nesting exceeds 256 containers".into());
        }
        let base = self.pos;
        let object = self.text.as_bytes()[base] == b'{';
        let close = if object { b'}' } else { b']' };
        self.pos += 1;
        self.space();
        let mark = self.pending.len();
        let mut children = (depth == 0).then(Children::default);
        if !self.eat(close) {
            loop {
                let key = if object {
                    let (key, _) = self.string()?;
                    self.space();
                    if !self.eat(b':') {
                        return Err("expected colon".into());
                    }
                    self.space();
                    Some(key)
                } else {
                    None
                };
                let start = self.pos;
                let layout = self.value(depth + 1)?;
                let span = start - base..self.pos - base;
                self.space();
                if children.is_none() && self.pos - base >= DEFER_LIMIT {
                    let parent = children.insert(Children::default());
                    for (k, range, child) in self.pending.drain(mark..) {
                        parent.push_raw(k, range, child)?;
                    }
                }
                if let Some(parent) = &mut children {
                    parent.push_raw(key, span, layout)?;
                } else {
                    self.pending.push((key, span, layout));
                }
                if self.eat(close) {
                    break;
                }
                if !self.eat(b',') {
                    return Err("expected comma".into());
                }
                self.space();
            }
        }
        self.pending.truncate(mark);
        Ok(match children {
            Some(c) => Layout::Container(Box::new(c)),
            None => Layout::Deferred,
        })
    }
}

impl Children {
    fn push_raw(&mut self, token: Option<&str>, span: Range<usize>, child: Layout) -> Result<()> {
        let key = match token {
            None => None,
            Some(s) if !s.contains('\\') => Some(s[1..s.len() - 1].into()),
            Some(s) => {
                let Value::String(key) = parse(s)? else {
                    unreachable!()
                };
                Some(key.into_boxed_str())
            }
        };
        self.push(key, span, child);
        Ok(())
    }
}
