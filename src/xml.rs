//! Ordered XML trees. Children reside in arrays, attributes under :@.
use crate::{Object, Result, Value, obj, string, strval};
use roxmltree::{Document, Node};
use std::{borrow::Cow, collections::HashSet};

/// Decode UTF-8 or UTF-16 with a byte order mark. Plain UTF-8 borrows the input.
pub fn decode(bytes: &[u8]) -> Result<Cow<'_, str>> {
    if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
        let little = bytes[0] == 0xff;
        if !bytes.len().is_multiple_of(2) {
            return Err("truncated UTF-16".into());
        }
        let units = bytes[2..].as_chunks::<2>().0.iter().map(|x| {
            if little {
                u16::from_le_bytes(*x)
            } else {
                u16::from_be_bytes(*x)
            }
        });
        return Ok(Cow::Owned(
            char::decode_utf16(units).collect::<std::result::Result<String, _>>()?,
        ));
    }
    Ok(Cow::Borrowed(std::str::from_utf8(
        bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes),
    )?))
}

/// Read one XML document. Character data retains its position and whitespace.
/// CDATA and entity references are represented by their decoded text.
pub fn from_str(input: &str) -> Result<Value> {
    let doc = Document::parse(input)?;
    fn read(node: Node<'_, '_>, src: &str) -> Value {
        let start = node.range().start + 1;
        let tag = src[start..]
            .split(|c: char| c.is_whitespace() || matches!(c, '>' | '/'))
            .next()
            .unwrap();
        let mut attrs = Object::new();
        for ns in node.namespaces() {
            let parent = node
                .parent_element()
                .and_then(|n| n.lookup_namespace_uri(ns.name()));
            if parent == Some(ns.uri()) {
                continue;
            }
            let key = ns
                .name()
                .map(|p| format!("@_xmlns:{p}"))
                .unwrap_or_else(|| "@_xmlns".to_owned());
            attrs.insert(key, strval(ns.uri()));
        }
        for attr in node.attributes() {
            attrs.insert(
                format!("@_{}", &src[attr.range_qname()]),
                strval(attr.value()),
            );
        }
        let mut content = Vec::new();
        for child in node.children() {
            if child.is_element() {
                content.push(read(child, src));
            } else if child.is_text() {
                content.push(obj([("#text", strval(child.text().unwrap_or_default()))]));
            } else if child.is_comment() {
                content.push(obj([(
                    "#comment",
                    strval(child.text().unwrap_or_default()),
                )]));
            } else if let Some(pi) = child.pi() {
                content.push(obj([(
                    "#pi",
                    obj([
                        ("name", strval(pi.target)),
                        ("value", strval(pi.value.unwrap_or_default())),
                    ]),
                )]));
            }
        }
        let mut result = Object::new();
        result.insert(tag.to_owned(), Value::Array(content));
        if !attrs.is_empty() {
            result.insert(":@".into(), Value::Object(attrs));
        }
        Value::Object(result)
    }
    Ok(Value::Array(vec![read(doc.root_element(), input)]))
}

