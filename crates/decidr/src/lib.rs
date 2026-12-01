mod doctor_probe;

#[cfg(feature = "python")]
mod python;

#[cfg(feature = "python")]
pub fn register(parent: &pyo3::Bound<'_, pyo3::types::PyModule>) -> pyo3::PyResult<()> {
    python::register(parent)
}
