//! The compile-and-link capability.

use std::path::{Path, PathBuf};

use ccpm_core::BackendKind;

use crate::backend::build::{CompileUnit, LinkSpec};
use crate::error::Result;

/// Compiling sources and data, archiving objects, and linking the result.
pub trait BuildBackend: Send + Sync {
    /// Which backend provides this capability.
    fn kind(&self) -> BackendKind;

    /// Compile one source file, returning the object file path.
    fn compile(&self, unit: &CompileUnit) -> Result<PathBuf>;

    /// Archive object files into a static library, returning its path.
    ///
    /// The library holds exactly `objects`, whatever `output` held before.
    fn archive(&self, objects: &[PathBuf], output: &Path) -> Result<PathBuf>;

    /// Link object files into an executable, returning its path.
    fn link(&self, objects: &[PathBuf], spec: &LinkSpec) -> Result<PathBuf>;

    /// Embed a raw data file as a linkable object under `output_dir`, returning its path.
    fn embed_data(&self, data_file: &Path, output_dir: &Path) -> Result<PathBuf>;
}
