//! Native debug backend.

use std::path::Path;
use std::process::Command;

use ccpm_backend::{DebugBackend, Error, Result};
use ccpm_core::BackendKind;
use dkpm_toolchain::Devkitpro;

use crate::process::ToolRuns;

/// Deploys NRO artifacts to a device with the devkitPro NetLoader client.
#[derive(Debug, Clone)]
pub struct NativeDebugBackend {
    devkitpro: Devkitpro,
}

impl NativeDebugBackend {
    /// Create a debug backend for a devkitPro installation.
    pub fn new(devkitpro: Devkitpro) -> Self {
        NativeDebugBackend { devkitpro }
    }

    /// Build the `nxlink` deploy command line.
    fn deploy_command(&self, nro: &Path, host: Option<&str>) -> Command {
        let mut command = Command::new(self.devkitpro.tool("nxlink"));
        if let Some(host) = host {
            command.arg("-a").arg(host);
        }
        command.arg(nro);
        self.devkitpro.apply_env(&mut command);
        command
    }
}

impl DebugBackend for NativeDebugBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::native()
    }

    fn deploy(&self, nro: &Path, host: Option<&str>) -> Result<()> {
        let mut runs = ToolRuns::default();
        runs.run(&mut self.deploy_command(nro, host), "nxlink")?;
        // A deployment answers with no file that could carry what it reported.
        for diagnostic in runs.into_diagnostics() {
            tracing::warn!("{diagnostic}");
        }
        Ok(())
    }

    fn attach_gdb(&self, _nro: &Path) -> Result<()> {
        Err(Error::BackendUnsupported {
            backend: BackendKind::native(),
            capability: "attach_gdb",
        })
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn backend() -> (TempDir, NativeDebugBackend) {
        let temp = TempDir::new().unwrap();
        let backend = NativeDebugBackend::new(Devkitpro::from_root(temp.path()).unwrap());
        (temp, backend)
    }

    fn args(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn deploy_command_addresses_a_host_when_given() {
        let (_temp, backend) = backend();
        assert!(
            !args(&backend.deploy_command(Path::new("app.nro"), None)).contains(&"-a".to_owned())
        );

        let addressed = backend.deploy_command(Path::new("app.nro"), Some("192.168.0.10"));
        let args = args(&addressed);
        assert!(args.contains(&"-a".to_owned()));
        assert!(args.contains(&"192.168.0.10".to_owned()));
    }

    #[test]
    fn gdb_attach_is_unsupported_in_m1() {
        let (_temp, backend) = backend();
        assert!(matches!(
            backend.attach_gdb(Path::new("app.nro")),
            Err(Error::BackendUnsupported { .. }),
        ));
    }
}
