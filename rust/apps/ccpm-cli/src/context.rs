//! Project-environment loading and backend-plugin resolution.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use ccpm_backend::{BackendSet, Error as BackendError};
use ccpm_build::{BuildReport, BuildRequest, Error as BuildError};
use ccpm_core::{BackendKind, Profile, Target};
use ccpm_logging::LogSettings;
use ccpm_plugin::{PluginStore, ProcessBackend};
use ccpm_toolchain::ToolchainDescription;
use ccpm_workspace::LoadedPackage;

/// The discovered project and its connection to a backend plugin.
pub struct ProjectEnv {
    /// The project package being operated on.
    pub package: LoadedPackage,
    /// The target operated on, one the plugin declares.
    pub target: Target,
    /// The running plugin, serving every backend capability.
    pub plugin: ProcessBackend,
}

impl ProjectEnv {
    /// Discover the project enclosing `start`, choose the target and its
    /// backend, and start that backend's plugin.
    ///
    /// `target_override` and `backend_override` come from `--target` and
    /// `--backend`; each falls back to the manifest's `[targets]` declaration.
    /// The plugin takes `log`, the log settings of this process.
    pub fn load(
        start: &Path,
        target_override: Option<&str>,
        backend_override: Option<&str>,
        log: &LogSettings,
    ) -> Result<Self> {
        let package = LoadedPackage::discover(start)
            .context("no ccpm project found in the current directory or any parent")?;
        let target = select_target(&package, target_override)?;
        let backend = select_backend(&package, &target, backend_override)?;
        let plugin = resolve_plugin(&backend, log)?;
        plugin.require_target(&target)?;
        Ok(ProjectEnv {
            package,
            target,
            plugin,
        })
    }
}

/// Choose the target to build: the `--target` value, or the manifest's
/// default. The target must be declared in `[targets]`.
fn select_target(package: &LoadedPackage, override_id: Option<&str>) -> Result<Target> {
    let target = match override_id {
        Some(id) => Target::new(id).context("invalid target identifier")?,
        None => package.default_target().cloned().context(
            "no target to build; declare one in [targets] (mark it `default = true` \
             when there are several) or pass --target <name>",
        )?,
    };
    if package.targets().get(&target).is_none() {
        bail!("target {target} is not declared in [targets]; pass a declared --target");
    }
    Ok(target)
}

/// Choose the backend for `target`: the `--backend` value if it is one of the
/// target's candidates, otherwise the target's first candidate.
fn select_backend(
    package: &LoadedPackage,
    target: &Target,
    override_id: Option<&str>,
) -> Result<BackendKind> {
    let override_kind = override_id
        .map(BackendKind::new)
        .transpose()
        .context("invalid backend name")?;
    package
        .backend_for(target, override_kind.as_ref())
        .with_context(|| match override_id {
            Some(id) => format!("backend {id:?} is not a candidate for target {target}"),
            None => format!("target {target} declares no backend in [targets]"),
        })
}

/// Resolve a backend for a command that may run outside a project.
///
/// An explicit `--backend` wins; otherwise the enclosing project's default
/// target supplies it. With neither, there is no plugin to talk to.
pub fn resolve_backend(flag: Option<&str>, start: &Path) -> Result<BackendKind> {
    if let Some(name) = flag {
        return BackendKind::new(name).with_context(|| format!("invalid backend name {name:?}"));
    }
    let package = LoadedPackage::discover(start).context(
        "no --backend given and no ccpm project here; \
         pass --backend <name> or run inside a project",
    )?;
    let target = package.default_target().cloned().context(
        "no --backend given and the project has no default target; pass --backend <name>",
    )?;
    package
        .backend_for(&target, None)
        .with_context(|| format!("the project's target {target} declares no backend"))
}

/// Start the plugin named by `backend`, found beside `ccpm` or in the store.
pub fn resolve_plugin(backend: &BackendKind, log: &LogSettings) -> Result<ProcessBackend> {
    let executable = plugin_executable(backend.as_str())?;
    ProcessBackend::spawn(&executable, backend.clone(), log.clone())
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

/// The plugin's toolchain for `target`, or why there is none to use.
pub fn require_toolchain(plugin: &ProcessBackend, target: &Target) -> Result<ToolchainDescription> {
    plugin.require_toolchain(target).map_err(|error| {
        let advice = match error {
            BackendError::ToolchainNotInstalled => "run `ccpm toolchain install` first",
            _ => "the plugin could not describe its toolchain",
        };
        anyhow::Error::new(error).context(advice)
    })
}

/// Run the build pipeline against the project's plugin.
///
/// A missing-packages failure is surfaced with the exact install command, so
/// the structured error the plugin reports stays useful to the user.
pub fn run_build(env: &ProjectEnv, profile: Profile) -> Result<BuildReport> {
    let backends = backend_set(&env.plugin);
    let toolchain = require_toolchain(&env.plugin, &env.target)?;
    match ccpm_build::build(&BuildRequest {
        package: &env.package,
        profile,
        toolchain: &toolchain,
        backends: &backends,
        on_diagnostic: &|diagnostic| eprintln!("{diagnostic}"),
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
