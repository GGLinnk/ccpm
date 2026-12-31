//! The compile-and-link capability.

use std::path::{Path, PathBuf};

use ccpm_core::BackendKind;

use crate::backend::build::{CompileUnit, LinkSpec};
use crate::backend::output::BuiltFile;
use crate::error::Result;

/// Compiling sources and data, archiving objects, and linking the result.
///
/// Each operation answers with the file it made and what its tools reported.
pub trait BuildBackend: Send + Sync {
    /// Which backend provides this capability.
    fn kind(&self) -> BackendKind;

    /// Compile one source file, returning the object file.
    fn compile(&self, unit: &CompileUnit) -> Result<BuiltFile>;

    /// Archive object files into a static library, returning it.
    ///
    /// The library holds exactly `objects`, whatever `output` held before.
    fn archive(&self, objects: &[PathBuf], output: &Path) -> Result<BuiltFile>;

    /// Link object files into an executable, returning it.
    fn link(&self, objects: &[PathBuf], spec: &LinkSpec) -> Result<BuiltFile>;

    /// Embed a raw data file as the linkable object `object`, returning that object.
    fn embed_data(&self, data_file: &Path, object: &Path) -> Result<BuiltFile>;
}
