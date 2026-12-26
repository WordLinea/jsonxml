//! Ordered XML trees. Children reside in arrays, attributes under :@.
use crate::{Object, Result, Value, json, obj, string, strval};
use roxmltree::Node;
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
    Ok(Document::parse(input)?.to_value())
}

/// A parsed XML tree. The usual path borrows the input. Use [Self::to_json]
/// for conversion or [Self::to_value] to edit the ordered tree.
pub struct Document<'input>(Tree<'input>);

enum Tree<'input> {
    Borrowed(roxmltree::Document<'input>),
    Resolved(nimloth_xdm::Node),
}

impl<'input> Document<'input> {
    /// Parse one XML document.
    pub fn parse(input: &'input str) -> Result<Self> {
        use roxmltree::Error::{UnexpectedXmlUri, UnexpectedXmlnsUri, UnknownNamespace};
        let parsed = roxmltree::Document::parse(input);
        // roxmltree 0.20 loses p:xmlns by treating it as a default namespace,
        // and misses the implicit xml binding on element names. Only ask the
        // XSD engine's XML parser about these cases and ambiguous declarations.
        // Other errors, including DTD rejection, stay on the original path.
        let check = match &parsed {
            Ok(doc) => needs_markup_check(doc),
            Err(UnknownNamespace(prefix, _)) => prefix == "xml",
            Err(UnexpectedXmlUri(_) | UnexpectedXmlnsUri(_)) => input.contains(":xmlns"),
            Err(_) => false,
        };
        if !check {
            return Ok(Self(Tree::Borrowed(parsed?)));
        }
        let checked = nimloth_xml::parse_str(input, &Default::default())?;
        if let Ok(doc) = parsed
            && !checked
                .root()
                .axis(nimloth_xdm::node::Axis::Descendant)
                .any(|n| {
                    n.attributes()
                        .any(|a| a.name().is_some_and(|q| q.local_name() == "xmlns"))
                })
        {
            return Ok(Self(Tree::Borrowed(doc)));
        }
        let root = checked
            .root()
            .children()
            .find(|n| n.kind() == nimloth_xdm::NodeKind::Element)
            .ok_or("missing XML element")?;
        Ok(Self(Tree::Resolved(root)))
    }

    /// Build the same editable tree as [from_str].
    pub fn to_value(&self) -> Value {
        Value::Array(vec![match &self.0 {
            Tree::Borrowed(doc) => read(doc.root_element()),
            Tree::Resolved(root) => read_resolved(root.clone()),
        }])
    }

    /// Write compact ordered JSON, normally directly from the borrowed tree.
    pub fn to_json(&self) -> Result<String> {
        let Tree::Borrowed(doc) = &self.0 else {
            return json::stringify(&self.to_value());
        };
        // Account for the JSON wrappers around short nodes as well as the text.
        let input = doc.input_text().len();
        let overhead = doc.descendants().len() * 12; // {"#text":""}
        let mut out = String::with_capacity(input + overhead.min(input));
        out.push('[');
        write_element(&mut out, doc.root_element(), &mut Vec::new())?;
        out.push(']');
        Ok(out)
    }
}

// Allow the XML parser to distinguish invalid markup from valid XML 1.1
// prefix undeclarations or a declaration with a newline after "<?xml".
fn needs_markup_check(doc: &roxmltree::Document<'_>) -> bool {
    let input = doc.input_text();
    if input.strip_prefix("<?xml ").unwrap_or(input).contains("<?") {
        for node in doc.descendants().filter(Node::is_pi) {
            let pi = node.pi().unwrap();
            let rest = &input[node.range()][2 + pi.target.len()..];
            if !valid_pi_target(pi.target)
                || (pi.value.is_some() && !rest.starts_with([' ', '\t', '\r', '\n']))
            {
                return true;
            }
        }
    }
    if !input.contains("xmlns") {
        return false;
    }
    // Explicit xml bindings do not appear in roxmltree's namespace iterator.
    if input.contains(":xmlns") || input.matches("xmlns:xml").nth(1).is_some() {
        return true;
    }
    for node in doc.descendants().filter(Node::is_element) {
        if !may_declare_namespaces(node) {
            continue;
        }
        let mut default = false;
        for ns in node.namespaces() {
            match ns.name() {
                None if default => return true,
                None => default = true,
                Some(_) if ns.uri().is_empty() => return true,
                _ => {}
            }
        }
    }
    false
}

fn valid_pi_target(name: &str) -> bool {
    !name.eq_ignore_ascii_case("xml") && ncname(name)
}

fn tag<'a>(node: Node<'a, '_>) -> &'a str {
    let name = node.tag_name();
    if name.namespace().is_none() {
        return name.name();
    }
    // The expanded name omits the original namespace prefix.
    let src = node.document().input_text();
    source_name(&src[node.range().start + 1..])
}

// Only XML whitespace separates names. Other Unicode spaces can be name characters.
fn source_name(source: &str) -> &str {
    source
        .split([' ', '\t', '\r', '\n', '=', '>', '/'])
        .next()
        .unwrap()
}

type Attribute<'a> = (Cow<'a, str>, &'a str);

// roxmltree exposes all in-scope bindings. Only a start tag containing
// "xmlns" can change them. A quoted '>' is legal in an attribute value.
fn may_declare_namespaces(node: Node<'_, '_>) -> bool {
    if node.namespaces().len() == 0 {
        return false;
    }
    let range = node.range();
    let end = node.first_child().map_or(range.end, |c| c.range().start);
    node.document().input_text()[range.start..end].contains("xmlns")
}

