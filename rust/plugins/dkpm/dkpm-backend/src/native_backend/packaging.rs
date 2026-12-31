//! Native packaging backend.

use std::path::{Path, PathBuf};
use std::process::Command;

use ccpm_backend::{AppMetadata, BuiltFile, PackageRequest, PackagingBackend, Result};
use ccpm_core::BackendKind;
use dkpm_toolchain::{Devkitpro, SwitchTarget};

use crate::process::ToolRuns;

/// Produces Switch NRO artifacts with devkitPro tools.
#[derive(Debug, Clone)]
pub struct NativePackagingBackend {
    devkitpro: Devkitpro,
}

impl NativePackagingBackend {
    /// Create a packaging backend for a devkitPro installation.
    pub fn new(devkitpro: Devkitpro) -> Self {
        NativePackagingBackend { devkitpro }
    }

    /// Build the `nacptool` command line.
    fn nacp_command(&self, metadata: &AppMetadata, output: &Path) -> Command {
        let mut command = Command::new(self.devkitpro.tool("nacptool"));
        command
            .arg("--create")
            .arg(&metadata.title)
            .arg(&metadata.author)
            .arg(&metadata.version)
            .arg(output);
        self.devkitpro.apply_env(&mut command);
        command
    }

    /// Build the `build_romfs` command line.
    fn romfs_command(&self, romfs_dir: &Path, output: &Path) -> Command {
        let mut command = Command::new(self.devkitpro.tool("build_romfs"));
        command.arg(romfs_dir).arg(output);
        self.devkitpro.apply_env(&mut command);
        command
    }

    /// The file of `extension` made on the way to the artifact of a package.
    ///
    /// Packages share their output directory, so each file is named after its package.
    fn intermediate(request: &PackageRequest, extension: &str) -> PathBuf {
        request
            .output_dir
            .join(format!("{}.{extension}", request.package_name))
    }

    /// Build the `elf2nro` command line.
    fn nro_command(
        &self,
        executable: &Path,
        artifact: &Path,
        icon: &Path,
        nacp: &Path,
        romfs: Option<&Path>,
    ) -> Command {
        let mut command = Command::new(self.devkitpro.tool("elf2nro"));
        command
            .arg(executable)
            .arg(artifact)
            .arg(format!("--icon={}", icon.display()))
            .arg(format!("--nacp={}", nacp.display()));
        if let Some(romfs) = romfs {
            command.arg(format!("--romfs={}", romfs.display()));
        }
        self.devkitpro.apply_env(&mut command);
        command
    }
}

impl PackagingBackend for NativePackagingBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::native()
    }

    fn package(&self, request: &PackageRequest) -> Result<BuiltFile> {
        let mut runs = ToolRuns::default();
        // Write the NACP metadata blob.
        let nacp = Self::intermediate(request, "nacp");
        runs.run(&mut self.nacp_command(&request.metadata, &nacp), "nacptool")?;

        // Build the romfs image when the package ships a bundle directory.
        let romfs = match &request.bundle_dir {
            Some(bundle_dir) => {
                let image = Self::intermediate(request, "romfs");
                runs.run(&mut self.romfs_command(bundle_dir, &image), "build_romfs")?;
                Some(image)
            }
            None => None,
        };

        // Assemble the NRO, defaulting an unset icon to the libnx icon.
        let icon = request
            .icon
            .clone()
            .unwrap_or_else(|| SwitchTarget::new(&self.devkitpro).default_icon());
        let artifact = Self::intermediate(request, "nro");
        runs.run(
            &mut self.nro_command(
                &request.executable,
                &artifact,
                &icon,
                &nacp,
                romfs.as_deref(),
            ),
            "elf2nro",
        )?;
        Ok(runs.built(artifact))
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn backend() -> (TempDir, NativePackagingBackend) {
        let temp = TempDir::new().unwrap();
        let devkitpro = Devkitpro::from_root(temp.path()).unwrap();
        (temp, NativePackagingBackend::new(devkitpro))
    }

    fn args(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn nacp_command_passes_create_metadata() {
        let (_temp, backend) = backend();
        let metadata = AppMetadata {
            title: "NX Diag".to_owned(),
            author: "GGLinnk".to_owned(),
            version: "1.0.0".to_owned(),
        };
        let command = backend.nacp_command(&metadata, Path::new("app.nacp"));

        assert!(command.get_program().to_string_lossy().contains("nacptool"));
        let args = args(&command);
        assert_eq!(args.first().map(String::as_str), Some("--create"));
        assert!(args.contains(&"NX Diag".to_owned()));
    }

    #[test]
    fn two_packages_of_one_output_directory_make_no_common_file() {
        let request = |package_name: &str| PackageRequest {
            executable: PathBuf::from("app.elf"),
            output_dir: PathBuf::from("target"),
            package_name: package_name.to_owned(),
            metadata: AppMetadata {
                title: String::new(),
                author: String::new(),
                version: String::new(),
            },
            icon: None,
            bundle_dir: None,
        };

        for extension in ["nacp", "romfs", "nro"] {
            assert_ne!(
                NativePackagingBackend::intermediate(&request("one"), extension),
                NativePackagingBackend::intermediate(&request("two"), extension),
            );
        }
    }

    #[test]
    fn nro_command_includes_romfs_only_when_present() {
        let (_temp, backend) = backend();
        let without_romfs = backend.nro_command(
            Path::new("app.elf"),
            Path::new("app.nro"),
            Path::new("icon.jpg"),
            Path::new("app.nacp"),
            None,
        );
        assert!(
            !args(&without_romfs)
                .iter()
                .any(|arg| arg.starts_with("--romfs="))
        );

        let with_romfs = backend.nro_command(
            Path::new("app.elf"),
            Path::new("app.nro"),
            Path::new("icon.jpg"),
            Path::new("app.nacp"),
            Some(Path::new("romfs.bin")),
        );
        assert!(
            args(&with_romfs)
                .iter()
                .any(|arg| arg.starts_with("--romfs="))
        );
    }
}
