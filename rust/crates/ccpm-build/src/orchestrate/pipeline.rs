//! The build orchestrator.

use ccpm_manifest::{LockedSource, Lockfile};

use crate::error::{Error, Result, reject_failed_steps};
use crate::lock::{merge_lockfiles, resolve_project, write_lockfile};
use crate::orchestrate::target_plan::TargetPlan;
use crate::orchestrate::{BuildReport, BuildRequest};

/// Build the selected packages of a project, producing the artifacts of its applications.
///
/// # Errors
///
/// Resolution and planning failures stop the build before any step runs.
/// A failed step or packaging leaves the others running, and each is reported.
pub fn build(request: &BuildRequest<'_>) -> Result<BuildReport> {
    let project = request.project;
    let _span = tracing::info_span!(
        "build",
        root = %project.root().display(),
        profile = ?request.profile,
    )
    .entered();

    // Resolve the dependencies of the whole project and write its one lockfile.
    let locks: Vec<Lockfile> = request
        .targets
        .iter()
        .map(|build| resolve_project(project, &build.toolchain.target(), build.backends.package()))
        .collect::<Result<_>>()?;
    write_lockfile(project, &merge_lockfiles(locks.iter().cloned()))?;

    // Verify every required registry package is installed.
    for (build, lock) in request.targets.iter().zip(&locks) {
        let registry_packages: Vec<String> = lock
            .packages
            .iter()
            .filter(|locked| matches!(locked.source, LockedSource::Registry { .. }))
            .map(|locked| locked.name.clone())
            .collect();
        build
            .backends
            .package()
            .ensure_installed(&registry_packages)?;
    }

    // Plan every target before running any, so that no plan finds half of a build made.
    let profile_config = project.effective_profile(request.profile);
    let plans: Vec<TargetPlan<'_>> = request
        .targets
        .iter()
        .map(|build| TargetPlan::new(project, request.profile, &profile_config, build))
        .collect::<Result<_>>()?;
    reject_shared_outputs(&plans)?;

    let mut report = BuildReport::default();
    let mut failures = Vec::new();
    for plan in plans {
        plan.run(request, &mut report, &mut failures);
    }
    reject_failed_steps(failures)?;

    tracing::info!(
        packages = report.packages.len(),
        compiled = report.compiled,
        up_to_date = report.up_to_date,
        "build complete",
    );
    Ok(report)
}

/// Refuse two backends of one target that would each make the same file their own way.
fn reject_shared_outputs(plans: &[TargetPlan<'_>]) -> Result<()> {
    for (index, plan) in plans.iter().enumerate() {
        for other in plans[index + 1..]
            .iter()
            .filter(|other| other.target == plan.target)
        {
            if let Some(output) = plan.graph.conflicting_output(&other.graph) {
                return Err(Error::ConflictingOutput {
                    output: output.to_path_buf(),
                });
            }
        }
    }
    Ok(())
}
