//! A version requirement and the package that stated it.

use std::fmt;

/// One requirement a manifest states on a package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatedRequirement {
    /// The requirement as the manifest writes it.
    pub requirement: String,
    /// The package whose manifest states it, or that manifest's directory when it declares none.
    pub stated_by: String,
}

impl fmt::Display for StatedRequirement {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?} from {}", self.requirement, self.stated_by)
    }
}
