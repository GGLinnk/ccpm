//! The steps of a build and the order their files impose.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::plan::BuildStep;

/// The steps of a build, each after those making its inputs, each output made by one step.
#[derive(Debug, Default)]
pub(crate) struct BuildGraph {
    steps: Vec<BuildStep>,
    /// Output path to the index of the step making it.
    producers: BTreeMap<PathBuf, usize>,
}

impl BuildGraph {
    /// Add a step, after the steps making its inputs.
    ///
    /// A step equal to one already there is that step, as a library two applications use.
    ///
    /// # Errors
    ///
    /// [`Error::ConflictingOutput`] when a different step already makes the same file.
    pub(crate) fn add(&mut self, step: BuildStep) -> Result<()> {
        match self.producers.entry(step.action.output().to_path_buf()) {
            Entry::Vacant(entry) => {
                entry.insert(self.steps.len());
                self.steps.push(step);
                Ok(())
            }
            Entry::Occupied(entry) if self.steps[*entry.get()].action == step.action => Ok(()),
            Entry::Occupied(entry) => Err(Error::ConflictingOutput {
                output: entry.key().clone(),
            }),
        }
    }

    /// A file that this graph and `other` each make by a different step.
    pub(crate) fn conflicting_output(&self, other: &BuildGraph) -> Option<&Path> {
        self.producers
            .iter()
            .find(|(output, index)| {
                other
                    .producers
                    .get(*output)
                    .is_some_and(|theirs| other.steps[*theirs].action != self.steps[**index].action)
            })
            .map(|(output, _)| output.as_path())
    }

    /// Every step, in an order that runs each after those it needs.
    pub(crate) fn steps(&self) -> &[BuildStep] {
        &self.steps
    }

    /// The indices of the earlier steps making the inputs of the step at `index`.
    pub(crate) fn needs(&self, index: usize) -> impl Iterator<Item = usize> {
        self.steps[index]
            .action
            .inputs()
            .filter_map(|input| self.producers.get(input).copied())
            .filter(move |producer| *producer < index)
    }

    /// The steps in groups, each needing only steps of earlier groups.
    ///
    /// The steps of one group may run at the same time.
    pub(crate) fn waves(&self) -> Vec<Vec<usize>> {
        let mut waves: Vec<Vec<usize>> = Vec::new();
        let mut wave_of = Vec::with_capacity(self.steps.len());
        for index in 0..self.steps.len() {
            let wave = self
                .needs(index)
                .map(|need| wave_of[need] + 1)
                .max()
                .unwrap_or(0);
            wave_of.push(wave);
            if wave == waves.len() {
                waves.push(Vec::new());
            }
            waves[wave].push(index);
        }
        waves
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ccpm_backend::LinkSpec;

    use super::*;
    use crate::plan::StepAction;

    fn archive(output: &str, objects: &[&str]) -> BuildStep {
        BuildStep {
            package: "shared".to_owned(),
            action: StepAction::Archive {
                objects: objects.iter().map(PathBuf::from).collect(),
                output: PathBuf::from(output),
            },
        }
    }

    fn embed(data_file: &str, object: &str) -> BuildStep {
        BuildStep {
            package: "app".to_owned(),
            action: StepAction::Embed {
                data_file: PathBuf::from(data_file),
                object: PathBuf::from(object),
            },
        }
    }

    #[test]
    fn a_step_added_twice_is_one_step() {
        let mut graph = BuildGraph::default();
        graph.add(archive("libshared.a", &["a.o"])).unwrap();
        graph.add(archive("libshared.a", &["a.o"])).unwrap();

        assert_eq!(graph.steps().len(), 1);
    }

    #[test]
    fn two_different_steps_making_one_file_are_refused() {
        let mut graph = BuildGraph::default();
        graph.add(archive("libshared.a", &["a.o"])).unwrap();

        let error = graph.add(archive("libshared.a", &["b.o"])).unwrap_err();

        assert!(matches!(
            error,
            Error::ConflictingOutput { output } if output == Path::new("libshared.a"),
        ));
    }

    #[test]
    fn a_step_reading_what_a_later_step_makes_does_not_wait_for_it() {
        let mut graph = BuildGraph::default();
        // A data directory holding an output of the build reads the file left there.
        graph.add(embed("app.elf", "app.elf.o")).unwrap();
        graph.add(archive("app.elf", &["app.elf.o"])).unwrap();

        assert_eq!(graph.waves(), [vec![0], vec![1]]);
    }

    #[test]
    fn a_step_comes_in_a_later_wave_than_the_steps_making_its_inputs() {
        let mut graph = BuildGraph::default();
        graph.add(embed("blob.bin", "blob.o")).unwrap();
        graph.add(archive("libshared.a", &["blob.o"])).unwrap();
        graph.add(embed("other.bin", "other.o")).unwrap();
        graph
            .add(BuildStep {
                package: "app".to_owned(),
                action: StepAction::Link {
                    objects: vec![PathBuf::from("other.o")],
                    spec: LinkSpec {
                        output: PathBuf::from("app.elf"),
                        library_dirs: Vec::new(),
                        libraries: Vec::new(),
                        archives: vec![PathBuf::from("libshared.a")],
                        flags: Vec::new(),
                        link_with_cxx: false,
                    },
                },
            })
            .unwrap();

        assert_eq!(graph.waves(), [vec![0, 2], vec![1], vec![3]]);
    }
}
