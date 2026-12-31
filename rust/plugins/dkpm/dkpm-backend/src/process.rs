//! Subprocess execution shared by the native backend.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ccpm_backend::{BuiltFile, Diagnostic, Error, Result};

/// The tools run for one operation, keeping what each wrote to standard error.
///
/// What succeeding tools wrote, compiler warnings among it, is the operation's diagnostics.
/// A failing tool carries in its error what it wrote, after what the earlier tools wrote.
/// Both name a tool by the file name of the program run.
#[derive(Debug, Default)]
pub(crate) struct ToolRuns {
    diagnostics: Vec<Diagnostic>,
}

impl ToolRuns {
    /// Run a tool, discarding its standard output.
    pub(crate) fn run(&mut self, command: &mut Command) -> Result<()> {
        self.output(command).map(|_| ())
    }

    /// Run a tool and return its captured standard output.
    pub(crate) fn capture(&mut self, command: &mut Command) -> Result<Vec<u8>> {
        self.output(command).map(|completed| completed.stdout)
    }

    /// The file the operation made, with what its tools reported.
    pub(crate) fn built(self, path: impl Into<PathBuf>) -> BuiltFile {
        BuiltFile {
            path: path.into(),
            diagnostics: self.diagnostics,
        }
    }

    /// What the tools reported, for an operation that makes no file.
    pub(crate) fn into_diagnostics(self) -> Vec<Diagnostic> {
        self.diagnostics
    }

    /// Run a command to completion, succeeding only on a zero exit status.
    fn output(&mut self, command: &mut Command) -> Result<Output> {
        let program = Path::new(command.get_program());
        let tool = program
            .file_stem()
            .unwrap_or(program.as_os_str())
            .to_string_lossy()
            .into_owned();
        tracing::debug!(
            tool = %tool,
            args = ?command.get_args().map(|arg| arg.to_string_lossy()).collect::<Vec<_>>(),
            "running tool",
        );
        let output = command.output().map_err(|source| Error::Io {
            source: Box::new(source),
        })?;
        let written = String::from_utf8_lossy(&output.stderr);
        if !output.status.success() {
            let mut stderr: String = self
                .diagnostics
                .iter()
                .map(|earlier| format!("{earlier}\n"))
                .collect();
            stderr.push_str(&written);
            return Err(Error::ToolFailed {
                tool,
                exit_code: output.status.code(),
                stderr,
            });
        }
        let written = written.trim_end();
        if !written.is_empty() {
            self.diagnostics.push(Diagnostic {
                tool,
                text: written.to_owned(),
            });
        }
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The name of the shell of the host.
    const SHELL: &str = if cfg!(windows) { "cmd" } else { "sh" };

    /// The command running `script` in the shell of the host.
    fn shell(script: &str) -> Command {
        let flag = if cfg!(windows) { "/C" } else { "-c" };
        let mut command = Command::new(SHELL);
        command.args([flag, script]);
        command
    }

    /// The command writing `data` to standard output and `a diagnostic` to standard error.
    fn talkative() -> Command {
        shell(if cfg!(windows) {
            "echo data& echo a diagnostic 1>&2"
        } else {
            "echo data; echo a diagnostic 1>&2"
        })
    }

    #[test]
    fn a_successful_tool_reports_what_it_wrote_to_standard_error() {
        let mut runs = ToolRuns::default();

        runs.run(&mut shell("echo unused variable 1>&2")).unwrap();

        let built = runs.built("main.o");
        assert_eq!(built.path, PathBuf::from("main.o"));
        assert_eq!(
            built.diagnostics,
            [Diagnostic {
                tool: SHELL.to_owned(),
                text: "unused variable".to_owned(),
            }],
        );
    }

    #[test]
    fn a_captured_output_holds_none_of_the_diagnostics() {
        let mut runs = ToolRuns::default();

        let captured = runs.capture(&mut talkative()).unwrap();

        assert_eq!(String::from_utf8(captured).unwrap().trim_end(), "data");
        assert_eq!(runs.into_diagnostics()[0].text, "a diagnostic");
    }

    #[test]
    fn a_silent_tool_is_not_reported() {
        let mut runs = ToolRuns::default();

        runs.run(&mut shell("exit 0")).unwrap();

        assert!(runs.into_diagnostics().is_empty());
    }

    #[test]
    fn a_failing_tool_carries_what_the_earlier_tools_reported() {
        let mut runs = ToolRuns::default();
        runs.run(&mut shell("echo early warning 1>&2")).unwrap();

        let failing = if cfg!(windows) {
            "echo late error 1>&2& exit 1"
        } else {
            "echo late error 1>&2; exit 1"
        };
        let failure = runs.run(&mut shell(failing));

        let Err(Error::ToolFailed { tool, stderr, .. }) = failure else {
            panic!("expected the tool to fail, got {failure:?}");
        };
        assert_eq!(tool, SHELL);
        let early = stderr.find("early warning").expect(&stderr);
        let late = stderr.find("late error").expect(&stderr);
        assert!(early < late, "{stderr}");
    }
}
