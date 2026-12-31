//! The backend capabilities a plugin can implement.

use serde::{Deserialize, Serialize};

/// One backend capability a plugin provides.
///
/// A plugin declares the capabilities it implements in its `plugin.toml` and
/// repeats them in the handshake; the host uses the set to decide which
/// plugin serves a given build step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum Capability {
    /// Resolving, querying, and installing packages.
    Package,
    /// Compiling and linking translation units.
    Build,
    /// Producing the final target artifact.
    Packaging,
    /// Deploying to and debugging on a device.
    Debug,
    /// A capability of a later release, which this one has no request for.
    #[serde(other)]
    Unrecognized,
}

impl Capability {
    /// The name a `plugin.toml` declares the capability under.
    pub fn name(self) -> &'static str {
        match self {
            Capability::Package => "package",
            Capability::Build => "build",
            Capability::Packaging => "packaging",
            Capability::Debug => "debug",
            Capability::Unrecognized => "unrecognized",
        }
    }
}
