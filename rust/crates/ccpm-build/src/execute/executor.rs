//! Running a build graph through a build backend, wave after wave.

use std::collections::BTreeMap;
use std::fs;

use ccpm_backend::{BuildBackend, Diagnostic};
use rayon::prelude::*;

use crate::error::{Error, Result};
use crate::execute::{Execution, kept_diagnostics, staleness};
use crate::plan::{BuildGraph, BuildStep, StepAction};

/// How one step of the graph ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// Its output was already up to date.
    Current,
    /// It ran and made its output.
    Ran,
    /// It failed, or a step it needs did.
    Unmade,
}

/// Run every step of `graph` that is out of date, the steps of one wave in parallel.
///
/// A step is out of date when a step it needs ran, or when its files or inputs changed.
/// A failed step keeps the steps needing it from running, and the others still run.
/// What the tools of a step report reaches `report` as soon as the step ends.
/// An up-to-date step reports again what its tools reported when they made its output.
pub(crate) fn execute(
    graph: &BuildGraph,
    backend: &dyn BuildBackend,
    report: &(dyn Fn(&Diagnostic) + Sync),
) -> Execution {
    let mut outcomes = vec![Outcome::Current; graph.steps().len()];
    let mut failures: BTreeMap<usize, Error> = BTreeMap::new();
    let mut execution = Execution::default();

    for wave in graph.waves() {
        let mut stale: Vec<(usize, String)> = Vec::new();
        for &index in &wave {
            if graph
                .needs(index)
                .any(|need| outcomes[need] == Outcome::Unmade)
            {
                outcomes[index] = Outcome::Unmade;
                continue;
            }
            let action = &graph.steps()[index].action;
            let record = match staleness::record(action) {
                Ok(record) => record,
                Err(cause) => {
                    outcomes[index] = Outcome::Unmade;
                    failures.insert(index, failure(action, cause));
                    continue;
                }
            };
            let needed_one_ran = graph
                .needs(index)
                .any(|need| outcomes[need] == Outcome::Ran);
            if needed_one_ran || staleness::is_stale(action, &record) {
                stale.push((index, record));
            } else {
                kept_diagnostics::kept(action.output())
                    .iter()
                    .for_each(report);
            }
        }
        report_compiles(graph, &wave, &stale, &mut execution);

        let results: Vec<(usize, Result<()>)> = stale
            .par_iter()
            .map(|(index, record)| {
                let step = &graph.steps()[*index];
                let result = run(step, record, backend)
                    .map(|diagnostics| diagnostics.iter().for_each(report));
                (*index, result)
            })
            .collect();
        for (index, result) in results {
            match result {
                Ok(()) => outcomes[index] = Outcome::Ran,
                Err(cause) => {
                    outcomes[index] = Outcome::Unmade;
                    failures.insert(index, failure(&graph.steps()[index].action, cause));
                }
            }
        }
    }
    execution.unmade = graph
        .steps()
        .iter()
        .zip(&outcomes)
        .filter(|(_, outcome)| **outcome == Outcome::Unmade)
        .map(|(step, _)| step.action.output().to_path_buf())
        .collect();
    execution.failures = failures.into_values().collect();
    execution
}

/// Count and log the units of each package that a wave compiles.
fn report_compiles(
    graph: &BuildGraph,
    wave: &[usize],
    stale: &[(usize, String)],
    execution: &mut Execution,
) {
    // Package name to the units it compiles now and those up to date.
    let mut packages: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for &index in wave {
        let step = &graph.steps()[index];
        match &step.action {
            StepAction::Compile(_) => {
                let counts = packages.entry(&step.package).or_default();
                if stale
                    .binary_search_by_key(&index, |(stale_index, _)| *stale_index)
                    .is_ok()
                {
                    counts.0 += 1;
                } else {
                    counts.1 += 1;
                }
            }
            // A library with no source is reported as one that compiles no unit.
            StepAction::Archive { objects, .. } if objects.is_empty() => {
                packages.entry(&step.package).or_default();
            }
            StepAction::Embed { .. } | StepAction::Archive { .. } | StepAction::Link { .. } => {}
        }
    }
    for (package, (compiling, up_to_date)) in packages {
        tracing::info!(
            package,
            compiling,
            up_to_date,
            units = compiling + up_to_date,
            "compiling translation units",
        );
        execution.compiled += compiling;
        execution.up_to_date += up_to_date;
    }
}

/// Make the output of one step, record what made it, and return what its tools reported.
fn run(step: &BuildStep, record: &str, backend: &dyn BuildBackend) -> Result<Vec<Diagnostic>> {
    let action = &step.action;
    if let Some(directory) = action.output().parent() {
        fs::create_dir_all(directory).map_err(|source| Error::Io {
            path: directory.to_path_buf(),
            source,
        })?;
    }
    staleness::make_recorded(action, record, || {
        let built = match action {
            StepAction::Compile(unit) => {
                tracing::debug!(source = %unit.source.display(), "compiling unit");
                backend.compile(unit)?
            }
            StepAction::Embed { data_file, object } => {
                tracing::debug!(data_file = %data_file.display(), "embedding data file");
                backend.embed_data(data_file, object)?
            }
            StepAction::Archive { objects, output } => {
                tracing::info!(
                    package = %step.package,
                    archive = %output.display(),
                    objects = objects.len(),
                    "archiving",
                );
                backend.archive(objects, output)?
            }
            StepAction::Link { objects, spec } => {
                tracing::info!(
                    elf = %spec.output.display(),
                    objects = objects.len(),
                    "linking",
                );
                backend.link(objects, spec)?
            }
        };
        kept_diagnostics::keep(action.output(), &built.diagnostics)?;
        Ok(built.diagnostics)
    })
}

/// The failure of a step, naming what it was making.
fn failure(action: &StepAction, cause: Error) -> Error {
    match action {
        StepAction::Compile(unit) => {
            tracing::error!(source = %unit.source.display(), error = %cause, "unit failed to compile");
            Error::UnitFailed {
                source_file: unit.source.clone(),
                cause: Box::new(cause),
            }
        }
        StepAction::Embed { .. } | StepAction::Archive { .. } | StepAction::Link { .. } => {
            tracing::error!(output = %action.output().display(), error = %cause, "step failed");
            Error::StepFailed {
                output: action.output().to_path_buf(),
                cause: Box::new(cause),
            }
        }
    }
}
