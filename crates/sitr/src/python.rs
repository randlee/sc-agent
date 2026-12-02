use pyo3::{
    prelude::*,
    types::{PyCFunction, PyDict, PyTuple},
};
use sc_agent_log::python::{respond, respond_error};
use sc_agent_types::{Error, error};
use serde_json::json;

fn invalid(value: impl ToString) -> Error {
    error("sc_agent.invalid_option", value)
}
fn text(value: Option<&Bound<'_, PyAny>>) -> Result<String, Error> {
    value
        .filter(|v| !v.is_none())
        .ok_or_else(|| invalid("value is required"))?
        .extract()
        .map_err(invalid)
}
fn parser_error(e: sc_treesitter::Error) -> Error {
    error(e.id, e.message)
}
#[pyfunction(signature=(*,general_log=None,tool="sitr"))]
fn languages(py: Python<'_>, general_log: Option<&Bound<'_, PyAny>>, tool: &str) -> Py<PyAny> {
    respond(
        py,
        general_log,
        tool,
        "sitr",
        sc_agent_config::log_root,
        |logger| {
            sc_agent_log::log(logger, "sitr.languages", json!({}))?;
            Ok(sc_treesitter::languages())
        },
    )
}
#[pyfunction(signature=(language=None,*,general_log=None,tool="sitr"))]
fn queries(
    py: Python<'_>,
    language: Option<&Bound<'_, PyAny>>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    respond(
        py,
        general_log,
        tool,
        "sitr",
        sc_agent_config::log_root,
        |logger| {
            let language = text(language)?;
            let value = py
                .detach(|| sc_treesitter::queries(&language))
                .map_err(parser_error)?;
            sc_agent_log::log(logger, "sitr.queries", json!({}))?;
            Ok(value)
        },
    )
}
#[pyfunction(signature=(language=None,source=None,query=None,*,general_log=None,tool="sitr"))]
fn query(
    py: Python<'_>,
    language: Option<&Bound<'_, PyAny>>,
    source: Option<&Bound<'_, PyAny>>,
    query: Option<&Bound<'_, PyAny>>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    respond(
        py,
        general_log,
        tool,
        "sitr",
        sc_agent_config::log_root,
        |logger| {
            let (language, source, query) = (text(language)?, text(source)?, text(query)?);
            let value = py
                .detach(|| {
                    sc_treesitter::query(&sc_treesitter::language(&language)?, &source, &query)
                })
                .map_err(parser_error)?;
            sc_agent_log::log(logger, "sitr.query", json!({}))?;
            Ok(value)
        },
    )
}
#[pyfunction(signature=(language=None,name=None,source=None,*,general_log=None,tool="sitr"))]
fn run(
    py: Python<'_>,
    language: Option<&Bound<'_, PyAny>>,
    name: Option<&Bound<'_, PyAny>>,
    source: Option<&Bound<'_, PyAny>>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    respond(
        py,
        general_log,
        tool,
        "sitr",
        sc_agent_config::log_root,
        |logger| {
            let (language, name, source) = (text(language)?, text(name)?, text(source)?);
            let value = py
                .detach(|| sc_treesitter::predefined(&language, &name, &source))
                .map_err(parser_error)?;
            sc_agent_log::log(logger, "sitr.run", json!({}))?;
            Ok(value)
        },
    )
}

fn register_functions(module: &Bound<'_, PyModule>, error_prefix: &str) -> PyResult<()> {
    macro_rules! add {
        ($($function:ident => $name:expr),* $(,)?) => {$({
            let error_prefix = error_prefix.to_owned();
            let function = wrap_pyfunction!($function, module)?.unbind();
            module.add_function(PyCFunction::new_closure(
                module.py(), Some($name), None,
                move |args: &Bound<'_, PyTuple>, kwargs: Option<&Bound<'_, PyDict>>| {
                    let py = args.py();
                    match function.bind(py).call(args, kwargs) {
                        Ok(value) => sc_agent_log::python::relabel(py, value.unbind(), &error_prefix),
                        Err(failure) => {
                            let given = kwargs.and_then(|v| v.get_item("general_log").ok().flatten());
                            let tool = kwargs.and_then(|v| v.get_item("tool").ok().flatten())
                                .and_then(|v| v.extract::<String>().ok());
                            respond_error(py, given.as_ref(), tool.as_deref().unwrap_or("sitr"), &error_prefix, sc_agent_config::log_root, invalid(failure))
                        },
                    }
                },
            )?)?;
        })*};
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

#[pymodule]
fn sitr(module: &Bound<'_, PyModule>) -> PyResult<()> {
    sc_agent_log::python::register_logger(module, "sitr")?;
    register_functions(module, "sitr")
}

#[cfg(test)]
mod tests {
    use super::*;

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
