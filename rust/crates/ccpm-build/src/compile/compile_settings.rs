//! The compile inputs the packages of one build share.

use ccpm_backend::BuildBackend;
use ccpm_toolchain::Toolchain;

/// The compile inputs every package of one build shares.
pub(crate) struct CompileSettings<'a> {
    /// Toolchain and profile flags applied to every unit (arch, `-O`, `-g`, `-flto`).
    pub base_flags: &'a [String],
    /// Defines announcing the target and backend (`CCPM_TARGET_*`, `CCPM_BACKEND_*`).
    pub target_backend_defines: &'a [String],
    /// The toolchain, for its target defines.
    pub toolchain: &'a dyn Toolchain,
    /// The backend executing the compile.
    pub build_backend: &'a dyn BuildBackend,
}
