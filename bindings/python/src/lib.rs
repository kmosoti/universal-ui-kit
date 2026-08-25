use std::sync::Mutex;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use ui_kernel::Kernel;
use ui_protocol::Command;

/// Identifies which backend `universal_ui.Kernel` resolved to at import time.
const BACKEND: &str = "native";

#[pyclass(name = "Kernel", module = "universal_ui._native", frozen)]
#[derive(Default)]
struct PyKernel {
    inner: Mutex<Kernel>,
}

impl PyKernel {
    fn locked(&self) -> PyResult<std::sync::MutexGuard<'_, Kernel>> {
        self.inner
            .lock()
            .map_err(|_| PyValueError::new_err("kernel mutex poisoned"))
    }
}

#[pymethods]
impl PyKernel {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    #[getter]
    fn counter(&self) -> PyResult<i64> {
        Ok(self.locked()?.snapshot().counter)
    }

    #[getter]
    fn reduced_motion(&self) -> PyResult<bool> {
        Ok(self.locked()?.snapshot().reduced_motion)
    }

    #[getter]
    fn revision(&self) -> PyResult<u64> {
        Ok(self.locked()?.snapshot().revision)
    }

    #[getter]
    fn selected_id(&self) -> PyResult<Option<u64>> {
        Ok(self.locked()?.snapshot().selected_id)
    }

    fn increment(&self, amount: i64) -> PyResult<i64> {
        let mut kernel = self.locked()?;
        kernel.dispatch(Command::Increment { amount });
        Ok(kernel.snapshot().counter)
    }

    fn reset(&self) -> PyResult<()> {
        self.locked()?.dispatch(Command::Reset);
        Ok(())
    }

    #[pyo3(signature = (id))]
    fn select(&self, id: Option<u64>) -> PyResult<()> {
        self.locked()?.dispatch(Command::Select { id });
        Ok(())
    }

    fn toggle_motion(&self) -> PyResult<bool> {
        let mut kernel = self.locked()?;
        kernel.dispatch(Command::ToggleMotion);
        Ok(kernel.snapshot().reduced_motion)
    }

    /// Batch boundary: N protocol commands cross in one call; one snapshot returns.
    ///
    /// `commands_json` is a JSON array of tagged `Command` values, e.g.
    /// `[{"type":"increment","amount":3},{"type":"select","id":7}]`.
    /// Invalid payloads raise `ValueError` before any command is applied.
    fn dispatch_batch(&self, py: Python<'_>, commands_json: &str) -> PyResult<String> {
        let commands: Vec<Command> = serde_json::from_str(commands_json)
            .map_err(|error| PyValueError::new_err(format!("bad command payload: {error}")))?;
        let snapshot_json = py.detach(|| -> PyResult<String> {
            let mut kernel = self.locked()?;
            for command in commands {
                kernel.dispatch(command);
            }
            serde_json::to_string(kernel.snapshot())
                .map_err(|error| PyValueError::new_err(error.to_string()))
        })?;
        Ok(snapshot_json)
    }

    fn snapshot_json(&self) -> PyResult<String> {
        serde_json::to_string(self.locked()?.snapshot())
            .map_err(|error| PyValueError::new_err(error.to_string()))
    }
}

#[pymodule]
mod _native {
    #[pymodule_export]
    use super::PyKernel;

    #[pymodule_export]
    const PROTOCOL_VERSION: u16 = ui_protocol::PROTOCOL_VERSION;

    #[pymodule_export]
    const BACKEND: &str = super::BACKEND;
}
