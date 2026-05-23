//! Project-environment loading and backend-plugin resolution.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use ccpm_backend::{BackendSet, Error as BackendError};
use ccpm_build::{BuildReport, BuildRequest, Error as BuildError};
use ccpm_core::{BackendKind, Profile};
use ccpm_plugin::{PluginStore, ProcessBackend};
use ccpm_workspace::LoadedPackage;

/// The discovered project and its connection to a backend plugin.
pub struct ProjectEnv {
    /// The project package being operated on.
    pub package: LoadedPackage,
    /// The running plugin, serving every backend capability.
    pub plugin: ProcessBackend,
}

impl ProjectEnv {
    /// Discover the project enclosing `start` and start its backend plugin.
    pub fn load(start: &Path) -> Result<Self> {
        let package = LoadedPackage::discover(start)
            .context("no ccpm project found in the current directory or any parent")?;
        let backend = package.configured_backend().unwrap_or_else(default_backend);
        let plugin = resolve_plugin(&backend)?;
        Ok(ProjectEnv { package, plugin })
    }
}

/// The backend used when a project declares none: the bundled devkitPro plugin.
pub fn default_backend() -> BackendKind {
    BackendKind::new("dkpm").expect("\"dkpm\" is a valid backend identifier")
}

/// Start the plugin named by `backend`, found beside `ccpm` or in the store.
pub fn resolve_plugin(backend: &BackendKind) -> Result<ProcessBackend> {
    let executable = plugin_executable(backend.as_str())?;
    ProcessBackend::spawn(&executable, backend.clone())
        .with_context(|| format!("starting the {backend} plugin {}", executable.display()))
}

/// Locate a plugin executable: bundled beside `ccpm`, otherwise in the store.
fn plugin_executable(name: &str) -> Result<PathBuf> {
    let bundled = bundled_plugin_path(name)?;
    if bundled.is_file() {
        return Ok(bundled);
    }
    let store = PluginStore::open_default().context("opening the plugin store")?;
    let installed = store
        .get(name)
        .with_context(|| format!("looking up the {name:?} plugin in the store"))?
        .with_context(|| format!("plugin {name:?} is not installed; run `ccpm plugin add`"))?;
    Ok(installed.executable())
}

/// The path a bundled plugin occupies beside the `ccpm` executable.
fn bundled_plugin_path(name: &str) -> Result<PathBuf> {
    let executable = std::env::current_exe().context("locating the ccpm executable")?;
    let directory = executable
        .parent()
        .context("the ccpm executable has no parent directory")?;
    Ok(directory.join(format!(
        "ccpm-plugin-{name}{}",
        std::env::consts::EXE_SUFFIX
    )))
}

/// Assemble a backend set served entirely by the plugin.
fn backend_set(plugin: &ProcessBackend) -> BackendSet {
    BackendSet::new(
        Box::new(plugin.clone()),
        Box::new(plugin.clone()),
        Box::new(plugin.clone()),
        Box::new(plugin.clone()),
    )
}

/// Run the build pipeline against the project's plugin.
///
/// A missing-packages failure is surfaced with the exact install command, so
/// the structured error the plugin reports stays useful to the user.
pub fn run_build(env: &ProjectEnv, profile: Profile) -> Result<BuildReport> {
    let backends = backend_set(&env.plugin);
    let toolchain = env
        .plugin
        .toolchain()
        .context("the devkitPro toolchain is not installed; run `ccpm toolchain install`")?;
    match ccpm_build::build(&BuildRequest {
        package: &env.package,
        profile,
        toolchain: &toolchain,
        backends: &backends,
    }) {
        Ok(report) => Ok(report),
        Err(BuildError::Backend(BackendError::MissingPackages {
            packages,
            install_command,
        })) => {
            eprintln!("error: required packages are not installed:");
            for package in &packages {
                eprintln!("  - {package}");
            }
            eprintln!("install them with:\n  {install_command}");
            bail!("missing package dependencies")
        }
        Err(other) => Err(other.into()),
    }
}
