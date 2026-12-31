//! Aggregate of one backend per capability.

use crate::backend::{BuildBackend, DebugBackend, PackageBackend, PackagingBackend};

/// A complete set of backends, one per capability.
///
/// Each capability is selected independently, so a set may pair a native
/// build backend with a stubbed Rust packaging backend, for example.
pub struct BackendSet {
    package: Box<dyn PackageBackend>,
    build: Box<dyn BuildBackend>,
    packaging: Box<dyn PackagingBackend>,
    debug: Box<dyn DebugBackend>,
}

impl BackendSet {
    /// Assemble a set from one backend per capability.
    pub fn new(
        package: Box<dyn PackageBackend>,
        build: Box<dyn BuildBackend>,
        packaging: Box<dyn PackagingBackend>,
        debug: Box<dyn DebugBackend>,
    ) -> Self {
        BackendSet {
            package,
            build,
            packaging,
            debug,
        }
    }

    /// The package-management backend.
    pub fn package(&self) -> &dyn PackageBackend {
        self.package.as_ref()
    }

    /// The compile-and-link backend.
    pub fn build(&self) -> &dyn BuildBackend {
        self.build.as_ref()
    }

    /// The artifact-packaging backend.
    pub fn packaging(&self) -> &dyn PackagingBackend {
        self.packaging.as_ref()
    }

    /// The deploy-and-debug backend.
    pub fn debug(&self) -> &dyn DebugBackend {
        self.debug.as_ref()
    }
}
