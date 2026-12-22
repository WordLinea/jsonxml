//! XSD 1.1 assessment. A JSON shape is a separate, fallible projection.
use crate::{Catalog, Projection, Result, Value, xml};
use nimloth_xdm::{Document, node::Axis, uri};
use nimloth_xml::{ParseOptions, parse_document, parse_str};
use nimloth_xsd::Schema as Grammar;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

/// Compiler and validator for a set of XML Schema 1.1 documents.
pub struct Schema {
    grammar: Grammar,
    projection: std::result::Result<Projection, String>,
    catalog: Catalog,
    documents: Vec<Document>,
}

fn read(p: &Path) -> Result<Document> {
    let path = fs::canonicalize(p)?;
    let base = uri::file_path_to_uri(path.to_str().ok_or("schema paths must be UTF-8")?);
    Ok(parse_document(
        &fs::read(&path)?,
        &ParseOptions::default().document_uri(base),
    )?)
}

// A supplied dependency reached through override/redefine contributes its
// replaced components, not another, unmodified copy of the same components.
fn replacements(doc: &Document) -> impl Iterator<Item = String> {
    doc.root()
        .children()
        .flat_map(|n| n.children())
        .filter_map(|n| {
            let name = n.name()?;
            if name.namespace() != Some("http://www.w3.org/2001/XMLSchema")
                || !matches!(name.local_name(), "override" | "redefine")
            {
                return None;
            }
            let location = n.attribute(None, "schemaLocation")?.string_value();
            uri::resolve(&n.base_uri()?, &location)
        })
}

fn assemble(
    documents: &[Document],
    catalog: &Catalog,
    located: Option<(&Document, &Path)>,
) -> Result<Grammar> {
    let mut builder = Grammar::builder();
    let mut overridden = HashSet::new();
    for doc in documents {
        builder = if doc.document_uri().is_some_and(|u| overridden.contains(u)) {
            builder.available(doc)
        } else {
            builder.schema(doc)
        };
        if documents.len() > 1 {
            overridden.extend(replacements(doc))
        }
    }
    if let Some((doc, _)) = located {
        builder = builder.located_by(doc)
    }
    let entries = catalog.files.clone();
    let restrict = located.map(|(_, base)| base.to_path_buf());
    let grammar = builder
        .resolver(move |name| {
            let explicit = entries
                .get(name)
                .or_else(|| entries.get(name.rsplit('/').next()?));
            let path = if let Some(p) = explicit {
                p.to_owned()
            } else {
                let file = PathBuf::from(uri::file_uri_to_path(name)?)
                    .canonicalize()
                    .ok()?;
                if restrict
                    .as_ref()
                    .is_some_and(|base| !file.starts_with(base))
                {
                    return None;
                }
                file
            };
            let data = fs::read(path).ok()?;
            Some(parse_document(
                &data,
                &ParseOptions::default().document_uri(name.to_owned()),
            ))
        })
        .build()?;
    Ok(grammar)
}
impl Schema {
    /// Compile an in-memory schema. No external documents are supplied.
    pub fn compile(text: &str) -> Result<Self> {
        let doc = parse_str(text, &ParseOptions::default())?;
        let grammar = Grammar::from_document(&doc)?;
        Ok(Self {
            grammar,
            documents: vec![doc],
            catalog: Catalog::new(),
            projection: Projection::compile(text).map_err(|e| e.to_string()),
        })
    }
    /// Compile a trusted local XSD and its dependencies using an offline [`Catalog`].
    pub fn from_path(path: impl AsRef<Path>, catalog: &Catalog) -> Result<Self> {
        Self::from_paths(&[path], catalog)
    }
    /// Supply schema documents together, in order. Only trusted schema locations
    /// may be used here. The resolver performs no network I/O.
    pub fn from_paths(paths: &[impl AsRef<Path>], catalog: &Catalog) -> Result<Self> {
        let mut seen = HashSet::new();
        let mut documents = vec![];
        for p in paths {
            let file = fs::canonicalize(p)?;
            if seen.insert(file.clone()) {
                documents.push(read(&file)?)
            }
        }
        let grammar = assemble(&documents, catalog, None)?;
        let projection = match paths {
            [p] => Projection::from_path(p, catalog).map_err(|e| e.to_string()),
            _ => Err("an ordered JSON projection needs one entry schema".to_owned()),
        };
        Ok(Self {
            grammar,
            documents,
            catalog: catalog.clone(),
            projection,
        })
    }
    /// Access the shape compiler. Unsupported projection features do not change
    /// schema validity or disable the XML constraints.
    pub fn projection(&self) -> Result<&Projection> {
        self.projection
            .as_ref()
            .map_err(|e| format!("JSON Schema projection: {e}").into())
    }
    /// Generate a Draft 2020-12 schema for ordered JSON from one entry XSD.
    /// Use [`Self::to_xml`] for constraints that require XML assessment.
    pub fn json_schema(&self) -> Result<Value> {
        Ok(self.projection()?.json_schema())
    }
    /// Strict validation against the already compiled grammar, ignoring instance hints.
    pub fn validate_xml(&self, input: &str) -> Result<()> {
        let d = parse_str(input, &ParseOptions::default())?;
        self.grammar.validate(&d)?;
        Ok(())
    }
    /// Use a trusted local document set with XSD location hints. Files reached
    /// from the instance must stay inside the selected directory or be catalogued.
    pub fn validate_local(&self, path: impl AsRef<Path>, root: impl AsRef<Path>) -> Result<()> {
        let root = fs::canonicalize(root)?;
        let path = fs::canonicalize(path)?;
        if !path.starts_with(&root) {
            return Err("document outside the local collection".into());
        }
        let document = read(&path)?;
        const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";
        let hints = document.root().axis(Axis::Descendant).any(|n| {
            n.attributes().any(|a| {
                a.name().is_some_and(|q| {
                    q.namespace() == Some(XSI)
                        && matches!(
                            q.local_name(),
                            "schemaLocation" | "noNamespaceSchemaLocation"
                        )
                })
            })
        });
        if hints {
            let grammar = assemble(&self.documents, &self.catalog, Some((&document, &root)))?;
            grammar.validate(&document)?;
        } else {
            self.grammar.validate(&document)?;
        }
        Ok(())
    }
    /// Encode the ordered document, then enforce all XML constraints.
    pub fn to_xml(&self, document: &Value) -> Result<String> {
        let text = xml::to_string(document)?;
        self.validate_xml(&text)?;
        Ok(text)
    }
}
