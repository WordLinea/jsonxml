//! Component linking, inheritance, model groups and substitutions.
mod emit;
mod read;
mod simple;
use crate::{Result, xml};
pub use read::Catalog;
use read::{Id, Library, XS, split};
use simple::Scalar;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::Path,
    sync::Arc,
};

#[derive(Clone, Default)]
struct Attr {
    value: Arc<Scalar>,
    required: bool,
    fixed: Option<String>,
}
#[derive(Clone, Default)]
struct Model {
    attrs: BTreeMap<String, Attr>,
    any_attr: bool,
    open: bool,
    scalar: Option<Arc<Scalar>>,
    mixed: bool,
    group: Option<Particle>,
}
#[derive(Clone, Debug)]
struct Element {
    name: String,
    model: Id,
    alternatives: Vec<Id>,
    nillable: bool,
}
#[derive(Clone, Debug)]
struct Particle {
    min: usize,
    max: Option<usize>,
    term: Arc<Term>,
}
#[derive(Debug)]
enum Term {
    Element(Element),
    Any,
    Sequence(Vec<Particle>),
    Choice(Vec<Particle>),
    All(Vec<Particle>),
}
impl Particle {
    fn once(term: Term) -> Self {
        Self {
            min: 1,
            max: Some(1),
            term: Arc::new(term),
        }
    }
    fn extend(base: Option<Self>, tail: Option<Self>) -> Option<Self> {
        match (base, tail) {
            (Some(a), Some(b)) => Some(Self::once(Term::Sequence(vec![a, b]))),
            (a, b) => a.or(b),
        }
    }
}
/// Counts use the entry namespace for global declarations.
#[derive(Debug, Clone, Copy)]
pub struct Stats {
    /// Number of schema documents read, including the entry document.
    pub files: usize,
    /// Number of named types in the entry namespace.
    pub named_types: usize,
    /// Number of global elements in the entry namespace.
    pub roots: usize,
    /// Number of distinct linked models used to generate the projection.
    pub linked_models: usize,
}

