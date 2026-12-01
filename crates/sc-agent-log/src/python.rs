//! Converts the wheel's shared Logger and result envelopes at the Python boundary.

use pyo3::{prelude::*, types::PyDict};
use sc_agent_types::{Error, error, result};
use sc_observability::v2::Logger;
use serde_json::Value;
use std::sync::Arc;

/// The native logger handle shared by the wheel's bindings.
#[pyclass(module = "sc_agent._native", name = "Logger", frozen)]
pub struct PyLogger(pub Arc<Logger>);

/// Use the supplied logger handle, or open the tool's default logger.
///
/// # Errors
/// Returns a typed error for an invalid handle or a failure opening the default logger.
pub fn logger_for(given: Option<&Bound<'_, PyAny>>, name: &str) -> Result<Arc<Logger>, Error> {
    match given.filter(|value| !value.is_none()) {
        Some(value) => value
            .extract::<PyRef<'_, PyLogger>>()
            .map(|logger| Arc::clone(&logger.0))
            .map_err(|failure| error("sc_agent_py.invalid_option", failure)),
        None => super::default_logger(name, &sc_agent_config::log_root(name)?).map(Arc::new),
    }
}

/// Run a wheel operation with its logger and return a Python result envelope.
pub fn respond(
    py: Python<'_>,
    given: Option<&Bound<'_, PyAny>>,
    name: &str,
    run: impl FnOnce(&Logger) -> Result<Value, Error>,
) -> Py<PyAny> {
    let value = match logger_for(given, name) {
        Ok(logger) => {
            let owned = given.is_none_or(|value| value.is_none());
            let value = super::report(&logger, run(&logger));
            super::finish(&logger, owned, value)
        }
        Err(error) => result(Err(error)),
    };
    raw(py, value)
}

fn raw(py: Python<'_>, value: Value) -> Py<PyAny> {
    match py
        .import("json")
        .and_then(|m| m.call_method1("loads", (value.to_string(),)))
    {
        Ok(value) => value.unbind(),
        // REQ-SAG-0002: a result Python cannot load comes back as an error value
        // carrying the loader's message and the whole result text, never as None.
        Err(e) => {
            let failure = sc_agent_types::result(Err(sc_agent_types::error(
                "sc_agent_py.result_load",
                format!("{e}: {value}"),
            )));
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