fn plain_attributes<'a>(node: Node<'a, '_>) -> impl ExactSizeIterator<Item = Attribute<'a>> {
    let src = node.document().input_text();
    node.attributes().map(move |attr| {
        // range_qname() stores a capped u16 length. Recover prefixed names
        // from the full attribute range, which also preserves namespace aliases.
        let key = if attr.namespace().is_some() {
            source_name(&src[attr.range()])
        } else {
            attr.name()
        };
        (Cow::Borrowed(key), attr.value())
    })
}

fn attributes<'a>(node: Node<'a, '_>) -> impl Iterator<Item = Attribute<'a>> {
    let namespaces = may_declare_namespaces(node)
        .then(|| node.namespaces())
        .into_iter()
        .flatten()
        .filter_map(move |ns| {
            let parent = node
                .parent_element()
                .and_then(|n| n.lookup_namespace_uri(ns.name()));
            if parent == Some(ns.uri()) {
                return None;
            }
            let name = match ns.name() {
                Some(p) => Cow::Owned(format!("xmlns:{p}")),
                None => Cow::Borrowed("xmlns"),
            };
            Some((name, ns.uri()))
        });
    namespaces.chain(plain_attributes(node))
}

fn instruction(target: &str, value: &str) -> Value {
    obj([(
        "#pi",
        obj([("name", strval(target)), ("value", strval(value))]),
    )])
}

fn read_resolved(node: nimloth_xdm::Node) -> Value {
    use nimloth_xdm::NodeKind;
    match node.kind() {
        NodeKind::Text => return obj([("#text", strval(node.string_value()))]),
        NodeKind::Comment => return obj([("#comment", strval(node.string_value()))]),
        NodeKind::ProcessingInstruction => {
            return instruction(node.name().unwrap().local_name(), &node.string_value());
        }
        NodeKind::Element => {}
        _ => unreachable!("only elements and their children are visited"),
    }
    let mut attrs: Object = node
        .attributes()
        .map(|attr| {
            (
                format!("@_{}", attr.name().unwrap().lexical()),
                strval(attr.string_value()),
            )
        })
        .collect();
    for (prefix, uri) in node.namespace_declarations() {
        let key = prefix.map_or_else(|| "@_xmlns".into(), |p| format!("@_xmlns:{p}"));
        attrs.insert(key, strval(uri));
    }
    ordered(
        node.name().unwrap().lexical(),
        attrs,
        node.children().map(read_resolved),
    )
}

fn read(node: Node<'_, '_>) -> Value {
    if let Some(pi) = node.pi() {
        return instruction(pi.target, pi.value.unwrap_or_default());
    }
    if !node.is_element() {
        let key = if node.is_comment() {
            "#comment"
        } else {
            "#text"
        };
        return obj([(key, strval(node.text().unwrap_or_default()))]);
    }
    let attrs: Object = attributes(node)
        .map(|(key, value)| (format!("@_{key}"), strval(value)))
        .collect();
    ordered(tag(node).into(), attrs, node.children().map(read))
}

fn ordered(name: String, attrs: Object, children: impl Iterator<Item = Value>) -> Value {
    let mut result = Object::new();
    result.insert(name, Value::Array(children.collect()));
    if !attrs.is_empty() {
        result.insert(":@".into(), Value::Object(attrs));
    }
    Value::Object(result)
}

fn write_element<'a>(
    out: &mut String,
    node: Node<'a, '_>,
    attrs: &mut Vec<Attribute<'a>>,
) -> Result<()> {
    out.push('{');
    // XML names need no JSON escaping. The attribute key sorts before every tag.
    if node.namespaces().len() == 0 && node.attributes().len() <= 1 {
        write_attributes(out, plain_attributes(node))?;
    } else {
        attrs.extend(attributes(node));
        attrs.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        write_attributes(out, attrs.drain(..))?;
    }
    out.push('"');
    out.push_str(tag(node));
    out.push_str("\":[");
    for (i, child) in node.children().enumerate() {
        if i > 0 {
            out.push(',');
        }
        if child.is_element() {
            write_element(out, child, attrs)?;
        } else if let Some(pi) = child.pi() {
            out.push_str("{\"#pi\":{\"name\":");
            json::write_string(out, pi.target)?;
            out.push_str(",\"value\":");
            json::write_string(out, pi.value.unwrap_or_default())?;
            out.push_str("}}");
        } else {
            out.push_str(if child.is_text() {
                "{\"#text\":"
            } else {
                "{\"#comment\":"
            });
            json::write_string(out, child.text().unwrap_or_default())?;
            out.push('}');
        }
    }
    out.push_str("]}");
    Ok(())
}

#[inline]
fn write_attributes<'a>(
    out: &mut String,
    entries: impl ExactSizeIterator<Item = Attribute<'a>>,
) -> Result<()> {
    if entries.len() == 0 {
        return Ok(());
    }
    out.push_str("\":@\":{");
    for (i, (key, value)) in entries.enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("\"@_");
        out.push_str(&key);
        out.push_str("\":");
        json::write_string(out, value)?;
    }
    out.push_str("},");
    Ok(())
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
                let data = match pi.get("value") {
                    Some(value) => string(value).ok_or("expected processing instruction text")?,
                    None => "",
                };
                if !valid_pi_target(key) || data.contains("?>") || !data.chars().all(xml_char) {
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
