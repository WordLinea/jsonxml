use super::{Index, array_index, needs_escape, parse, pointer_key, write_escaped, write_value};
use crate::{Result, Value};
use std::{
    borrow::Cow,
    collections::{HashMap, VecDeque},
    ops::Range,
};

mod chunks;
mod scan;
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
    /// Validate and index an owned JSON string in place. Keeps key order,
    /// number spelling and inner whitespace. Outer whitespace is trimmed.
    /// Accepts up to 256 nested containers. For duplicate keys, pointers
    /// address the last member, matching [crate::parse].
    ///
    /// The full input is validated before returning. Small nested containers
    /// are indexed on first use with a bounded cache for sibling records.
    pub fn from_json(mut text: String) -> Result<Self> {
        text.truncate(text.trim_end_matches(scan::whitespace).len());
        let start = text.len() - text.trim_start_matches(scan::whitespace).len();
        text.drain(..start);
        let layout = scan::index(&text)?;
        Ok(Self { text, layout })
    }

    /// Encode a value with sorted keys and an index for repeated edits.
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
    Deferred,
    Container(Box<Children>),
}

#[derive(Default)]
struct Children {
    entries: Vec<Entry>,
    keys: HashMap<Box<str>, usize>,
    last_end: usize,
    recent: VecDeque<usize>,
}

struct Entry {
    len: usize,
    partial: usize,
    layout: Layout,
}

// Bound the work needed to expand one unindexed subtree. Charge each node
// for structure so a deep chain of empty keys cannot exhaust the stack.
const DEFER_LIMIT: usize = 512;

fn remaining_budget(value: &Value, budget: usize) -> Option<usize> {
    let budget = budget.checked_sub(8)?;
    match value {
        Value::Object(map) => map.iter().try_fold(budget, |left, (k, v)| {
            remaining_budget(v, left.checked_sub(k.len())?)
        }),
        Value::Array(items) => items
            .iter()
            .try_fold(budget, |left, item| remaining_budget(item, left)),
        Value::String(s) => budget.checked_sub(s.len()),
        _ => Some(budget),
    }
}

impl Index for Layout {
    fn defer_children(&self) -> bool {
        matches!(self, Self::Deferred)
    }

    fn new(value: &Value) -> Self {
        let count = match value {
            Value::Array(a) => a.len(),
            Value::Object(m) => m.len(),
            Value::String(s) => return Self::Text(s.len()),
            _ => return Self::Scalar,
        };
        if remaining_budget(value, DEFER_LIMIT).is_some() {
            return Self::Deferred;
        }
        Self::Container(Box::new(Children {
            entries: Vec::with_capacity(count),
            ..Children::default()
        }))
    }

    fn push(&mut self, key: Option<&str>, span: Range<usize>, layout: Self) {
        if let Self::Container(children) = self {
            children.push(key.map(Into::into), span, layout);
        }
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
        if matches!(self, Self::Deferred) {
            *self = scan::index(&text.slice(span.clone()))?;
        }
        let Self::Container(children) = self else {
            return Err("cannot descend into a scalar".into());
        };
        let i = children.position(token).ok_or("unresolved JSON Pointer")?;
        if matches!(children.entries[i].layout, Self::Deferred) {
            children.remember(i);
        }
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
    // A scan that edits every record must not retain a map for every row.
    fn remember(&mut self, i: usize) {
        const LIMIT: usize = 64;
        if self.entries.len() <= LIMIT {
            return;
        }
        if self.recent.len() == LIMIT {
            let old = self.recent.pop_front().unwrap();
            let entry = &mut self.entries[old];
            if entry.len <= DEFER_LIMIT && matches!(entry.layout, Layout::Container(_)) {
                entry.layout = Layout::Deferred;
            }
        }
        self.recent.push_back(i);
    }

    // A zero-based Fenwick tree tracks byte lengths, including intervening keys
    // and punctuation. Entry i holds the total from i & (i + 1) through i.
    fn push(&mut self, key: Option<Box<str>>, span: Range<usize>, layout: Layout) {
        let i = self.entries.len();
        // Combine only completed blocks. Across n pushes each block is
        // consumed at most once, so building the index is linear.
        let mut partial = span.end - self.last_end;
        self.last_end = span.end;
        let mut j = i;
        while j > (i & (i + 1)) {
            partial += self.entries[j - 1].partial;
            j &= j - 1;
        }
        if let Some(key) = key {
            self.keys.insert(key, i);
        }
        self.entries.push(Entry {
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
        if !self.keys.is_empty() {
            let key = pointer_key(token)?;
            self.keys.get(key.as_ref()).copied()
        } else {
            array_index(token).filter(|&i| i < self.entries.len())
        }
    }

    fn resize(&mut self, mut i: usize, delta: isize) {
        let entry = &mut self.entries[i];
        let was_large = entry.len > DEFER_LIMIT;
        entry.len = entry.len.checked_add_signed(delta).unwrap();
        // A growing child may have left the queue while too large to defer.
        if was_large
            && entry.len <= DEFER_LIMIT
            && matches!(entry.layout, Layout::Container(_))
            && !self.recent.contains(&i)
        {
            self.remember(i);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinking_rows_rejoin_the_bounded_index_cache() -> Result<()> {
        let rows = Value::Array(vec![parse(r#"{"label":"🦀"}"#)?; 129]);
        check_shrinking_rows(JsonBuffer::new(&rows)?)?;
        check_shrinking_rows(JsonBuffer::from_json(crate::stringify(&rows)?)?)
    }

    fn check_shrinking_rows(mut doc: JsonBuffer) -> Result<()> {
        // Only the escaped representation exceeds the deferred indexing limit.
        let large = "\u{1}".repeat(100);
        for i in 0..129 {
            doc.replace_text(&format!("/{i}/label"), 0..4, &large)?;
        }
        for i in 0..129 {
            doc.replace_text(&format!("/{i}/label"), 0..large.len(), "雪")?;
        }
        let Layout::Container(root) = &doc.layout else {
            panic!("expected an indexed array");
        };
        let expanded = root
            .entries
            .iter()
            .filter(|entry| matches!(entry.layout, Layout::Container(_)))
            .count();
        assert!(expanded <= 64, "{expanded} expanded rows");
        doc.replace_text("/0/label", 0..3, "first")?;
        doc.replace_text("/128/label", 0..3, "last")?;
        let result = parse(doc.as_str())?;
        assert_eq!(result[0]["label"], Value::String("first".into()));
        assert_eq!(result[128]["label"], Value::String("last".into()));
        Ok(())
    }
}
