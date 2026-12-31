//! devkitPro discovery and native-backend construction for the plugin.

use anyhow::{Context, Result};
use ccpm_http::ByteLimit;
use dkpm_backend::{
    NativeBuildBackend, NativeDebugBackend, NativePackageBackend, NativePackagingBackend,
};
use dkpm_toolchain::{Devkitpro, SwitchTarget};

use crate::dispatch::{Capabilities, ToolchainCapabilities};

/// The devkitPro environment the plugin serves.
///
/// The package backend is always available, so the toolchain can be installed
/// from an empty prefix. The build, packaging, and debug backends require an
/// installed toolchain and are absent until one is present.
pub(crate) struct Environment {
    package: NativePackageBackend,
    toolchain: Option<ToolchainBackends>,
}

/// The backends that require an installed devkitPro toolchain.
struct ToolchainBackends {
    toolchain: SwitchTarget,
    build: NativeBuildBackend,
    packaging: NativePackagingBackend,
    debug: NativeDebugBackend,
}

impl Environment {
    /// Prepare the environment, whether or not the toolchain is installed.
    pub(crate) fn discover() -> Result<Self> {
        let prefix =
            Devkitpro::install_prefix().context("locating the devkitPro toolchain prefix")?;
        let package =
            NativePackageBackend::new(prefix).context("preparing the devkitPro package backend")?;
        let toolchain = Devkitpro::discover()
            .inspect_err(|error| tracing::debug!(%error, "serving without a toolchain"))
            .ok()
            .map(|devkitpro| ToolchainBackends::from_install(&devkitpro));
        Ok(Environment { package, toolchain })
    }

    /// Set the largest size a repository database or a package may decompress to.
    pub(crate) fn set_decompressed_limit(&mut self, limit: ByteLimit) {
        self.package.set_decompressed_limit(limit);
    }

    /// Borrow the environment's capabilities for request dispatch.
    pub(crate) fn capabilities(&self) -> Capabilities<'_> {
        Capabilities {
            package: &self.package,
            toolchain: self
                .toolchain
                .as_ref()
                .map(|backends| ToolchainCapabilities {
                    toolchain: &backends.toolchain,
                    build: &backends.build,
                    packaging: &backends.packaging,
                    debug: &backends.debug,
                }),
        }
    }
}

impl ToolchainBackends {
    /// Build the toolchain-dependent backends from a discovered installation.
    fn from_install(devkitpro: &Devkitpro) -> Self {
        let toolchain = SwitchTarget::new(devkitpro);
        ToolchainBackends {
            build: NativeBuildBackend::new(devkitpro.clone(), toolchain.clone()),
            packaging: NativePackagingBackend::new(devkitpro.clone()),
            debug: NativeDebugBackend::new(devkitpro.clone()),
            toolchain,
        }
    }
}
