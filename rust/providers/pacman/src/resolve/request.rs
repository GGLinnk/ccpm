//! The set of names a caller asks to install.

/// A request to install a set of names, each a package or a group.
#[derive(Debug, Clone, Default)]
pub struct ResolveRequest {
    names: Vec<String>,
}

impl ResolveRequest {
    /// Build a request from a set of package or group names.
    pub fn from_names(names: impl IntoIterator<Item = String>) -> Self {
        ResolveRequest {
            names: names.into_iter().collect(),
        }
    }

    /// The requested names.
    pub(crate) fn names(&self) -> &[String] {
        &self.names
    }

    /// Whether the request asks for nothing.
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}
