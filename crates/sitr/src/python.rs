use pyo3::prelude::*;
use sc_agent_log::python::respond;
use sc_agent_types::Error;
use serde_json::json;

fn log_root(name: &str) -> Result<std::path::PathBuf, Error> {
    sc_agent_log::log_root(name, &std::env::vars_os().collect::<Vec<_>>())
}
fn call(
    py: Python<'_>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
    event: &str,
    operation: impl FnOnce() -> Result<serde_json::Value, sc_treesitter::Error> + Send,
) -> Py<PyAny> {
    respond(py, general_log, tool, "sitr", log_root, |logger| {
        let value = py.detach(operation).map_err(crate::parser_error)?;
        sc_agent_log::log(logger, event, json!({}))?;
        Ok(value)
    })
}

#[pyfunction(signature=(*,general_log=None,tool="sitr"))]
fn languages(py: Python<'_>, general_log: Option<&Bound<'_, PyAny>>, tool: &str) -> Py<PyAny> {
    call(py, general_log, tool, "sitr.languages", || {
        Ok(sc_treesitter::languages())
    })
}

#[pyfunction(signature=(language,*,general_log=None,tool="sitr"))]
fn queries(
    py: Python<'_>,
    language: String,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    call(py, general_log, tool, "sitr.queries", || {
        sc_treesitter::queries(Some(&language))
    })
}

#[pyfunction(signature=(language,source,query,*,general_log=None,tool="sitr"))]
fn query(
    py: Python<'_>,
    language: String,
    source: String,
    query: String,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    call(py, general_log, tool, "sitr.query", || {
        sc_treesitter::query(&sc_treesitter::language(&language)?, &source, &query)
    })
}

#[pyfunction(signature=(language,name,source,*,general_log=None,tool="sitr"))]
fn run(
    py: Python<'_>,
    language: String,
    name: String,
    source: String,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    call(py, general_log, tool, "sitr.run", || {
        sc_treesitter::predefined(&language, &name, &source)
    })
}

fn register_functions(module: &Bound<'_, PyModule>, error_prefix: &str) -> PyResult<()> {
    macro_rules! add {
        ($($function:ident => $name:expr),* $(,)?) => {$(
            sc_agent_log::python::register_function(module, $name, wrap_pyfunction!($function, module)?.unbind(), "sitr", error_prefix, log_root)?;
        )*};
    }
    add!(languages => c"languages", queries => c"queries", query => c"query", run => c"run");
    Ok(())
}

/// Register `sitr` as a submodule of a parent Python module.
pub fn register(parent: &Bound<'_, PyModule>, error_prefix: &str) -> PyResult<()> {
    let module = PyModule::new(parent.py(), "sitr")?;
    register_functions(&module, error_prefix)?;
    parent.add_submodule(&module)
}

#[pymodule(name = "_sitr")]
fn sitr(module: &Bound<'_, PyModule>) -> PyResult<()> {
    sc_agent_log::python::register_logger(module, "sitr")?;
    register_functions(module, "sitr")
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyo3::types::PyDict;

    #[test]
    fn standalone_logger_module_uses_sitr_identity() -> PyResult<()> {
        Python::initialize();
        Python::attach(|py| {
            let module = PyModule::new(py, "sitr")?;
            sitr(&module)?;
            let logger = module.getattr("Logger")?;
            assert_eq!(logger.getattr("__module__")?.extract::<String>()?, "sitr");
            Ok(())
        })
    }

    #[test]
    fn sitr_invalid_logger_uses_sitr_error_prefix() -> PyResult<()> {
        Python::initialize();
        Python::attach(|py| {
            let parent = PyModule::new(py, "parent")?;
            register(&parent, "sitr")?;
            let sitr = parent.getattr("sitr")?;
            let kwargs = PyDict::new(py);
            kwargs.set_item("language", "python")?;
            kwargs.set_item("general_log", PyDict::new(py))?;
            let result = sitr.getattr("queries")?.call((), Some(&kwargs))?;
            let id = result
                .get_item("error")?
                .get_item("id")?
                .extract::<String>()?;
            assert_eq!(id, "sitr.invalid_option");
            Ok(())
        })
    }

    #[test]
    fn registers_sitr_submodule_on_parent() -> PyResult<()> {
        Python::initialize();
        Python::attach(|py| {
            let parent = PyModule::new(py, "parent")?;
            register(&parent, "sc_agent")?;
            let sitr = parent.getattr("sitr")?;
            let invalid = PyDict::new(py);
            invalid.set_item("bogus", 1)?;
            invalid.set_item("general_log", PyDict::new(py))?;
            let failure = sitr.getattr("queries")?.call((), Some(&invalid))?;
            let detail = failure.get_item("error")?;
            assert_eq!(
                detail.get_item("id")?.extract::<String>()?,
                "sc_agent.invalid_option"
            );
            let message = detail.get_item("message")?.extract::<String>()?;
            assert!(message.contains("bogus"));
            assert!(message.contains("Logger"));
            assert!(message.contains("log.write"));
            for name in ["languages", "queries", "query", "run"] {
                assert!(sitr.getattr(name)?.is_callable());
            }
            let root =
                std::env::temp_dir().join(format!("sitr-python-test-{}", std::process::id()));
            let logger = sc_agent_types::Slug::new("sitr")
                .and_then(|name| sc_agent_log::default_logger(&name, &root))
                .map_err(|error| pyo3::exceptions::PyRuntimeError::new_err(error.to_string()))?;
            let logger = std::sync::Arc::new(logger);
            let handle = Py::new(py, sc_agent_log::python::PyLogger(logger.clone()))?;
            let kwargs = PyDict::new(py);
            kwargs.set_item("general_log", handle)?;
            let result = sitr.getattr("languages")?.call((), Some(&kwargs))?;
            assert!(result.get_item("ok")?.extract::<bool>()?);
            logger
                .shutdown()
                .map_err(|error| pyo3::exceptions::PyRuntimeError::new_err(error.to_string()))?;
            std::fs::remove_dir_all(root)
                .map_err(|error| pyo3::exceptions::PyRuntimeError::new_err(error.to_string()))?;
            Ok(())
        })
    }
}
