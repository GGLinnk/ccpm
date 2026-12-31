//! The language of a source file.

use serde::{Deserialize, Serialize};

/// The language of a single compilable source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CompileLanguage {
    /// C source, compiled with the C compiler.
    C,
    /// C++ source, compiled with the C++ compiler.
    Cpp,
}
