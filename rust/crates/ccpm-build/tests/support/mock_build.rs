//! A build backend recording each request into the output it produces.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use ccpm_backend::{
    BuildBackend, CompileUnit, Error as BackendError, LinkSpec, Result as BackendResult,
};
use ccpm_core::BackendKind;

use super::{COMPILE_ERROR, PARTIAL_OUTPUT, Stage};

/// A build backend that records each request into the output it produces.
pub(super) struct MockBuild {
    pub(super) link_fails: Arc<AtomicBool>,
    pub(super) interrupted: Arc<Mutex<Option<Stage>>>,
}

impl MockBuild {
    /// Leave a partial `output` and fail, when `stage` is the interrupted one.
    fn interruption(&self, stage: Stage, output: &Path) -> BackendResult<()> {
        if *self.interrupted.lock().unwrap() != Some(stage) {
            return Ok(());
        }
        fs::write(output, PARTIAL_OUTPUT).unwrap();
        Err(tool_failure("interrupted"))
    }
}

impl BuildBackend for MockBuild {
    fn kind(&self) -> BackendKind {
        BackendKind::native()
    }

    fn compile(&self, unit: &CompileUnit) -> BackendResult<PathBuf> {
        if fs::read_to_string(&unit.source)
            .unwrap()
            .contains(COMPILE_ERROR)
        {
            return Err(tool_failure("cc"));
        }
        self.interruption(Stage::Compile, &unit.object)?;
        let includes = unit
            .include_dirs
            .iter()
            .map(|dir| format!("include:{}", dir.display()));
        let defines = unit.defines.iter().map(|define| format!("define:{define}"));
        let lines: Vec<String> = includes.chain(defines).collect();
        // Like a compiler, the mock does not create the object's directory.
        fs::write(&unit.object, lines.join("\n")).unwrap();
        Ok(unit.object.clone())
    }

    fn archive(&self, objects: &[PathBuf], output: &Path) -> BackendResult<PathBuf> {
        self.interruption(Stage::Archive, output)?;
        let members: Vec<String> = objects
            .iter()
            .map(|object| object.display().to_string())
            .collect();
        fs::write(output, members.join("\n")).unwrap();
        Ok(output.to_path_buf())
    }

    fn link(&self, objects: &[PathBuf], spec: &LinkSpec) -> BackendResult<PathBuf> {
        if self.link_fails.load(Ordering::SeqCst) {
            return Err(tool_failure("ld"));
        }
        self.interruption(Stage::Link, &spec.output)?;
        let driver = if spec.link_with_cxx { "cxx" } else { "c" };
        let mut lines = vec![format!("driver:{driver}")];
        lines.extend(
            objects
                .iter()
                .map(|object| format!("object:{}", object.display())),
        );
        lines.extend(
            spec.archives
                .iter()
                .map(|archive| format!("archive:{}", archive.display())),
        );
        lines.extend(
            spec.libraries
                .iter()
                .map(|library| format!("library:{library}")),
        );
        fs::write(&spec.output, lines.join("\n")).unwrap();
        Ok(spec.output.clone())
    }

    fn embed_data(&self, data_file: &Path, object: &Path) -> BackendResult<PathBuf> {
        fs::write(object, fs::read(data_file).unwrap()).unwrap();
        Ok(object.to_path_buf())
    }
}

/// A tool that exited unsuccessfully.
fn tool_failure(tool: &str) -> BackendError {
    BackendError::ToolFailed {
        tool: tool.to_owned(),
        exit_code: Some(1),
        stderr: String::new(),
    }
}
