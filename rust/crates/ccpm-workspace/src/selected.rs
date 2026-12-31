//! What a selection of packages came to.

use crate::loaded_package::LoadedPackage;

/// The packages a selection came to.
#[derive(Debug, Clone)]
pub struct Selected<'a> {
    /// The packages, never none.
    pub packages: Vec<&'a LoadedPackage>,
    /// Whether they were named one by one, which makes each of them required.
    pub named: bool,
}
