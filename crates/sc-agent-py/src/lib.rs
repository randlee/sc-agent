//! Assemble the combined Python wheel from the product bindings.

use pyo3::prelude::*;

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    decidr::register(module, "sc_agent._native", "sc_agent")?;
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
