//! What needs an installed devkitPro toolchain.

use ccpm_backend::{BuildBackend, DebugBackend, PackagingBackend};
use ccpm_toolchain::Toolchain;

/// The capabilities that require an installed devkitPro toolchain.
pub(crate) struct ToolchainCapabilities<'a> {
    pub(crate) toolchain: &'a dyn Toolchain,
    pub(crate) build: &'a dyn BuildBackend,
    pub(crate) packaging: &'a dyn PackagingBackend,
    pub(crate) debug: &'a dyn DebugBackend,
}
