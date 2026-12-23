use super::{Index, needs_escape, parse, write_escaped, write_value};
use crate::{Result, Value};
use std::{borrow::Cow, ops::Range};

mod chunks;
pub use chunks::ChunkedJson;

/// An indexed JSON string for repeated edits by JSON Pointer.
///
/// The buffer owns its text and index. Changes to the original [Value] have
/// no effect on it. Use [super::stringify] for one-shot serialization.
///
/// Each edit encodes the replacement and updates the index along its path.
/// A change in encoded length also moves the trailing bytes of the string.
pub struct JsonBuffer {
    text: String,
    layout: Layout,
}

impl JsonBuffer {
    /// Encode once, recording the byte range of each child in its parent.
    pub fn new(value: &Value) -> Result<Self> {
        let mut text = String::new();
        let layout = write_value(&mut text, value)?;
        Ok(Self { text, layout })
    }

    /// Borrow the current JSON without allocating or serializing.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Take ownership of the current JSON without copying its bytes.
    pub fn into_string(self) -> String {
        self.text
    }

    /// Split the text once for consumers that can accept a sequence of slices.
    /// Length-changing edits then move bytes only within the affected chunks.
    pub fn into_chunked(self) -> ChunkedJson {
        ChunkedJson::from(self)
    }

    /// Replace an existing value by JSON Pointer. The empty pointer replaces
    /// the document. Escape `~` as `~0` and `/` as `~1` in object keys.
    /// An invalid pointer or unencodable value leaves the document unchanged.
    pub fn replace(&mut self, pointer: &str, value: &Value) -> Result<()> {
        self.layout
            .edit(&mut self.text, pointer, Edit::Value(value))
    }

    /// Replace a UTF-8 byte range within a string. Offsets refer to the decoded
    /// string and must lie on character boundaries, as in `String::replace_range`.
    /// Strings containing JSON escapes are decoded and re-encoded individually.
    pub fn replace_text(&mut self, pointer: &str, range: Range<usize>, text: &str) -> Result<()> {
        self.layout
            .edit(&mut self.text, pointer, Edit::Text(range, text))
    }
}

enum Edit<'a> {
    Value(&'a Value),
    Text(Range<usize>, &'a str),
}

enum Layout {
    Scalar,
    Text(usize),
    Container(Children),
}

struct Children {
    entries: Vec<Entry>,
}

struct Entry {
    key: Option<Box<str>>,
    len: usize,
    partial: usize,
    layout: Layout,
}

impl Index for Layout {
    fn new(value: &Value) -> Self {
        let count = match value {
            Value::Array(a) => a.len(),
            Value::Object(m) => m.len(),
            Value::String(s) => return Self::Text(s.len()),
            _ => return Self::Scalar,
        };
        Self::Container(Children {
            entries: Vec::with_capacity(count),
        })
    }

    fn push(&mut self, key: Option<&str>, span: Range<usize>, layout: Self) {
        let Self::Container(children) = self else {
            unreachable!()
        };
        children.push(key, span, layout);
    }
}

impl Layout {
    fn edit(&mut self, text: &mut impl Storage, pointer: &str, edit: Edit<'_>) -> Result<()> {
        let mut tokens = pointer.split('/');
        if tokens.next() != Some("") {
            return Err("expected JSON Pointer".into());
        }
        self.descend(text, 0..text.len(), tokens, edit)
    }

    fn descend<'a>(
        &mut self,
        text: &mut impl Storage,
        span: Range<usize>,
        mut tokens: impl Iterator<Item = &'a str>,
        edit: Edit<'_>,
    ) -> Result<()> {
        let Some(token) = tokens.next() else {
            return self.apply(text, span, edit);
        };
        let Self::Container(children) = self else {
            return Err("cannot descend into a scalar".into());
        };
        let i = children.position(token).ok_or("unresolved JSON Pointer")?;
        let end = span.start + children.end(i + 1);
        let entry = &mut children.entries[i];
        let before = text.len();
        entry
            .layout
            .descend(text, end - entry.len..end, tokens, edit)?;
        if text.len() != before {
            children.resize(i, text.len() as isize - before as isize);
        }
        Ok(())
    }

    fn apply(&mut self, text: &mut impl Storage, span: Range<usize>, edit: Edit<'_>) -> Result<()> {
        let next = match edit {
            Edit::Value(value) => JsonBuffer::new(value)?,
            Edit::Text(range, replacement) => {
                let Self::Text(len) = self else {
                    return Err("expected a JSON string".into());
                };
                if span.len() == *len + 2 {
                    // With no escapes, decoded offsets map directly to the content.
                    if range.start > range.end || range.end > *len {
                        return Err("invalid UTF-8 range".into());
                    }
                    let start = span.start + 1;
                    let encoded = encode_text(replacement)?;
                    text.splice(start + range.start..start + range.end, &encoded)?;
                    *len = *len - range.len() + replacement.len();
                    return Ok(());
                }
                let Value::String(mut decoded) = parse(&text.slice(span.clone()))? else {
                    unreachable!()
                };
                decoded.get(range.clone()).ok_or("invalid UTF-8 range")?;
                decoded.replace_range(range, replacement);
                JsonBuffer::new(&Value::String(decoded))?
            }
        };
        text.splice(span, &next.text)?;
        *self = next.layout;
        Ok(())
    }
}

