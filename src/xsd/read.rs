//! Offline schema loading. QNames are expanded before any references are resolved.
use crate::{Result, xml};
use roxmltree::Node;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

pub(super) const XS: &str = "http://www.w3.org/2001/XMLSchema";
pub(super) const XML: &str = "http://www.w3.org/XML/1998/namespace";
pub(super) const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";
const VC: &str = "http://www.w3.org/2007/XMLSchema-versioning";

fn name_at(node: Node<'_, '_>, word: &str, unqualified: &str) -> Result<String> {
    let (uri, local) = match word.split_once(':') {
        Some(("xml", name)) => (XML, name),
        Some((p, name)) => (
            node.lookup_namespace_uri(Some(p))
                .ok_or_else(|| format!("unknown prefix {p}"))?,
            name,
        ),
        None => (node.lookup_namespace_uri(None).unwrap_or(unqualified), word),
    };
    Ok(expanded(uri, local))
}

// XSD 1.1 conditional inclusion happens before components are registered.
fn included(node: Node<'_, '_>) -> Result<bool> {
    for a in node.attributes().filter(|a| a.namespace() == Some(VC)) {
        let k = a.name();
        let value = a.value().trim();
        match k {
            "minVersion" | "maxVersion" => {
                let bound =
                    nimloth_xdm::Decimal::parse(value).map_err(|_| "expected a decimal version")?;
                let supported = nimloth_xdm::Decimal::from_parts(11, 1);
                if (k == "minVersion" && supported < bound)
                    || (k == "maxVersion" && supported >= bound)
                {
                    return Ok(false);
                }
            }
            "typeAvailable" | "typeUnavailable" | "facetAvailable" | "facetUnavailable" => {
                let mut all = true;
                for name in value.split_whitespace() {
                    let key = name_at(node, name, "")?;
                    let (ns, local) = split(&key);
                    all &= ns == XS
                        && if k.starts_with("type") {
                            nimloth_xdm::SchemaType::builtin(local).is_some()
                        } else {
                            matches!(
                                local,
                                "minInclusive"
                                    | "minExclusive"
                                    | "maxInclusive"
                                    | "maxExclusive"
                                    | "length"
                                    | "minLength"
                                    | "maxLength"
                                    | "pattern"
                                    | "enumeration"
                                    | "whiteSpace"
                                    | "totalDigits"
                                    | "fractionDigits"
                                    | "assertion"
                                    | "explicitTimezone"
                            )
                        }
                }
                if all != k.ends_with("Available") {
                    return Ok(false);
                }
            }
            _ => {}
        }
    }
    Ok(true)
}
pub(super) fn expanded(ns: &str, name: &str) -> String {
    if ns.is_empty() {
        name.to_owned()
    } else {
        format!("{{{ns}}}{name}")
    }
}
pub(super) fn split(q: &str) -> (&str, &str) {
    q.strip_prefix('{')
        .and_then(|s| s.split_once('}'))
        .unwrap_or(("", q))
}

