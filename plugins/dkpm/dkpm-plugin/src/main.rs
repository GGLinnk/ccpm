//! The devkitPro plugin executable for ccpm.
//!
//! ccpm runs this binary as a child process and drives it over the plugin
//! wire protocol; the plugin serves the devkitPro native backend.

mod dispatch;
mod environment;
mod serve;

use std::io::{self, Write};
use std::process::ExitCode;

use crate::environment::Environment;

fn main() -> ExitCode {
    let environment = match Environment::discover() {
        Ok(environment) => environment,
        Err(error) => return fail(&format!("{error:#}")),
    };
    match serve::serve(io::stdin().lock(), io::stdout().lock(), &environment) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(&format!("{error:#}")),
    }
}

/// Report a fatal error to stderr and yield a failure exit code.
fn fail(message: &str) -> ExitCode {
    let _ = writeln!(io::stderr(), "ccpm-plugin-dkpm: {message}");
    ExitCode::FAILURE
}
