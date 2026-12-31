//! The locked entries of the builds a command does not resolve.

use std::collections::BTreeSet;

use ccpm_core::{BackendKind, Target, error_chain};
use ccpm_manifest::{LockedPackage, LockedSource, Lockfile};
use ccpm_workspace::Project;

use crate::lock::project_graph::recorded_graph;

/// What `recorded` holds for the declared builds that `resolved` leaves out.
///
/// An entry is kept when such a build still depends on it, and nothing is added.
/// `live`, what the resolved builds give, supersedes an entry of a dependency recorded once.
/// A dependency recorded several times differs between builds, and keeps each.
/// When the graph of one build cannot be read, every entry is kept.
pub(super) fn retained(
    project: &Project,
    recorded: &Lockfile,
    resolved: &BTreeSet<(Target, BackendKind)>,
    live: &Lockfile,
) -> Lockfile {
    // With nothing recorded, there is nothing to keep and no graph to read.
    if recorded.packages.is_empty() {
        return Lockfile::default();
    }
    let mut needed = Vec::new();
    let mut unreadable = false;
    for (target, backend) in project.declared_builds().difference(resolved) {
        match recorded_graph(project, target, backend, recorded) {
            Ok(graph) => needed.extend(graph.packages),
            Err(cause) => {
                tracing::warn!(
                    %target,
                    %backend,
                    error = %error_chain(&cause),
                    "the dependencies of this build cannot be read, every locked entry is kept",
                );
                unreadable = true;
            }
        }
    }

    let mut packages: Vec<LockedPackage> = Vec::new();
    for entry in &recorded.packages {
        if superseded(entry, recorded, live) {
            continue;
        }
        if unreadable {
            packages.push(entry.clone());
            continue;
        }
        let mut wanted = needed
            .iter()
            .filter(|wanted| wanted.is_same_dependency(entry))
            .peekable();
        // The manifests on disk say what a path package is, the lockfile what the others are.
        if matches!(entry.source, LockedSource::Path { .. }) {
            packages.extend(wanted.cloned());
        } else if wanted.peek().is_some() {
            packages.push(entry.clone());
        }
    }
    Lockfile {
        packages,
        ..Lockfile::default()
    }
}

/// Whether `live` replaces an entry of the lockfile.
fn superseded(entry: &LockedPackage, recorded: &Lockfile, live: &Lockfile) -> bool {
    let same = |other: &&LockedPackage| other.is_same_dependency(entry);
    live.packages.iter().any(|other| same(&other))
        && recorded.packages.iter().filter(same).count() == 1
}
