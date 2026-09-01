use mdlit_core::{emit_document, parse_document, plan_all_outputs, validate_document, LitError};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

fn to_python_error(error: LitError) -> PyErr {
    PyValueError::new_err(error.to_string())
}

/// Validate and emit one Markdown document for a selected language.
///
/// If `language` is provided, emit only that language's output. If `None`,
/// infer the language from the document's named blocks (requires exactly one
/// language).
#[pyfunction]
#[pyo3(signature = (path, source, language=None))]
fn emit(path: &str, source: &str, language: Option<&str>) -> PyResult<String> {
    let document = parse_document(path, source).map_err(to_python_error)?;
    match language {
        Some(lang) => emit_document(&document, lang)
            .map(|resolution| resolution.source)
            .map_err(to_python_error),
        None => {
            let outputs = plan_all_outputs(&document).map_err(to_python_error)?;
            if outputs.is_empty() {
                return Err(PyValueError::new_err(
                    "document has no named blocks to emit",
                ));
            }
            if outputs.len() > 1 {
                let langs: Vec<_> = outputs.iter().map(|o| o.language.as_str()).collect();
                return Err(PyValueError::new_err(format!(
                    "document contains multiple languages ({}); specify a language",
                    langs.join(", ")
                )));
            }
            Ok(outputs.into_iter().next().unwrap().source)
        }
    }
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