/// XML vocabulary and structural rules projected to the ordered JSON representation.
pub struct Projection {
    models: Vec<Model>,
    globals: BTreeMap<String, Element>,
    target: String,
    title: String,
    prefixes: BTreeMap<String, String>,
    stats: Stats,
    notes: Vec<String>,
}
impl Projection {
    pub(crate) fn compile(source: &str) -> Result<Self> {
        Self::make(Library::read(source, None, &Catalog::new())?)
    }
    pub(crate) fn from_path(path: impl AsRef<Path>, catalog: &Catalog) -> Result<Self> {
        let p = path.as_ref();
        let data = fs::read(p)?;
        Self::make(Library::read(&xml::decode(&data)?, Some(p), catalog)?)
    }
    /// Summarize the input documents and linked vocabulary.
    pub fn stats(&self) -> Stats {
        self.stats
    }
    /// Constraints enforced at XML validation rather than by the projected shape.
    pub fn diagnostics(&self) -> &[String] {
        &self.notes
    }
    /// Return the entry schema's namespace, or the empty string if absent.
    pub fn target_namespace(&self) -> &str {
        &self.target
    }
    /// List local names of global elements in the entry namespace.
    pub fn roots(&self) -> impl Iterator<Item = &str> {
        self.globals
            .keys()
            .filter(|k| split(k).0 == self.target)
            .map(|k| split(k).1)
    }
    fn make(lib: Library) -> Result<Self> {
        let mut c = Linker::new(&lib);
        let mut globals = BTreeMap::new();
        if let Some(defs) = lib.defs.get("element") {
            for (key, id) in defs {
                let elem = c.element(*id)?;
                globals.insert(key.clone(), elem);
            }
        }
        let mut models = vec![];
        while models.len() < c.keys.len() {
            let key = c.keys[models.len()].clone();
            let model = c.model(&key)?;
            models.push(model);
        }
        let mut notes = c.notes;
        notes.extend(lib.notes.iter().cloned());
        notes.sort();
        notes.dedup();
        let in_target = |k: &&String| split(k).0 == lib.target && !k.contains("#previous");
        let stats = Stats {
            files: lib.files.len().max(1),
            linked_models: models.len(),
            roots: globals.keys().filter(in_target).count(),
            named_types: lib
                .defs
                .get("type")
                .map_or(0, |defs| defs.keys().filter(in_target).count()),
        };
        Ok(Self {
            models,
            globals,
            stats,
            notes,
            target: lib.target,
            title: lib.title,
            prefixes: lib.prefixes,
        })
    }
    fn wire(&self, q: &str, attr: bool) -> String {
        let (ns, k) = split(q);
        if ns.is_empty() || (!attr && ns == self.target) {
            k.into()
        } else {
            format!("{}:{k}", self.prefixes[ns])
        }
    }
}
#[derive(Debug, Clone, Hash, PartialEq, Eq)]
enum Key {
    Builtin(String),
    Custom(Id),
}
struct Linker<'a> {
    lib: &'a Library,
    keys: Vec<Key>,
    slots: HashMap<Key, usize>,
    cache: HashMap<Key, Model>,
    building: HashSet<Key>,
    active: HashSet<Id>,
    notes: Vec<String>,
    substitutes: HashMap<String, Vec<Id>>,
    scalars: HashMap<Key, Arc<Scalar>>,
}
impl<'a> Linker<'a> {
    fn new(lib: &'a Library) -> Self {
        let mut substitutes: HashMap<String, Vec<Id>> = HashMap::new();
        for &id in lib.defs.get("element").into_iter().flat_map(|v| v.values()) {
            for parent in lib.nodes[id].attr("substitutionGroup").split_whitespace() {
                substitutes.entry(parent.into()).or_default().push(id);
            }
        }
        Self {
            lib,
            slots: HashMap::new(),
            keys: vec![],
            cache: HashMap::new(),
            building: HashSet::new(),
            active: HashSet::new(),
            notes: vec![],
            substitutes,
            scalars: HashMap::new(),
        }
    }
    fn key(&self, q: &str) -> Result<Key> {
        let (ns, n) = split(q);
        if ns == XS {
            return Ok(Key::Builtin(n.into()));
        }
        Ok(Key::Custom(self.lib.lookup("type", q)?))
    }
    fn declared(&self, id: Id, fallback: &str) -> Result<Key> {
        let d = &self.lib.nodes[id];
        if let Some(t) = d.a.get("type") {
            return self.key(t);
        }
        if let Some(child) = self
            .lib
            .kid(id, "complexType")
            .or_else(|| self.lib.kid(id, "simpleType"))
        {
            return Ok(Key::Custom(child));
        }
        Ok(Key::Builtin(fallback.into()))
    }
    fn slot(&mut self, key: Key) -> Id {
        *self.slots.entry(key.clone()).or_insert_with(|| {
            let id = self.keys.len();
            self.keys.push(key);
            id
        })
    }
    fn element(&mut self, id: Id) -> Result<Element> {
        let d = &self.lib.nodes[id];
        if !self.active.insert(id) {
            return Err(format!("circular element reference {}", d.name).into());
        }
        let key = if let Some(parent) = d.a.get("substitutionGroup").filter(|_| {
            !d.a.contains_key("type")
                && self.lib.kid(id, "complexType").is_none()
                && self.lib.kid(id, "simpleType").is_none()
        }) {
            let parent = parent
                .split_whitespace()
                .next()
                .ok_or("missing substitution group head")?;
            let target = self.lib.lookup("element", parent)?;
            let e = self.element(target)?;
            self.keys[e.model].clone()
        } else {
            self.declared(id, "anyType")?
        };
        let model = self.slot(key);
        let mut alternatives = Vec::new();
        self.active.remove(&id);
        for &k in &d.kids {
            let tag = &self.lib.nodes[k].tag;
            if tag == "alternative" {
                alternatives.push(self.slot(self.declared(k, "anyType")?));
                self.notes
                    .push("conditional type selection is enforced on XML".into());
            }
            if matches!(tag.as_str(), "unique" | "key" | "keyref") {
                self.notes.push(format!("identity constraint {tag}"));
            }
        }
        Ok(Element {
            name: d.name.clone(),
            model,
            alternatives,
            nillable: d.yes("nillable"),
        })
    }
    fn model(&mut self, key: &Key) -> Result<Model> {
        if let Some(m) = self.cache.get(key) {
            return Ok(m.clone());
        }
        if !self.building.insert(key.clone()) {
            return Err(format!("circular type derivation {key:?}").into());
        }
        let m = match key {
            Key::Builtin(t) if t == "anyType" => Model {
                mixed: true,
                any_attr: true,
                group: Some(Particle {
                    min: 0,
                    max: None,
                    term: Arc::new(Term::Any),
                }),
                ..Model::default()
            },
            Key::Custom(id) if self.lib.nodes[*id].tag == "complexType" => self.complex(*id)?,
            _ => Model {
                scalar: Some(self.scalar(key)?),
                ..Model::default()
            },
        };
        self.building.remove(key);
        self.cache.insert(key.clone(), m.clone());
        Ok(m)
    }
    fn complex(&mut self, id: Id) -> Result<Model> {
        let lib = self.lib;
        let d = &lib.nodes[id];
        let simple = lib.kid(id, "simpleContent");
        let outer = lib.kid(id, "complexContent").or(simple);
        let mut m = Model::default();
        let mut body = id;
        if let Some(outer) = outer {
            body = lib
                .kid(outer, "extension")
                .or_else(|| lib.kid(outer, "restriction"))
                .ok_or("missing derivation")?;
            let child = &lib.nodes[body];
            let key = self.key(child.attr("base"))?;
            m = self.model(&key)?;
            if child.tag == "restriction" {
                m.group = None;
                if simple.is_some() {
                    m.scalar = Some(self.restrict(body, m.scalar.clone().unwrap_or_default())?)
                } else {
                    m.scalar = None;
                }
            }
            if lib.nodes[outer].a.contains_key("mixed") {
                m.mixed = lib.nodes[outer].yes("mixed")
            }
        }
        if d.a.contains_key("mixed") {
            m.mixed = d.yes("mixed")
        }
        for &k in &lib.nodes[body].kids {
            match lib.nodes[k].tag.as_str() {
                "group" | "all" | "choice" | "sequence" => {
                    m.group = Particle::extend(m.group, Some(self.particle(k)?))
                }
                "assert" => self.notes.push("XPath assertion is enforced on XML".into()),
                "openContent" => m.open = lib.nodes[k].attr("mode") != "none",
                _ => {}
            }
        }
        if self.lib.kid(body, "openContent").is_none() && d.a.contains_key("defaultOpenContent") {
            m.open |= d.yes("defaultOpenContent") || m.group.is_some() || m.mixed;
        }
        if let Some(name) = d.a.get("defaultAttributes") {
            self.attributes(lib.lookup("attributeGroup", name)?, &mut m)?;
        }
        self.attributes(body, &mut m)?;
        Ok(m)
    }
    fn attributes(&mut self, id: Id, m: &mut Model) -> Result<()> {
        let lib = self.lib;
        if !self.active.insert(id) {
            // XSD 1.1 combines the uses of mutually referring attribute groups.
            return Ok(());
        }
        for &k in &lib.nodes[id].kids {
            let d = &lib.nodes[k];
            match d.tag.as_str() {
                "attribute" => {
                    let idx = if let Some(r) = d.a.get("ref") {
                        if split(r).0 == read::XSI {
                            continue;
                        }
                        lib.lookup("attribute", r)?
                    } else {
                        k
                    };
                    let def = &lib.nodes[idx];
                    if d.attr("use") == "prohibited" {
                        m.attrs.remove(&def.name);
                        continue;
                    }
                    let value = self.scalar(&self.declared(idx, "string")?)?;
                    let fixed = d.a.get("fixed").or_else(|| def.a.get("fixed")).cloned();
                    m.attrs.insert(
                        def.name.clone(),
                        Attr {
                            value,
                            fixed,
                            required: d.attr("use") == "required",
                        },
                    );
                }
                "attributeGroup" => {
                    self.attributes(lib.lookup("attributeGroup", d.attr("ref"))?, m)?
                }
                "anyAttribute" => m.any_attr = true,
                _ => {}
            }
        }
        self.active.remove(&id);
        Ok(())
    }
    fn substitutes(
        &mut self,
        id: Id,
        into: &mut Vec<Particle>,
        path: &mut HashSet<Id>,
    ) -> Result<()> {
        let el = self.element(id)?;
        if !path.insert(id) {
            return Err("circular substitution group".into());
        }
        let kids = self.substitutes.get(&el.name).cloned().unwrap_or_default();
        into.push(Particle::once(Term::Element(el)));
        for k in kids {
            self.substitutes(k, into, path)?
        }
        path.remove(&id);
        Ok(())
    }
    fn particle(&mut self, id: Id) -> Result<Particle> {
        let lib = self.lib;
        let d = &lib.nodes[id];
        let min = d.a.get("minOccurs").map_or(Ok(1), |v| v.parse::<usize>())?;
        let max = match d.attr("maxOccurs") {
            "" => Some(1),
            "unbounded" => None,
            v => Some(v.parse()?),
        };
        if max.is_some_and(|n| n < min) {
            return Err("invalid occurrence range".into());
        }
        let term = match d.tag.as_str() {
            "any" => Term::Any,
            "element" => {
                if let Some(q) = d.a.get("ref") {
                    let idx = lib.lookup("element", q)?;
                    if self.substitutes.contains_key(q) {
                        let mut parts = vec![];
                        self.substitutes(idx, &mut parts, &mut HashSet::new())?;
                        Term::Choice(parts)
                    } else {
                        Term::Element(self.element(idx)?)
                    }
                } else {
                    Term::Element(self.element(id)?)
                }
            }
            "group" => {
                let idx = lib.lookup("group", d.attr("ref"))?;
                if !self.active.insert(idx) {
                    return Err("circular model group".into());
                }
                let child = *lib.nodes[idx].kids.first().ok_or("empty model group")?;
                let p = self.particle(child)?;
                self.active.remove(&idx);
                Term::Sequence(vec![p])
            }
            "sequence" | "all" | "choice" => {
                let parts = d
                    .kids
                    .iter()
                    .map(|&k| self.particle(k))
                    .collect::<Result<Vec<_>>>()?;
                match d.tag.as_str() {
                    "choice" => Term::Choice(parts),
                    "all" => Term::All(parts),
                    _ => Term::Sequence(parts),
                }
            }
            other => return Err(format!("unsupported particle {other}").into()),
        };
        Ok(Particle {
            min,
            max,
            term: Arc::new(term),
        })
    }
}
