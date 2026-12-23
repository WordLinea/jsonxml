use jsonxml::xml;
#[cfg(not(target_arch = "wasm32"))]
use napi_derive::napi;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(not(target_arch = "wasm32"))]
type Error = napi::Error;
#[cfg(target_arch = "wasm32")]
type Error = JsError;

fn error(e: impl std::fmt::Display) -> Error {
    #[cfg(not(target_arch = "wasm32"))]
    return Error::from_reason(e.to_string());
    #[cfg(target_arch = "wasm32")]
    return Error::new(&e.to_string());
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = toJson))]
#[cfg_attr(not(target_arch = "wasm32"), napi)]
pub fn to_json(xml: String) -> Result<String, Error> {
    xml::Document::parse(&xml)
        .and_then(|doc| doc.to_json())
        .map_err(error)
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = toXml))]
#[cfg_attr(not(target_arch = "wasm32"), napi)]
pub fn to_xml(json: String) -> Result<String, Error> {
    jsonxml::parse(&json)
        .and_then(|tree| xml::to_string(&tree))
        .map_err(error)
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
#[cfg_attr(not(target_arch = "wasm32"), napi)]
pub struct Schema {
    inner: jsonxml::Schema,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
#[cfg_attr(not(target_arch = "wasm32"), napi)]
impl Schema {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    #[cfg_attr(not(target_arch = "wasm32"), napi(constructor))]
    pub fn new(xsd: String) -> Result<Self, Error> {
        Ok(Self {
            inner: jsonxml::Schema::compile(&xsd).map_err(error)?,
        })
    }

    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    #[cfg_attr(not(target_arch = "wasm32"), napi)]
    pub fn validate(&self, xml: String) -> Result<(), Error> {
        self.inner.validate_xml(&xml).map_err(error)
    }

    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = jsonSchema))]
    #[cfg_attr(not(target_arch = "wasm32"), napi)]
    pub fn json_schema(&self) -> Result<String, Error> {
        self.inner
            .json_schema()
            .and_then(|schema| jsonxml::stringify(&schema))
            .map_err(error)
    }

    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = toXml))]
    #[cfg_attr(not(target_arch = "wasm32"), napi)]
    pub fn to_xml(&self, json: String) -> Result<String, Error> {
        jsonxml::parse(&json)
            .and_then(|tree| self.inner.to_xml(&tree))
            .map_err(error)
    }
}