fn xml_char(c: char) -> bool {
    matches!(c,'\t'|'\n'|'\r'|'\u{20}'..='\u{d7ff}'|'\u{e000}'..='\u{fffd}'|'\u{10000}'..='\u{10ffff}')
}
fn start(c: char) -> bool {
    matches!(c,'A'..='Z'|'a'..='z'|'_'|'\u{c0}'..='\u{d6}'|'\u{d8}'..='\u{f6}'|'\u{f8}'..='\u{2ff}'|'\u{370}'..='\u{37d}'|'\u{37f}'..='\u{1fff}'|'\u{200c}'..='\u{200d}'|'\u{2070}'..='\u{218f}'|'\u{2c00}'..='\u{2fef}'|'\u{3001}'..='\u{d7ff}'|'\u{f900}'..='\u{fdcf}'|'\u{fdf0}'..='\u{fffd}'|'\u{10000}'..='\u{effff}')
}
pub(crate) fn ncname(s: &str) -> bool {
    let mut it = s.chars();
    it.next().is_some_and(start) && it.all(|c| {
        start(c)
            || matches!(c,'0'..='9'|'-'|'.'|'\u{b7}'|'\u{300}'..='\u{36f}'|'\u{203f}'..='\u{2040}')
    })
}
fn esc(s: &str, attr: bool, out: &mut String) -> Result<()> {
    let mut at = 0;
    for (i, c) in s.char_indices() {
        let encoded = match c {
            '&' => "&amp;",
            '<' => "&lt;",
            '>' => "&gt;",
            '"' if attr => "&quot;",
            '\r' => "&#13;",
            '\n' if attr => "&#10;",
            '\t' if attr => "&#9;",
            _ if !xml_char(c) => return Err("forbidden XML character".into()),
            _ => continue,
        };
        out.push_str(&s[at..i]);
        out.push_str(encoded);
        at = i + c.len_utf8();
    }
    out.push_str(&s[at..]);
    Ok(())
}
const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";
fn qname<'a>(name: &'a str, scope: &[(&'a str, &'a str)]) -> Result<(&'a str, &'a str)> {
    if let Some((prefix, local)) = name.split_once(':') {
        if ncname(prefix) && ncname(local) {
            if prefix == "xml" {
                return Ok((XML_NS, local));
            }
            if let Some((_, uri)) = scope.iter().rev().find(|(p, _)| *p == prefix) {
                return Ok((uri, local));
            }
        }
    } else if ncname(name) {
        return Ok(("", name));
    }
    Err(format!("invalid or unbound XML name {name}").into())
}
fn element<'a>(
    v: &'a Value,
    out: &mut String,
    ns: &mut Vec<(&'a str, &'a str)>,
    root: bool,
) -> Result<()> {
    let m = v.get::<Object>().ok_or("expected a node object")?;
    let mut keys = m.iter().filter(|(k, _)| k.as_str() != ":@");
    let (tag, value) = keys.next().ok_or("missing XML element name")?;
    if keys.next().is_some() {
        return Err("expected exactly one tag per ordered node".into());
    }
    if !root && m.len() == 1 {
        match tag.as_str() {
            "#text" => return esc(string(value).ok_or("expected text")?, false, out),
            "#comment" => {
                let s = string(value).ok_or("expected comment")?;
                if s.contains("--") || s.ends_with('-') || !s.chars().all(xml_char) {
                    return Err("invalid XML comment".into());
                }
                out.push_str("<!--");
                out.push_str(s);
                out.push_str("-->");
                return Ok(());
            }
            "#pi" => {
                let pi = value
                    .get::<Object>()
                    .ok_or("expected processing instruction")?;
                let key = pi.get("name").and_then(string).ok_or("missing PI name")?;
                let data = pi.get("value").and_then(string).unwrap_or("");
                if !ncname(key)
                    || key.eq_ignore_ascii_case("xml")
                    || data.contains("?>")
                    || !data.chars().all(xml_char)
                {
                    return Err("invalid XML processing instruction".into());
                }
                out.push_str("<?");
                out.push_str(key);
                if !data.is_empty() {
                    out.push(' ');
                    out.push_str(data)
                }
                out.push_str("?>");
                return Ok(());
            }
            _ => {}
        }
    }
    let children = value
        .get::<Vec<Value>>()
        .ok_or("expected ordered children")?;
    let checkpoint = ns.len();
    let mut attrs = Vec::new();
    if let Some(raw) = m.get(":@") {
        for (key, v) in raw
            .get::<Object>()
            .ok_or("expected XML attributes object")?
        {
            let name = key
                .strip_prefix("@_")
                .ok_or("attribute names must start with @_")?;
            let val = string(v).ok_or("XML attributes must have string values")?;
            if name == "xmlns" || name.starts_with("xmlns:") {
                let prefix = if name == "xmlns" {
                    ""
                } else {
                    let p = &name[6..];
                    if !ncname(p) || p == "xmlns" || val.is_empty() {
                        return Err("invalid XML namespace prefix".into());
                    }
                    p
                };
                if (prefix == "xml") != (val == XML_NS) || val == "http://www.w3.org/2000/xmlns/" {
                    return Err("reserved XML namespace".into());
                }
                ns.push((prefix, val));
            }
            attrs.push((name, val));
        }
    }
    qname(tag, ns)?;
    attrs.sort_unstable();
    let mut seen = HashSet::new();
    out.push('<');
    out.push_str(tag);
    for (key, val) in attrs {
        if key != "xmlns" && !key.starts_with("xmlns:") && !seen.insert(qname(key, ns)?) {
            return Err("duplicate expanded attribute name".into());
        }
        out.push(' ');
        out.push_str(key);
        out.push_str("=\"");
        esc(val, true, out)?;
        out.push('"');
    }
    if children.is_empty() {
        out.push_str("/>");
    } else {
        out.push('>');
        for child in children {
            element(child, out, ns, false)?;
        }
        out.push_str("</");
        out.push_str(tag);
        out.push('>');
    }
    ns.truncate(checkpoint);
    Ok(())
}
/// Emit one document, binding namespace prefixes and escaping character data.
pub fn to_string(v: &Value) -> Result<String> {
    let roots = v.get::<Vec<Value>>().ok_or("expected a document array")?;
    if roots.len() != 1 {
        return Err("an XML document needs one root".into());
    }
    let mut out = String::new();
    element(&roots[0], &mut out, &mut Vec::new(), true)?;
    Ok(out)
}
