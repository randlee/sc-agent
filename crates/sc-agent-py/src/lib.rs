//! Assemble the combined Python wheel from the product bindings.

use pyo3::prelude::*;

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    decidr::python::register(module, "sc_agent._native", "sc_agent")?;
    sitr::python::register(module, "sc_agent")?;
    // Keep the native names consumed by the Python wrappers and type stubs.
    for name in ["decidr", "sitr"] {
        let product = module.getattr(name)?.cast_into::<PyModule>()?;
        for (name, value) in product.dict() {
            let name = name.extract::<String>()?;
            if !name.starts_with('_') {
                module.add(name, value)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn product_bindings_register_through_the_python_module() -> PyResult<()> {
        Python::initialize();
        Python::attach(|py| {
            let module = PyModule::new(py, "sc_agent._native")?;
            decidr::python::register(&module, "sc_agent._native", "sc_agent")?;
            sitr::python::register(&module, "sc_agent")?;
            assert!(module.getattr("decidr").is_ok());
            assert!(module.getattr("sitr").is_ok());
            Ok(())
        })
    }
}
