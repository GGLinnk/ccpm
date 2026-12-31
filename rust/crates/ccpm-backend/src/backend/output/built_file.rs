//! A file a backend made.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::backend::output::Diagnostic;

/// A file a backend made, with what its tools reported while making it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuiltFile {
    /// The file made.
    pub path: PathBuf,
    /// What the tools reported, in the order they ran.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<Diagnostic>,
}

impl BuiltFile {
    /// A file made with nothing to report.
    pub fn silent(path: impl Into<PathBuf>) -> Self {
        BuiltFile {
            path: path.into(),
            diagnostics: Vec::new(),
        }
    }
}
