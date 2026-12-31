//! The inputs of one link.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Inputs for linking object files and static archives into an executable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkSpec {
    /// The executable to produce.
    pub output: PathBuf,
    /// Directories searched for libraries.
    pub library_dirs: Vec<PathBuf>,
    /// Library names to link, without the `-l` prefix, in link order.
    pub libraries: Vec<String>,
    /// Static archives linked into the output, each before the libraries it depends on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub archives: Vec<PathBuf>,
    /// Fully composed linker flags.
    pub flags: Vec<String>,
    /// Whether to drive the link with the C++ compiler.
    pub link_with_cxx: bool,
}
