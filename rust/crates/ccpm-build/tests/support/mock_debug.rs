//! A debug backend that supports nothing.

use std::path::Path;

use ccpm_backend::{DebugBackend, Error as BackendError, Result as BackendResult};
use ccpm_core::BackendKind;

/// A debug backend that supports nothing.
pub(super) struct MockDebug;

impl DebugBackend for MockDebug {
    fn kind(&self) -> BackendKind {
        BackendKind::native()
    }
    fn deploy(&self, _nro: &Path, _host: Option<&str>) -> BackendResult<()> {
        Err(BackendError::BackendUnsupported {
            backend: BackendKind::native(),
            capability: "deploy",
        })
    }
    fn attach_gdb(&self, _nro: &Path) -> BackendResult<()> {
        Err(BackendError::BackendUnsupported {
            backend: BackendKind::native(),
            capability: "attach_gdb",
        })
    }
}
