use crate::{Answer, Bounds, MessageRow, ResponseRow, RunEntryRow, RunRow};
use pyo3::{BoundObject, prelude::*, types::PyTuple};
use serde_json::Value;

fn json(py: Python<'_>, value: &Value) -> PyResult<Py<PyAny>> {
    Ok(py
        .import("json")?
        .call_method1("loads", (value.to_string(),))?
        .unbind())
}

macro_rules! getters {
    ($row:ty, $self:ident, $($name:ident: $ty:ty => $value:expr),+ $(,)? $(; $($extra:item)*)?) => {
        #[pymethods]
        impl $row {
            $(#[getter] fn $name(&$self) -> $ty { $value })*
            $($($extra)*)?
        }
    }
}

#[pymethods]
impl MessageRow {
    #[getter]
    fn request_sha256(&self) -> &str {
        &self.request_sha256.0
    }
    #[getter]
    fn request_json(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        json(py, &self.request_json)
    }
}

getters!(RunRow, self,
    run_id: &str => &self.run_id.0,
    tool: &str => &self.tool,
    mode: &str => &self.mode,
);
getters!(RunEntryRow, self,
    run_id: &str => &self.run_id.0,
    entry_seq: i64 => self.entry_seq,
    request_sha256: &str => &self.request_sha256.0,
    session_id: &str => &self.session_id.0,
    cached: bool => self.cached,
);

getters!(ResponseRow, self,
   insert_seq: i64 => self.insert_seq,
   session_id: &str => &self.row.session_id.0,
   request_sha256: &str => &self.row.request_sha256.0,
   model_requested: &str => &self.row.model_requested,
   model_answered: Option<&str> => self.row.model_answered.as_deref(),
   provider: &str => &self.row.provider,
   repo: &str => &self.row.repo,
   project: &str => &self.row.project,
   agent_role: &str => &self.row.agent_role,
   tool: &str => &self.row.tool,
   tool_version: &str => &self.row.tool_version;
   #[getter]
   fn usage_json(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
       self.row
           .usage_json
           .as_ref()
           .map(|value| json(py, value))
           .transpose()
   }
   #[getter]
   fn result_json(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
       json(py, &self.row.result_json)
   }
);

/// Python `repr` of one value (shared by every wheel class's `__repr__`).
pub fn repr<'py>(py: Python<'py>, value: impl IntoPyObject<'py>) -> PyResult<String> {
    value
        .into_pyobject(py)
        .map_err(Into::into)?
        .into_bound()
        .as_any()
        .repr()?
        .extract()
}

/// `Name(field=repr, ...)` for a Python `__repr__`.
#[macro_export]
macro_rules! py_show {
    ($py:expr, $name:literal; $($field:ident),+) => {{
        let fields = [$(format!("{}={}", stringify!($field).trim_start_matches("r#"), $crate::python::repr($py, $field)?)),+];
        Ok(format!("{}({})", $name, fields.join(", ")))
    }};
}

#[pymethods]
impl Bounds {
    #[classattr]
    fn __match_args__(py: Python<'_>) -> PyResult<Bound<'_, PyTuple>> {
        PyTuple::new(py, ["top", "bottom", "left", "right"])
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let Self {
            top,
            bottom,
            left,
            right,
        } = *self;
        py_show!(py, "Bounds"; top, bottom, left, right)
    }
}

#[pymethods]
impl Answer {
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        match self.clone() {
            Self::Noul { noul } => py_show!(py, "NoulAnswer"; noul),
            Self::Choice {
                choice,
                confidence,
                probabilities,
            } => py_show!(py, "ChoiceAnswer"; choice, confidence, probabilities),
            Self::Score {
                score,
                confidence,
                legend,
                probabilities,
            } => py_show!(py, "ScoreAnswer"; score, confidence, legend, probabilities),
            Self::Box { r#box, confidence } => py_show!(py, "BoxAnswer"; r#box, confidence),
        }
    }
}
