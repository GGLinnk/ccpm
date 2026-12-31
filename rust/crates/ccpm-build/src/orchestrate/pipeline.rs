//! The build orchestrator.

use ccpm_manifest::LockedSource;

use crate::error::Result;
use crate::execute::execute;
use crate::orchestrate::{BuildReport, BuildRequest};
use crate::plan::{BuildLayout, PlanSettings, Planner, application_package};

/// Build an application package end to end, producing its packaged artifact.
pub fn build(request: &BuildRequest<'_>) -> Result<BuildReport> {
    let manifest = request.package.manifest();
    let app_dir = request.package.root();
    let package = application_package(request.package)?;

    let _span =
        tracing::info_span!("build", package = %package.name, profile = ?request.profile).entered();

    // Resolve dependencies and write the lockfile.
    let build_target = request.toolchain.target();
    let lockfile =
        ccpm_resolver::resolve(manifest, app_dir, &build_target, request.backends.package())?;
    lockfile.write_to_path(app_dir.join("ccpm.lock"))?;

    // Verify every required registry package is installed.
    let registry_packages: Vec<String> = lockfile
        .packages
        .iter()
        .filter(|locked| matches!(locked.source, LockedSource::Registry { .. }))
        .map(|locked| locked.name.clone())
        .collect();
    request
        .backends
        .package()
        .ensure_installed(&registry_packages)?;

    let layout = BuildLayout::new(app_dir, &build_target, request.profile);
    let profile_config = request.package.effective_profile(request.profile);
    let mut planner = Planner::new(PlanSettings {
        target: &build_target,
        profile: request.profile,
        profile_config: &profile_config,
        toolchain: request.toolchain,
        backend: request.backends.build().kind(),
        layout: &layout,
    });
    let packaging = planner.add_application(request.package)?;
    let execution = execute(
        &planner.finish(),
        request.backends.build(),
        request.on_diagnostic,
    )?;

    // Package the linked executable into the target's final artifact.
    let packaged = request.backends.packaging().package(&packaging)?;
    packaged.diagnostics.iter().for_each(request.on_diagnostic);
    let artifact = packaged.path;

    tracing::info!(
        artifact = %artifact.display(),
        compiled = execution.compiled,
        up_to_date = execution.up_to_date,
        "build complete",
    );
    Ok(BuildReport {
        artifact,
        elf: packaging.executable,
        compiled: execution.compiled,
        up_to_date: execution.up_to_date,
    })
}
