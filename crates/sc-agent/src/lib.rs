//! LLM product crate for sc-agent.

/// Register the agent submodule in the combined Python wheel.
///
/// # Errors
/// Returns a Python error if the interpreter cannot create or attach the submodule.
#[cfg(feature = "python")]
pub fn register(parent: &pyo3::Bound<'_, pyo3::types::PyModule>) -> pyo3::PyResult<()> {
    use pyo3::types::PyModuleMethods;

    let module = pyo3::types::PyModule::new(parent.py(), "agent")?;
    parent.add_submodule(&module)
}

#[cfg(all(test, feature = "python"))]
mod tests {
    use pyo3::prelude::*;

    #[test]
    fn registers_agent_on_the_wheel_module() -> PyResult<()> {
        Python::initialize();
        Python::attach(|py| {
            let parent = PyModule::new(py, "_native")?;
            super::register(&parent)?;
            let name = parent.getattr("agent")?.getattr("__name__")?;
            assert_eq!(name.extract::<String>()?, "agent");
            Ok(())
        })
    }
}
