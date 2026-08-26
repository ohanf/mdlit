use mdlit_core::{canonical_language, emit_document, parse_document, validate_document, LitError};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

fn to_python_error(error: LitError) -> PyErr {
    PyValueError::new_err(error.to_string())
}

/// Validate and emit one Markdown document for a selected language.
#[pyfunction]
fn emit(path: &str, source: &str, language: &str) -> PyResult<String> {
    let document = parse_document(path, source).map_err(to_python_error)?;
    let language = canonical_language(language);
    emit_document(&document, &language)
        .map(|resolution| resolution.source)
        .map_err(to_python_error)
}

/// Validate one Markdown document and return warning strings.
#[pyfunction]
fn check(path: &str, source: &str) -> PyResult<Vec<String>> {
    let document = parse_document(path, source).map_err(to_python_error)?;
    validate_document(&document)
        .map(|report| {
            report
                .warnings
                .into_iter()
                .map(|warning| warning.to_string())
                .collect()
        })
        .map_err(to_python_error)
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(emit, module)?)?;
    module.add_function(wrap_pyfunction!(check, module)?)?;
    Ok(())
}
