//! Who asks for a feature.

use std::fmt;
use std::path::PathBuf;

/// What asked for a feature that cannot be given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Requester {
    /// A manifest, by a dependency entry or by `[features]`.
    Manifest(PathBuf),
    /// The command line, or the variables that stand for it.
    CommandLine,
}

impl fmt::Display for Requester {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Requester::Manifest(path) => write!(formatter, "{}", path.display()),
            Requester::CommandLine => formatter.write_str("the command line"),
        }
    }
}