trait Storage {
    fn len(&self) -> usize;
    fn slice(&self, range: Range<usize>) -> Cow<'_, str>;
    fn splice(&mut self, range: Range<usize>, replacement: &str) -> Result<()>;
}

impl Storage for String {
    fn len(&self) -> usize {
        self.len()
    }
    fn slice(&self, range: Range<usize>) -> Cow<'_, str> {
        Cow::Borrowed(&self[range])
    }
    fn splice(&mut self, range: Range<usize>, replacement: &str) -> Result<()> {
        self.get(range.clone()).ok_or("invalid UTF-8 range")?;
        self.replace_range(range, replacement);
        Ok(())
    }
}

impl Children {
    // A zero-based Fenwick tree tracks byte lengths, including intervening keys
    // and punctuation. Entry i holds the total from i & (i + 1) through i.
    fn push(&mut self, key: Option<&str>, span: Range<usize>, layout: Layout) {
        let i = self.entries.len();
        let partial = span.end - self.end(i & (i + 1));
        self.entries.push(Entry {
            key: key.map(Into::into),
            len: span.len(),
            partial,
            layout,
        });
    }

    fn end(&self, mut count: usize) -> usize {
        let mut end = 0;
        while count != 0 {
            end += self.entries[count - 1].partial;
            count &= count - 1;
        }
        end
    }

    fn position(&self, token: &str) -> Option<usize> {
        if self.entries.first()?.key.is_some() {
            let key = pointer_key(token)?;
            self.entries
                .binary_search_by(|e| e.key.as_deref().cmp(&Some(key.as_ref())))
                .ok()
        } else {
            if (token.len() > 1 && token.starts_with('0'))
                || !token.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            token.parse().ok().filter(|&i| i < self.entries.len())
        }
    }

    fn resize(&mut self, mut i: usize, delta: isize) {
        self.entries[i].len = self.entries[i].len.checked_add_signed(delta).unwrap();
        while let Some(slot) = self.entries.get_mut(i) {
            slot.partial = slot.partial.checked_add_signed(delta).unwrap();
            i |= i + 1;
        }
    }
}

fn encode_text(s: &str) -> Result<Cow<'_, str>> {
    if !s.bytes().any(needs_escape) {
        return Ok(Cow::Borrowed(s));
    }
    let mut escaped = String::new();
    write_escaped(&mut escaped, s)?;
    Ok(Cow::Owned(escaped))
}

fn pointer_key(token: &str) -> Option<Cow<'_, str>> {
    if !token.contains('~') {
        return Some(Cow::Borrowed(token));
    }
    let mut key = String::new();
    let mut chars = token.chars();
    while let Some(c) = chars.next() {
        key.push(match c {
            '~' => match chars.next()? {
                '0' => '~',
                '1' => '/',
                _ => return None,
            },
            _ => c,
        });
    }
    Some(Cow::Owned(key))
}
