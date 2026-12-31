//! The inputs of one compilation.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::backend::build::CompileLanguage;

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
