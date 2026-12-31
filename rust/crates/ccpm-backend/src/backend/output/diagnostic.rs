//! What a tool reported while it worked.

use std::fmt;

use serde::{Deserialize, Serialize};

/// What one tool wrote about its work, warnings among it.
///
/// Part of the output of a build: it reaches the user whatever the log filter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// The tool that wrote it.
    pub tool: String,
    /// What it wrote, as it wrote it.
    pub text: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} reported:\n{}", self.tool, self.text)
    }
}
