//! What one step of a build does.

use std::iter;
use std::path::{Path, PathBuf};

use ccpm_backend::{CompileUnit, LinkSpec};

/// What one step of a build does, naming every file of the build it reads and the one it makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StepAction {
    /// Compile one source file.
    Compile(CompileUnit),
    /// Embed one data file as an object.
    Embed {
        /// The data file.
        data_file: PathBuf,
        /// The object to make.
        object: PathBuf,
    },
    /// Archive objects into a static library.
    Archive {
        /// The members of the library.
        objects: Vec<PathBuf>,
        /// The library to make.
        output: PathBuf,
    },
    /// Link objects and archives into an executable.
    Link {
        /// The objects to link.
        objects: Vec<PathBuf>,
        /// The other inputs of the link, and the executable to make.
        spec: LinkSpec,
    },
}

impl StepAction {
    /// The file the step makes.
    pub(crate) fn output(&self) -> &Path {
        match self {
            StepAction::Compile(unit) => &unit.object,
            StepAction::Embed { object, .. } => object,
            StepAction::Archive { output, .. } => output,
            StepAction::Link { spec, .. } => &spec.output,
        }
    }

    /// The files the step is given, headers and system libraries excluded.
    pub(crate) fn inputs(&self) -> Box<dyn Iterator<Item = &Path> + '_> {
        match self {
            StepAction::Compile(unit) => Box::new(iter::once(unit.source.as_path())),
            StepAction::Embed { data_file, .. } => Box::new(iter::once(data_file.as_path())),
            StepAction::Archive { objects, .. } => Box::new(objects.iter().map(PathBuf::as_path)),
            StepAction::Link { objects, spec } => {
                Box::new(objects.iter().chain(&spec.archives).map(PathBuf::as_path))
            }
        }
    }

    /// The make-style file listing the headers the step read, once it has run.
    pub(crate) fn depfile(&self) -> Option<PathBuf> {
        match self {
            // The compiler names it after the object it is told to write.
            StepAction::Compile(unit) => Some(unit.object.with_extension("d")),
            StepAction::Embed { .. } | StepAction::Archive { .. } | StepAction::Link { .. } => None,
        }
    }
}
