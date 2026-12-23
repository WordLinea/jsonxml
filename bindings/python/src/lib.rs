use jsonxml::xml;
use pyo3::{exceptions::PyValueError, prelude::*};

fn error(e: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(e.to_string())
}

#[pyfunction]
fn to_json(py: Python<'_>, xml: &str) -> PyResult<String> {
    py.detach(|| xml::Document::parse(xml).and_then(|doc| doc.to_json()))
        .map_err(error)
}

#[pyfunction]
fn to_xml(py: Python<'_>, json: &str) -> PyResult<String> {
    py.detach(|| xml::to_string(&jsonxml::parse(json)?))
        .map_err(error)
}

#[pyclass(frozen, module = "jsonxml._native")]
struct Schema(jsonxml::Schema);

#[pymethods]
impl Schema {
    #[new]
    fn new(py: Python<'_>, xsd: &str) -> PyResult<Self> {
        py.detach(|| jsonxml::Schema::compile(xsd))
            .map(Self)
            .map_err(error)
    }

    fn validate(&self, py: Python<'_>, xml: &str) -> PyResult<()> {
        py.detach(|| self.0.validate_xml(xml)).map_err(error)
    }

    fn json_schema(&self, py: Python<'_>) -> PyResult<String> {
        py.detach(|| jsonxml::stringify(&self.0.json_schema()?))
            .map_err(error)
    }

    fn to_xml(&self, py: Python<'_>, json: &str) -> PyResult<String> {
        py.detach(|| self.0.to_xml(&jsonxml::parse(json)?))
            .map_err(error)
    }
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(to_json, module)?)?;
    module.add_function(wrap_pyfunction!(to_xml, module)?)?;
    module.add_class::<Schema>()
}
