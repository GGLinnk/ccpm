//! Subprocess execution shared by the native backend.

use std::process::{Command, Output};

use ccpm_backend::{Error, Result};

/// Run a command to completion, succeeding only on a zero exit status.
///
/// What a successful run writes to standard error, compiler warnings among it, is logged.
/// A failed run carries it in the error.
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
        report_diagnostics(&output.stderr, tool);
        Ok(output)
    } else {
        Err(Error::ToolFailed {
            tool: tool.to_owned(),
            exit_code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

/// Log what a tool that succeeded wrote to standard error.
fn report_diagnostics(stderr: &[u8], tool: &str) {
    let diagnostics = String::from_utf8_lossy(stderr);
    let diagnostics = diagnostics.trim_end();
    if !diagnostics.is_empty() {
        tracing::warn!(tool, "the tool succeeded and reported:\n{diagnostics}");
    }
}

/// Run a tool, discarding its standard output.
pub(crate) fn run(command: &mut Command, tool: &str) -> Result<()> {
    output(command, tool).map(|_| ())
}

/// Run a tool and return its captured standard output.
pub(crate) fn capture(command: &mut Command, tool: &str) -> Result<Vec<u8>> {
    output(command, tool).map(|completed| completed.stdout)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use tempfile::NamedTempFile;
    use tracing::Level;

    use super::*;

    /// The command running `script` in the shell of the host.
    fn shell(script: &str) -> Command {
        let (program, flag) = if cfg!(windows) {
            ("cmd", "/C")
        } else {
            ("sh", "-c")
        };
        let mut command = Command::new(program);
        command.args([flag, script]);
        command
    }

    /// The records at `WARN` and above that `body` writes.
    fn warnings(body: impl FnOnce()) -> String {
        let log = NamedTempFile::new().unwrap();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(Level::WARN)
            .with_ansi(false)
            .with_writer(Arc::new(log.reopen().unwrap()))
            .finish();
        tracing::subscriber::with_default(subscriber, body);
        fs::read_to_string(log.path()).unwrap()
    }

    #[test]
    fn a_successful_tool_reports_what_it_wrote_to_standard_error() {
        let log = warnings(|| {
            run(&mut shell("echo unused variable 1>&2"), "a-compiler").unwrap();
        });

        assert!(log.contains("unused variable"), "{log}");
        assert!(log.contains("a-compiler"), "{log}");
    }

    #[test]
    fn a_captured_output_holds_none_of_the_diagnostics() {
        let script = if cfg!(windows) {
            "echo data& echo a diagnostic 1>&2"
        } else {
            "echo data; echo a diagnostic 1>&2"
        };
        let mut captured = Vec::new();

        let log = warnings(|| captured = capture(&mut shell(script), "a-converter").unwrap());

        assert_eq!(String::from_utf8(captured).unwrap().trim_end(), "data");
        assert!(log.contains("a diagnostic"), "{log}");
    }

    #[test]
    fn a_silent_tool_is_not_reported() {
        let log = warnings(|| run(&mut shell("exit 0"), "a-compiler").unwrap());

        assert!(log.is_empty(), "{log}");
    }
}