/// An explicit, offline mapping of schema locations or namespace URIs to files.
/// Relative includes are resolved against the importing file.
#[derive(Default, Debug, Clone)]
pub struct Catalog {
    pub(crate) files: HashMap<String, PathBuf>,
}
impl Catalog {
    /// Create an empty catalog. Relative includes still resolve locally.
    pub fn new() -> Self {
        Self::default()
    }
    /// Load a JSON map of schema locations or namespace URIs to local paths.
    /// Relative paths are resolved next to the catalog itself.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let crate::Value::Object(entries) = crate::parse(&fs::read_to_string(path)?)? else {
            return Err("catalog must be a JSON object".into());
        };
        let parent = path.parent().unwrap_or(Path::new("."));
        let mut catalog = Self::new();
        for (key, value) in entries {
            let crate::Value::String(file) = value else {
                return Err("catalog values must be paths".into());
            };
            catalog.insert(key, parent.join(file));
        }
        Ok(catalog)
    }
    /// Map a schema location or namespace URI to a local file.
    pub fn insert(&mut self, key: impl Into<String>, file: impl Into<PathBuf>) {
        self.files.insert(key.into(), file.into());
    }
    fn resolve(&self, origin: Option<&Path>, location: &str, ns: &str) -> Result<PathBuf> {
        if let Some(file) = self.files.get(location).or_else(|| self.files.get(ns)) {
            return Ok(file.clone());
        }
        if !location.is_empty()
            && !location.contains("://")
            && let Some(parent) = origin.and_then(Path::parent)
        {
            return Ok(parent.join(location));
        }
        Err(format!("supply catalog entry for {location} (namespace {ns})").into())
    }
}
pub(super) type Id = usize;
#[derive(Debug, Default)]
pub(super) struct Decl {
    pub tag: String,
    pub name: String,
    pub a: HashMap<String, String>,
    pub kids: Vec<Id>,
}
impl Decl {
    pub fn attr(&self, k: &str) -> &str {
        self.a.get(k).map(String::as_str).unwrap_or("")
    }
    pub fn yes(&self, k: &str) -> bool {
        matches!(self.attr(k).trim(), "true" | "1")
    }
}
#[derive(Default)]
pub(super) struct Library {
    pub nodes: Vec<Decl>,
    pub defs: BTreeMap<String, BTreeMap<String, Id>>,
    pub target: String,
    pub title: String,
    pub prefixes: BTreeMap<String, String>,
    pub files: HashSet<(PathBuf, String)>,
    pub notes: Vec<String>,
}
fn symbol(tag: &str) -> &str {
    match tag {
        "simpleType" | "complexType" => "type",
        _ => tag,
    }
}
struct Context<'a> {
    ns: &'a str,
    elem: bool,
    attr: bool,
    chameleon: bool,
    defaults: Option<String>,
    open: Option<bool>,
}
impl Library {
    pub fn lookup(&self, kind: &str, name: &str) -> Result<Id> {
        self.defs
            .get(kind)
            .and_then(|m| m.get(name))
            .copied()
            .ok_or_else(|| format!("unknown {kind} {name}").into())
    }
    pub fn kid(&self, id: Id, tag: &str) -> Option<Id> {
        self.nodes[id]
            .kids
            .iter()
            .find(|k| self.nodes[**k].tag == tag)
            .copied()
    }
    pub fn read(text: &str, path: Option<&Path>, catalog: &Catalog) -> Result<Self> {
        let mut lib = Self::default();
        lib.prefixes.insert(XML.into(), "xml".into());
        lib.load(text, path, catalog, None)?;
        Ok(lib)
    }
    fn prefix(&mut self, ns: &str, preferred: &str) {
        if ns.is_empty() || ns == XS || self.prefixes.contains_key(ns) {
            return;
        }
        let p = if preferred.is_empty() || self.prefixes.values().any(|x| x == preferred) {
            let mut i = self.prefixes.len();
            while self.prefixes.values().any(|p| p == &format!("ns{i}")) {
                i += 1
            }
            format!("ns{i}")
        } else {
            preferred.to_string()
        };
        self.prefixes.insert(ns.to_string(), p);
    }
    fn load(
        &mut self,
        text: &str,
        path: Option<&Path>,
        catalog: &Catalog,
        via: Option<(&str, &str)>,
    ) -> Result<()> {
        let doc = roxmltree::Document::parse(text)?;
        let root = doc.root_element();
        if !root.has_tag_name((XS, "schema")) {
            return Err("expected xs:schema".into());
        }
        if !included(root)? {
            return Ok(());
        }
        let own = root.attribute("targetNamespace");
        let inherited = via.is_some_and(|(t, _)| t != "import") && own.is_none();
        let ns = if inherited {
            via.unwrap().1
        } else {
            own.unwrap_or("")
        };
        if let Some((_, expected)) = via {
            if ns != expected {
                return Err(format!("schema namespace {ns:?} does not match {expected:?}").into());
            }
        } else {
            self.target = ns.into();
            self.title = root.attribute("version").unwrap_or("XML Schema").into();
        }
        if let Some(file) = path
            && !self.files.insert((fs::canonicalize(file)?, ns.into()))
        {
            return Ok(());
        }
        for binding in root.namespaces() {
            if let Some(p) = binding.name() {
                self.prefix(binding.uri(), p)
            }
        }
        self.prefix(ns, "");
        let ctx = Context {
            ns,
            elem: root.attribute("elementFormDefault") == Some("qualified"),
            attr: root.attribute("attributeFormDefault") == Some("qualified"),
            chameleon: inherited,
            defaults: root
                .attribute("defaultAttributes")
                .map(|v| name_at(root, v.trim(), if inherited { ns } else { "" }))
                .transpose()?,
            open: root
                .children()
                .find(|n| n.has_tag_name((XS, "defaultOpenContent")))
                .map(|n| matches!(n.attribute("appliesToEmpty"), Some("true" | "1"))),
        };
        for e in root.children().filter(Node::is_element) {
            if e.tag_name().namespace() != Some(XS) || !included(e)? {
                continue;
            }
            let tag = e.tag_name().name();
            match tag {
                "import" | "include" | "redefine" | "override" => {
                    let target = if tag == "import" {
                        e.attribute("namespace").unwrap_or("")
                    } else {
                        ns
                    };
                    let loc = e.attribute("schemaLocation").unwrap_or("");
                    // The assembled grammar has already checked references. An unused
                    // import hint need not resolve, and xsi attributes are built in.
                    if target == XSI {
                        continue;
                    }
                    let p = match catalog.resolve(path, loc, target) {
                        Ok(file) if file.is_file() => file,
                        _ if matches!(tag, "include" | "import")
                            || !e
                                .children()
                                .any(|n| n.is_element() && n.attribute("name").is_some()) =>
                        {
                            self.notes.push(format!("unresolved location hint: {loc}"));
                            continue;
                        }
                        _ => return Err(format!("missing schema for {tag}: {loc}").into()),
                    };
                    if !self.files.contains(&(fs::canonicalize(&p)?, target.into())) {
                        let data = fs::read(&p)?;
                        self.load(&xml::decode(&data)?, Some(&p), catalog, Some((tag, target)))
                            .map_err(|err| format!("{}: {err}", p.display()))?;
                    }
                    if matches!(tag, "redefine" | "override") {
                        for def in e
                            .children()
                            .filter(Node::is_element)
                            .filter(|c| c.attribute("name").is_some())
                        {
                            if !included(def)? {
                                continue;
                            }
                            if tag == "override" {
                                let space = symbol(def.tag_name().name());
                                let key = expanded(ns, def.attribute("name").unwrap_or_default());
                                if self
                                    .defs
                                    .get_mut(space)
                                    .and_then(|m| m.remove(&key))
                                    .is_none()
                                {
                                    continue;
                                }
                            }
                            self.register(def, &ctx, tag == "redefine")?;
                        }
                    }
                }
                "annotation" | "defaultOpenContent" => {}
                "element" | "attribute" | "simpleType" | "complexType" | "group"
                | "attributeGroup" => self.register(e, &ctx, false)?,
                _ => self
                    .notes
                    .push(format!("unprojected schema declaration {tag}")),
            }
        }
        Ok(())
    }
    fn register(&mut self, node: Node<'_, '_>, ctx: &Context<'_>, redefine: bool) -> Result<()> {
        let first = self.nodes.len();
        let id = self.capture(node, ctx, true)?;
        let d = &self.nodes[id];
        let ns = symbol(&d.tag);
        let key = d.name.clone();
        if key.is_empty() {
            return Err(format!("global {ns} without name").into());
        }
        let table = self.defs.entry(ns.into()).or_default();
        if redefine {
            let old = table
                .remove(&key)
                .ok_or_else(|| format!("missing redefinition target {key}"))?;
            let prior = format!("{key}#previous{old}");
            table.insert(prior.clone(), old);
            let tag = d.tag.clone();
            for sub in &mut self.nodes[first..] {
                let attr = if matches!(sub.tag.as_str(), "extension" | "restriction") {
                    "base"
                } else if sub.tag == tag {
                    "ref"
                } else {
                    continue;
                };
                if sub.attr(attr) == key {
                    sub.a.insert(attr.into(), prior.clone());
                }
            }
        }
        if table.insert(key.clone(), id).is_some() {
            return Err(format!("duplicate declaration {key}").into());
        }
        Ok(())
    }
    fn capture(&mut self, e: Node<'_, '_>, ctx: &Context<'_>, global: bool) -> Result<Id> {
        let tag = e.tag_name().name();
        let qualified = global
            || match e.attribute("form") {
                Some(mode) => mode == "qualified",
                None => {
                    if tag == "attribute" {
                        ctx.attr
                    } else {
                        ctx.elem
                    }
                }
            };
        let mut d = Decl {
            tag: tag.into(),
            ..Default::default()
        };
        if let Some(name) = e.attribute("name") {
            let namespace =
                e.attribute("targetNamespace")
                    .unwrap_or(if qualified { ctx.ns } else { "" });
            self.prefix(namespace, "");
            d.name = expanded(namespace, name.trim())
        }
        if tag == "complexType" {
            if let Some(defaults) = &ctx.defaults
                && !matches!(e.attribute("defaultAttributesApply"), Some("false" | "0"))
            {
                d.a.insert("defaultAttributes".into(), defaults.clone());
            }
            if let Some(empty) = ctx.open {
                d.a.insert("defaultOpenContent".into(), empty.to_string());
            }
        }
        for a in e.attributes().filter(|a| a.namespace().is_none()) {
            let val = if matches!(
                a.name(),
                "type" | "ref" | "base" | "itemType" | "memberTypes" | "substitutionGroup"
            ) {
                let mut qnames = vec![];
                for word in a.value().split_whitespace() {
                    qnames.push(name_at(e, word, if ctx.chameleon { ctx.ns } else { "" })?);
                }
                qnames.join(" ")
            } else {
                a.value().into()
            };
            d.a.insert(a.name().into(), val);
        }
        for c in e.children().filter(Node::is_element) {
            if c.tag_name().namespace() == Some(XS)
                && c.tag_name().name() != "annotation"
                && included(c)?
            {
                d.kids.push(self.capture(c, ctx, false)?);
            }
        }
        let id = self.nodes.len();
        self.nodes.push(d);
        Ok(id)
    }
}
