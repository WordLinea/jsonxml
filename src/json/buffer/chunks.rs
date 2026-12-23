use super::{Edit, JsonBuffer, Layout, Storage};
use crate::{Result, Value};
use std::{borrow::Cow, ops::Range};

/// Indexed JSON split into UTF-8 chunks for streaming or vectored I/O.
/// Create it with [JsonBuffer::into_chunked].
pub struct ChunkedJson {
    text: Chunks,
    layout: Layout,
}

impl From<JsonBuffer> for ChunkedJson {
    fn from(doc: JsonBuffer) -> Self {
        let len = doc.text.len();
        let parts = if len <= TARGET {
            vec![doc.text]
        } else {
            split(&doc.text).collect()
        };
        Self {
            text: Chunks { parts, len },
            layout: doc.layout,
        }
    }
}

impl ChunkedJson {
    /// Borrow all JSON bytes in order. A chunk may end inside a JSON token.
    pub fn chunks(&self) -> impl ExactSizeIterator<Item = &str> {
        self.text.parts.iter().map(String::as_str)
    }

    /// Replace a value using the same JSON Pointer rules as [JsonBuffer::replace].
    pub fn replace(&mut self, pointer: &str, value: &Value) -> Result<()> {
        self.layout
            .edit(&mut self.text, pointer, Edit::Value(value))
    }

    /// Edit decoded UTF-8 bytes as in [JsonBuffer::replace_text].
    pub fn replace_text(&mut self, pointer: &str, range: Range<usize>, text: &str) -> Result<()> {
        self.layout
            .edit(&mut self.text, pointer, Edit::Text(range, text))
    }
}

const TARGET: usize = 64 * 1024;

struct Chunks {
    parts: Vec<String>,
    len: usize,
}

fn split(mut s: &str) -> impl Iterator<Item = String> + '_ {
    std::iter::from_fn(move || {
        if s.is_empty() {
            return None;
        }
        let mut n = s.len().min(TARGET);
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        let (head, tail) = s.split_at(n);
        s = tail;
        Some(head.to_owned())
    })
}

impl Chunks {
    fn locate(&self, mut offset: usize) -> (usize, usize) {
        for (i, part) in self.parts.iter().enumerate() {
            if offset <= part.len() {
                return (i, offset);
            }
            offset -= part.len();
        }
        unreachable!("indexed offset beyond document")
    }
}

impl Storage for Chunks {
    fn len(&self) -> usize {
        self.len
    }

    fn slice(&self, range: Range<usize>) -> Cow<'_, str> {
        let (a, start) = self.locate(range.start);
        let (b, end) = self.locate(range.end);
        if a == b {
            return Cow::Borrowed(&self.parts[a][start..end]);
        }
        let mut result = String::with_capacity(range.len());
        result.push_str(&self.parts[a][start..]);
        for part in &self.parts[a + 1..b] {
            result.push_str(part);
        }
        result.push_str(&self.parts[b][..end]);
        Cow::Owned(result)
    }

    fn splice(&mut self, range: Range<usize>, replacement: &str) -> Result<()> {
        let (a, start) = self.locate(range.start);
        let (b, end) = self.locate(range.end);
        if !self.parts[a].is_char_boundary(start) || !self.parts[b].is_char_boundary(end) {
            return Err("invalid UTF-8 range".into());
        }
        if a == b && self.parts[a].len() - range.len() + replacement.len() <= 2 * TARGET {
            self.parts[a].replace_range(start..end, replacement);
        } else {
            let mut joined = self.parts[a][..start].to_owned();
            joined.push_str(replacement);
            joined.push_str(&self.parts[b][end..]);
            self.parts.splice(a..=b, split(&joined));
        }
        self.len = self.len - range.len() + replacement.len();
        Ok(())
    }
}
