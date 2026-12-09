pub mod alpha;
pub mod data;
pub mod errors;
pub mod engine;
pub mod execution;
pub mod portfolio;
pub mod stats;
pub mod strategy;
mod python;

use pyo3::prelude::*;

#[pymodule]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<python::bindings::Backtester>()?;
    m.add_class::<python::bindings::PyBacktestResult>()?;
    Ok(())
}
