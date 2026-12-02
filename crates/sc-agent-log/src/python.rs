//! Converts the wheel's shared Logger and result envelopes at the Python boundary.

use pyo3::{
    prelude::*,
    types::{PyCFunction, PyDict, PyTuple},
};
use sc_agent_types::{Error, error, result};
use sc_observability::v2::Logger;
use serde_json::Value;
use std::{ffi::CStr, path::PathBuf, sync::Arc};

/// The native logger handle shared by the wheel's bindings.
#[pyclass(name = "Logger", frozen)]
pub struct PyLogger(pub Arc<Logger>);

/// Register the shared logger type with the identity chosen by the wheel.
pub fn register_logger(module: &Bound<'_, PyModule>, module_name: &str) -> PyResult<()> {
    module.add_class::<PyLogger>()?;
    module.getattr("Logger")?.setattr("__module__", module_name)
}

/// Register a Python function with the wheel's error-envelope handling.
///
/// # Errors
/// Returns a Python error if the wrapper cannot be installed.
pub fn register_function(
    module: &Bound<'_, PyModule>,
    name: &'static CStr,
    function: Py<PyCFunction>,
    default_tool: &str,
    error_prefix: &str,
    log_root: fn(&str) -> Result<PathBuf, Error>,
) -> PyResult<()> {
    let default_tool = default_tool.to_owned();
    let error_prefix = error_prefix.to_owned();
    module.add_function(PyCFunction::new_closure(
        module.py(),
        Some(name),
        None,
        move |args: &Bound<'_, PyTuple>, kwargs: Option<&Bound<'_, PyDict>>| {
            let py = args.py();
            match function.bind(py).call(args, kwargs) {
                Ok(value) => relabel(py, value.unbind(), &error_prefix),
                Err(failure) => {
                    let given = kwargs.and_then(|v| v.get_item("general_log").ok().flatten());
                    let tool = kwargs
                        .and_then(|v| v.get_item("tool").ok().flatten())
                        .and_then(|v| v.extract::<String>().ok());
                    respond_error(
                        py,
                        given.as_ref(),
                        tool.as_deref().unwrap_or(&default_tool),
                        &error_prefix,
                        log_root,
                        error("sc_agent.invalid_option", failure),
                    )
                }
            }
        },
    )?)
}

/// Use the supplied logger handle, or open the tool's default logger.
///
/// # Errors
/// Returns a typed error for an invalid handle or a failure opening the default logger.
pub fn logger_for(
    given: Option<&Bound<'_, PyAny>>,
    name: &str,
    log_root: impl FnOnce(&str) -> Result<PathBuf, Error>,
) -> Result<Arc<Logger>, Error> {
    match given.filter(|value| !value.is_none()) {
        Some(value) => value
            .extract::<PyRef<'_, PyLogger>>()
            .map(|logger| Arc::clone(&logger.0))
            .map_err(|failure| error("config.logger", failure)),
        None => {
            let name = sc_agent_types::Slug::new(name)?;
            let root = log_root(name.as_str())?;
            super::default_logger(&name, &root).map(Arc::new)
        }
    }
}

/// Run a wheel operation with its logger and return a Python result envelope.
pub fn respond(
    py: Python<'_>,
    given: Option<&Bound<'_, PyAny>>,
    name: &str,
    error_prefix: &str,
    log_root: impl FnOnce(&str) -> Result<PathBuf, Error>,
    run: impl FnOnce(&Logger) -> Result<Value, Error>,
) -> Py<PyAny> {
    let value = match logger_for(given, name, log_root) {
        Ok(logger) => {
            let owned = given.is_none_or(|value| value.is_none());
            let value = super::report(&logger, run(&logger));
            super::finish(&logger, owned, value)
        }
        Err(error) => result(Err(error)),
    };
    relabel(py, raw(py, rebase_error(value, error_prefix)), error_prefix)
}

