//! The compile-and-link capability.

use std::path::{Path, PathBuf};

use ccpm_core::BackendKind;
use serde::{Deserialize, Serialize};

use crate::error::Result;

/// The language of a single compilable source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CompileLanguage {
    /// C source, compiled with the C compiler.
    C,
    /// C++ source, compiled with the C++ compiler.
    Cpp,
}

/// One source file to compile into an object file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompileUnit {
    /// The source file to compile.
    pub source: PathBuf,
    /// The object file to produce.
    pub object: PathBuf,
    /// The source language, selecting the compiler.
    pub language: CompileLanguage,
    /// Directories added to the compiler include path.
    pub include_dirs: Vec<PathBuf>,
    /// Preprocessor defines, without the `-D` prefix.
    pub defines: Vec<String>,
    /// Fully composed compiler flags for this unit.
    pub flags: Vec<String>,
}

/// Inputs for linking object files into an executable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkSpec {
    /// The executable to produce.
    pub output: PathBuf,
    /// Directories searched for libraries.
    pub library_dirs: Vec<PathBuf>,
    /// Library names to link, without the `-l` prefix, in link order.
    pub libraries: Vec<String>,
    /// Static archives linked into the output, in dependency order
    /// (a consumer before the libraries it depends on).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub archives: Vec<PathBuf>,
    /// Fully composed linker flags.
    pub flags: Vec<String>,
    /// Whether to drive the link with the C++ compiler.
    pub link_with_cxx: bool,
}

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

    /// Embed a raw data file as a linkable object, returning the object
    /// file path written under `output_dir`.
    fn embed_data(&self, data_file: &Path, output_dir: &Path) -> Result<PathBuf>;
}
