//! Project only lexical assertions that the JSON wire format can express.
use super::{Id, Key, Linker};
use crate::Result;
use std::sync::Arc;

#[derive(Default, Clone)]
pub(super) struct Scalar {
    pub base: String,
    pub values: Vec<String>,
}

impl Linker<'_> {
    pub(super) fn scalar(&mut self, key: &Key) -> Result<Arc<Scalar>> {
        if let Some(found) = self.scalars.get(key) {
            return Ok(found.clone());
        }
        let s = match key {
            Key::Builtin(name) => Arc::new(Scalar {
                base: name.clone(),
                values: vec![],
            }),
            Key::Custom(id) => {
                if !self.active.insert(*id) {
                    return Err("circular simple type projection".into());
                }
                let child = *self.lib.nodes[*id]
                    .kids
                    .first()
                    .ok_or("missing simple type definition")?;
                let variety = &self.lib.nodes[child];
                let out = match variety.tag.as_str() {
                    "restriction" => {
                        let base = match self.lib.kid(child, "simpleType") {
                            Some(inner) => Key::Custom(inner),
                            None => self.key(variety.attr("base"))?,
                        };
                        let parent = self.scalar(&base)?;
                        self.restrict(child, parent)?
                    }
                    "list" | "union" => Arc::new(Scalar::default()),
                    name => return Err(format!("unsupported simple type projection {name}").into()),
                };
                self.active.remove(id);
                out
            }
        };
        self.scalars.insert(key.clone(), s.clone());
        Ok(s)
    }
    pub(super) fn restrict(&mut self, id: Id, parent: Arc<Scalar>) -> Result<Arc<Scalar>> {
        let mut values = vec![];
        for &k in &self.lib.nodes[id].kids {
            let decl = &self.lib.nodes[k];
            match decl.tag.as_str() {
                "enumeration" => values.push(decl.attr("value").to_owned()),
                "attribute" | "attributeGroup" | "anyAttribute" | "simpleType" => {}
                kind => self.notes.push(format!("XML facet: {kind}")),
            }
        }
        if values.is_empty() {
            Ok(parent)
        } else {
            Ok(Arc::new(Scalar {
                base: parent.base.clone(),
                values,
            }))
        }
    }
}