/// Report an existing error without losing it if the supplied logger is invalid.
pub fn respond_error(
    py: Python<'_>,
    given: Option<&Bound<'_, PyAny>>,
    name: &str,
    error_prefix: &str,
    log_root: impl FnOnce(&str) -> Result<PathBuf, Error>,
    original: Error,
) -> Py<PyAny> {
    let value = match logger_for(given, name, log_root) {
        Ok(logger) => {
            let value = super::report(&logger, Err(original));
            super::finish(&logger, given.is_none_or(|value| value.is_none()), value)
        }
        Err(failure) => sc_agent_types::after_failure(
            result(Err(original)),
            Err(format!("{error_prefix}.invalid_option: {failure}")),
            "log.write",
        ),
    };
    relabel(py, raw(py, rebase_error(value, error_prefix)), error_prefix)
}

/// Relabel a Python result envelope for the wheel that registered the binding.
pub fn relabel(py: Python<'_>, value: Py<PyAny>, error_prefix: &str) -> Py<PyAny> {
    let bound = value.bind(py);
    if let Ok(error) = bound.get_item("error")
        && let Ok(id) = error.get_item("id")
        && let Ok(id) = id.extract::<String>()
        && let Some(suffix) = id.rsplit('.').next()
        && (suffix == "invalid_option" || suffix == "result_load")
    {
        let _ = error.set_item("id", format!("{error_prefix}.{suffix}"));
    }
    value
}

fn rebase_error(mut value: Value, error_prefix: &str) -> Value {
    if let Some(detail) = value.get_mut("error").and_then(Value::as_object_mut)
        && let Some(id) = detail.get("id").and_then(Value::as_str)
        && (id == "config.logger" || id.rsplit('.').next() == Some("invalid_option"))
    {
        detail.insert("id".into(), format!("{error_prefix}.invalid_option").into());
        detail.insert("category".into(), "validation".into());
        detail.insert(
            "action".into(),
            "Fix the named input or provider response.".into(),
        );
    }
    value
}

/// Convert a serialized result envelope into its Python value.
pub fn raw(py: Python<'_>, value: Value) -> Py<PyAny> {
    match py
        .import("json")
        .and_then(|m| m.call_method1("loads", (value.to_string(),)))
    {
        Ok(value) => value.unbind(),
        // REQ-SAG-0002: a result Python cannot load comes back as an error value
        // carrying the loader's message and the whole result text, never as None.
        Err(e) => {
            let failure = sc_agent_types::result(Err(sc_agent_types::error(
                "config.logger",
                format!("{e}: {value}"),
            )));
            let mut failure = failure;
            if let Some(detail) = failure.get_mut("error").and_then(Value::as_object_mut) {
                detail.insert("id".into(), "result_load".into());
                detail.insert("category".into(), "validation".into());
                detail.insert(
                    "action".into(),
                    "Check that Python can decode the returned JSON result.".into(),
                );
            }
            let fields = PyDict::new(py);
            if let Some(envelope) = failure.as_object() {
                for (key, value) in envelope {
                    match value {
                        Value::Bool(value) => {
                            let _ = fields.set_item(key, value);
                        }
                        Value::Object(values) => {
                            let detail = PyDict::new(py);
                            for (key, value) in values {
                                if let Some(value) = value.as_str() {
                                    let _ = detail.set_item(key, value);
                                }
                            }
                            let _ = fields.set_item(key, detail);
                        }
                        _ => {}
                    }
                }
            }
            fields.into_any().unbind()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_logger_preserves_original_error_and_appends_context() -> PyResult<()> {
        Python::initialize();
        Python::attach(|py| {
            let invalid_logger = PyDict::new(py).into_any();
            let value = respond_error(
                py,
                Some(&invalid_logger),
                "sitr",
                "sc_agent",
                |_| Ok(std::env::temp_dir()),
                error("treesitter.usage", "unexpected keyword bogus"),
            );
            let detail = value.bind(py).get_item("error")?;
            assert_eq!(
                detail.get_item("id")?.extract::<String>()?,
                "treesitter.usage"
            );
            let message = detail.get_item("message")?.extract::<String>()?;
            assert!(message.contains("unexpected keyword bogus"));
            assert!(message.contains("log.write"));
            assert!(message.contains("sc_agent.invalid_option"));
            Ok(())
        })
    }
}
