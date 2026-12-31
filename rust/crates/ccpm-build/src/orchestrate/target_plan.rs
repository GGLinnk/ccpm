//! The steps of one target build, and what each selected package gets from them.

use std::path::PathBuf;

use ccpm_backend::PackageRequest;
use ccpm_core::{Profile, Target};
use ccpm_manifest::{PackageKind, ProfileConfig};
use ccpm_resolver::ActiveFeatures;
use ccpm_workspace::Project;

use crate::error::{Error, Result};
use crate::execute::execute;
use crate::orchestrate::{BuildReport, BuildRequest, BuiltPackage, TargetBuild};
use crate::plan::{BuildGraph, BuildLayout, PlanSettings, Planner};

/// One target build, planned and not yet run.
pub(super) struct TargetPlan<'a> {
    build: &'a TargetBuild<'a>,
    /// The target the toolchain builds for.
    pub target: Target,
    /// Every step of the target build.
    pub graph: BuildGraph,
    outputs: Vec<PlannedPackage>,
}

/// What the graph makes of one selected package.
enum PlannedPackage {
    /// An application, packaged once its executable is linked.
    Application(PackageRequest),
    /// A library and the static archive it is built into.
    Library { name: String, archive: PathBuf },
}

impl<'a> TargetPlan<'a> {
    /// Plan the packages of `build` into the `target` directory of the project,
    /// with the features `features` activates.
    pub(super) fn new(
        project: &Project,
        profile: Profile,
        profile_config: &ProfileConfig,
        build: &'a TargetBuild<'a>,
        features: &ActiveFeatures,
    ) -> Result<Self> {
        let target = build.toolchain.target();
        let layout = BuildLayout::new(project.root(), &target, profile);
        let mut planner = Planner::new(PlanSettings {
            target: &target,
            profile,
            profile_config,
            toolchain: build.toolchain,
            backend: build.backends.build().kind(),
            layout: &layout,
            features,
        });
        planner.spell_as(project.members().iter().map(|member| member.root()))?;
        let mut outputs = Vec::with_capacity(build.packages.len());
        for package in build.packages {
            match package.package().kind {
                PackageKind::App => {
                    outputs.push(PlannedPackage::Application(
                        planner.add_application(package)?,
                    ));
                }
                PackageKind::Lib => {
                    if let Some(archive) = planner.add_library(package)? {
                        outputs.push(PlannedPackage::Library {
                            name: package.name().to_owned(),
                            archive,
                        });
                    } else {
                        tracing::info!(
                            package = %package.name(),
                            "source-merged library, compiled as part of its consumers",
                        );
                    }
                }
            }
        }
        let graph = planner.finish();
        Ok(TargetPlan {
            build,
            target,
            graph,
            outputs,
        })
    }

    /// Run the steps, then package every application whose executable was made.
    ///
    /// What could not be made is added to `failures`, and the rest is still made.
    pub(super) fn run(
        self,
        request: &BuildRequest<'_>,
        report: &mut BuildReport,
        failures: &mut Vec<Error>,
    ) {
        let execution = execute(
            &self.graph,
            self.build.backends.build(),
            request.on_diagnostic,
        );
        report.compiled += execution.compiled;
        report.up_to_date += execution.up_to_date;
        for output in self.outputs {
            let built = match output {
                PlannedPackage::Library { name, archive } => {
                    if execution.unmade.contains(&archive) {
                        continue;
                    }
                    BuiltPackage {
                        name,
                        artifact: archive,
                        executable: None,
                    }
                }
                PlannedPackage::Application(packaging) => {
                    if execution.unmade.contains(&packaging.executable) {
                        continue;
                    }
                    match self.build.backends.packaging().package(&packaging) {
                        Ok(packaged) => {
                            packaged.diagnostics.iter().for_each(request.on_diagnostic);
                            BuiltPackage {
                                name: packaging.package_name,
                                artifact: packaged.path,
                                executable: Some(packaging.executable),
                            }
                        }
                        Err(cause) => {
                            tracing::error!(
                                package = %packaging.package_name,
                                error = %cause,
                                "packaging failed",
                            );
                            failures.push(Error::PackagingFailed {
                                package: packaging.package_name,
                                cause: Box::new(cause.into()),
                            });
                            continue;
                        }
                    }
                }
            };
            tracing::info!(
                package = %built.name,
                artifact = %built.artifact.display(),
                "package built",
            );
            report.packages.push(built);
        }
        failures.extend(execution.failures);
    }
}
