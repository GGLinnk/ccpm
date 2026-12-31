//! The build orchestrator.

use ccpm_resolver::{ActiveFeatures, activate, check_request};

use crate::error::{Error, Result, reject_failed_steps};
use crate::lock::{LockRequest, LockTarget, LockedVersions, feature_roots, lock_project};
use crate::orchestrate::install::install_missing;
use crate::orchestrate::target_plan::TargetPlan;
use crate::orchestrate::{BuildReport, BuildRequest};

/// Build the selected packages of a project, producing the artifacts of its applications.
///
/// The build keeps the versions the lockfile locks.
/// The optional dependencies built and installed are those the requested features activate.
///
/// # Errors
///
/// A feature no selected package has, and locking, resolution and planning failures,
/// stop the build before any step runs.
/// A failed step or packaging leaves the others running, and each is reported.
pub fn build(request: &BuildRequest<'_>) -> Result<BuildReport> {
    let project = request.project;
    let _span = tracing::info_span!(
        "build",
        root = %project.root().display(),
        profile = ?request.profile,
    )
    .entered();

    // A feature is unknown only when no package of any target has it.
    let selected: Vec<_> = request
        .targets
        .iter()
        .flat_map(|build| build.packages.iter().copied())
        .collect();
    check_request(&feature_roots(&selected), request.features)?;
    // What each target build activates, from the packages selected for it.
    let activations: Vec<ActiveFeatures> = request
        .targets
        .iter()
        .map(|build| {
            let roots = feature_roots(build.packages);
            activate(&roots, &build.toolchain.target(), request.features)
        })
        .collect::<ccpm_resolver::Result<_>>()?;

    // Resolve the dependencies of the whole project and record them in its one lockfile.
    let lock_targets: Vec<LockTarget<'_>> = request
        .targets
        .iter()
        .zip(&activations)
        .map(|(build, activation)| LockTarget {
            target: build.toolchain.target(),
            packages: build.backends.package(),
            needed: Some(activation),
        })
        .collect();
    let locked = lock_project(&LockRequest {
        project,
        targets: &lock_targets,
        versions: LockedVersions::Keep,
        write: request.lock_write,
    })?;

    // Install the registry packages each target build needs that are not installed as locked.
    for ((build, resolution), activation) in request
        .targets
        .iter()
        .zip(&locked.resolutions)
        .zip(&activations)
    {
        let needed = activation.restrict(resolution);
        install_missing(build.backends.package(), &needed, request.on_replacement)?;
    }

    // Plan every target before running any, so that no plan finds half of a build made.
    let profile_config = project.effective_profile(request.profile);
    let plans: Vec<TargetPlan<'_>> = request
        .targets
        .iter()
        .zip(&activations)
        .map(|(build, activation)| {
            TargetPlan::new(project, request.profile, &profile_config, build, activation)
        })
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
