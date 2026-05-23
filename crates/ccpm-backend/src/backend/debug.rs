//! The deploy-and-debug capability.

use std::path::Path;

use ccpm_core::BackendKind;

use crate::error::Result;

/// Deploying artifacts to a device and attaching a debugger.
pub trait DebugBackend: Send + Sync {
    /// Which backend provides this capability.
    fn kind(&self) -> BackendKind;

    /// Deploy an NRO to a device, optionally addressed by host.
    fn deploy(&self, nro: &Path, host: Option<&str>) -> Result<()>;

    /// Attach a debugger to a deployed NRO.
    fn attach_gdb(&self, nro: &Path) -> Result<()>;
}
