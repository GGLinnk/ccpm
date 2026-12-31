//! Project loading and backend-plugin resolution.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use ccpm_backend::{BackendSet, Error as BackendError};
use ccpm_build::{BuildReport, BuildRequest, Error as BuildError, LockWrite, TargetBuild};
use ccpm_core::{BackendKind, Profile, Target};
use ccpm_logging::LogSettings;
use ccpm_manifest::Error as ManifestError;
use ccpm_plugin::{PluginStore, ProcessBackend};
use ccpm_resolver::{Error as ResolveError, FeatureRequest};
use ccpm_toolchain::ToolchainDescription;
use ccpm_workspace::{
    Error as WorkspaceError, LoadedPackage, Project, Selection, TargetGroup, group_by_target,
};

/// The packages built for one target, and the running plugin of their backend.
pub struct PluginGroup<'a> {
    /// The packages, their target and their backend.
    pub group: TargetGroup<'a>,
    /// The running plugin, serving every backend capability.
    pub plugin: ProcessBackend,
}

/// Discover the project enclosing `start`.
pub fn discover_project(start: &Path) -> Result<Project> {
    Project::discover(start).context("loading the ccpm project")
}

/// Choose the target and backend of each selected package, and start the plugins they need.
///
/// `target_override` and `backend_override` come from `--target` and `--backend`.
/// Each falls back to the `[targets]` of the package.
/// The plugins take `log`, the log settings of this process.
pub fn connect<'a>(
    project: &'a Project,
    selection: &Selection<'_>,
    target_override: Option<&str>,
    backend_override: Option<&str>,
    log: &LogSettings,
) -> Result<Vec<PluginGroup<'a>>> {
    let target = target_override
        .map(Target::new)
        .transpose()
        .context("invalid target identifier")?;
    let backend = backend_override
        .map(BackendKind::new)
        .transpose()
        .context("invalid backend name")?;
    let selected = project.select(selection)?;
    let groups = group_by_target(&selected, target.as_ref(), backend.as_ref()).map_err(advised)?;

    // One plugin process serves every target its backend builds.
    let mut connected: Vec<PluginGroup<'a>> = Vec::with_capacity(groups.len());
    for group in groups {
        let running = connected
            .iter()
            .find(|other| other.group.backend == group.backend)
            .map(|other| other.plugin.clone());
        let plugin = match running {
            Some(plugin) => plugin,
            None => resolve_plugin(&group.backend, log)?,
        };
        plugin.require_target(&group.target)?;
        connected.push(PluginGroup { group, plugin });
    }
    Ok(connected)
}

/// A choice of packages that cannot be built, with the option that would settle it.
fn advised(error: WorkspaceError) -> anyhow::Error {
    let advice = match error {
        WorkspaceError::NoTarget { .. } => "pass --target <name>",
        WorkspaceError::TargetNotDeclared { .. } | WorkspaceError::NothingForTarget { .. } => {
            "pass a declared --target"
        }
        WorkspaceError::BackendNotCandidate { .. } => "pass a candidate --backend",
        _ => return error.into(),
    };
    anyhow::Error::new(error).context(advice)
}

/// Resolve a backend for a command that may run outside a project.
///
/// An explicit `--backend` wins.
/// Otherwise the default targets of the enclosing project supply it, when they agree.
pub fn resolve_backend(flag: Option<&str>, start: &Path) -> Result<BackendKind> {
    if let Some(name) = flag {
        return BackendKind::new(name).with_context(|| format!("invalid backend name {name:?}"));
    }
    let project = Project::discover(start).map_err(|error| {
        let advice = match error {
            WorkspaceError::ManifestNotFound { .. } => {
                "no --backend given and no ccpm project here; \
                 pass --backend <name> or run inside a project"
            }
            _ => "no --backend given, and the project that would give one cannot be loaded",
        };
        anyhow::Error::new(error).context(advice)
    })?;
    // The package of the directory, or every member at the root of a virtual workspace.
    let packages = project
        .current()
        .map_or(project.members(), std::slice::from_ref);
    let mut backends: Vec<BackendKind> = packages.iter().filter_map(default_backend).collect();
    backends.sort();
    backends.dedup();
    match backends.as_slice() {
        [backend] => Ok(backend.clone()),
        [] => {
            bail!("no --backend given and the project has no default target; pass --backend <name>")
        }
        _ => bail!(
            "no --backend given and the members build with several backends; \
             pass --backend <name>"
        ),
    }
}

/// The backend building a package's default target.
fn default_backend(package: &LoadedPackage) -> Option<BackendKind> {
    package.backend_for(package.default_target()?, None)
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

/// A failure of the lockfile with what settles it, and any other failure as it is.
pub fn advised_on_lock(error: BuildError) -> anyhow::Error {
    let advice = match &error {
        BuildError::Resolve(ResolveError::LockedPackagesUnavailable { .. }) => {
            "run `ccpm update` to move ccpm.lock to what the package source offers; \
             a package it no longer offers has to leave ccpm.toml"
        }
        BuildError::LockfileMissing { .. } | BuildError::LockfileOutdated { .. } => {
            "`--locked` forbids any change to ccpm.lock; run without it, then commit the file"
        }
        BuildError::UnreadableLockfile {
            source: ManifestError::UnsupportedLockfileVersion { .. },
        } => "use the ccpm release that wrote ccpm.lock",
        BuildError::UnreadableLockfile { .. } => {
            "repair ccpm.lock, or delete it and run `ccpm update`"
        }
        _ => return error.into(),
    };
    anyhow::Error::new(error).context(advice)
}

/// Run the build pipeline against the plugins of the selected packages.
///
/// A missing-packages failure is surfaced with the exact install command.
/// The structured error the plugin reports so stays useful to the user.
pub fn run_build(
    project: &Project,
    connected: &[PluginGroup<'_>],
    profile: Profile,
    lock_write: LockWrite,
    features: &FeatureRequest,
) -> Result<BuildReport> {
    let toolchains: Vec<ToolchainDescription> = connected
        .iter()
        .map(|built| require_toolchain(&built.plugin, &built.group.target))
        .collect::<Result<_>>()?;
    let backends: Vec<BackendSet> = connected
        .iter()
        .map(|built| backend_set(&built.plugin))
        .collect();
    let targets: Vec<TargetBuild<'_>> = connected
        .iter()
        .zip(&toolchains)
        .zip(&backends)
        .map(|((built, toolchain), backends)| TargetBuild {
            toolchain,
            backends,
            packages: &built.group.packages,
        })
        .collect();
    match ccpm_build::build(&BuildRequest {
        project,
        profile,
        targets: &targets,
        features,
        lock_write,
        on_diagnostic: &|diagnostic| eprintln!("{diagnostic}"),
        on_replacement: &|replacement| eprintln!("warning: {replacement}"),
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
        Err(other) => Err(advised_on_lock(other)),
    }
}
