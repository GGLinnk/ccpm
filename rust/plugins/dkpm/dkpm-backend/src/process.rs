//! Subprocess execution shared by the native backend.

use std::process::{Command, Output};

use ccpm_backend::{Error, Result};

/// Run a command to completion, succeeding only on a zero exit status.
fn output(command: &mut Command, tool: &str) -> Result<Output> {
    tracing::debug!(
        tool,
        args = ?command.get_args().map(|arg| arg.to_string_lossy()).collect::<Vec<_>>(),
        "running tool",
    );
    let output = command.output().map_err(|source| Error::Io {
        source: Box::new(source),
    })?;
    if output.status.success() {
        Ok(output)
    } else {
        Err(Error::ToolFailed {
            tool: tool.to_owned(),
            exit_code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

/// Run a tool, discarding its output.
pub(crate) fn run(command: &mut Command, tool: &str) -> Result<()> {
    output(command, tool).map(|_| ())
}

/// Run a tool and return its captured standard output.
pub(crate) fn capture(command: &mut Command, tool: &str) -> Result<Vec<u8>> {
    output(command, tool).map(|completed| completed.stdout)
}
