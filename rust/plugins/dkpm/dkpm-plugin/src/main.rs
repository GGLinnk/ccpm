//! The devkitPro plugin executable for ccpm.
//!
//! ccpm runs this binary as a child process and drives it over the plugin
//! wire protocol; the plugin serves the devkitPro native backend.

mod dispatch;
mod environment;
mod serve;
mod targets;

use std::io::{self, Write};
use std::process::ExitCode;

use ccpm_http::{ByteLimit, DEFAULT_DECOMPRESSED_LIMIT};
use ccpm_logging::{LogFormat, LogSettings};
use clap::Parser;

use crate::environment::Environment;

/// The settings of the plugin, which ccpm starts without arguments.
#[derive(Parser)]
#[command(name = "ccpm-plugin-dkpm", version, about)]
struct Cli {
    /// The largest size, in bytes, a repository database or a package may decompress to.
    #[arg(
        long,
        env = "CCPM_PLUGIN_DKPM_MAX_DECOMPRESSED_BYTES",
        default_value_t = DEFAULT_DECOMPRESSED_LIMIT.bytes(),
    )]
    max_decompressed_bytes: u64,
    /// The log filter: a level such as `info`, or a target directive such as `ccpm_pacman=debug`.
    /// Defaults to the filter of ccpm.
    #[arg(long, env = "CCPM_PLUGIN_DKPM_LOG")]
    log_level: Option<String>,
    /// How log records are rendered on standard error; defaults to the format of ccpm.
    #[arg(long, env = "CCPM_PLUGIN_DKPM_LOG_FORMAT")]
    log_format: Option<LogFormat>,
}

impl Cli {
    /// The log settings of the plugin's own options, and those of the host where it has none.
    fn log_settings(&self, host: Option<LogSettings>) -> LogSettings {
        let host = host.unwrap_or_default();
        LogSettings {
            filter: self.log_level.clone().unwrap_or(host.filter),
            format: self.log_format.unwrap_or(host.format),
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let mut input = io::stdin().lock();
    // The handshake carries the log settings of the host, so it is read before the log stream exists.
    let hello = match serve::read_hello(&mut input) {
        Ok(hello) => hello,
        Err(error) => return fail(&format!("{error:#}")),
    };
    let log = cli.log_settings(hello.log);
    // Standard output carries the protocol: the subscriber writes to standard error only.
    if let Err(error) = ccpm_logging::init(&log.filter, log.format) {
        return fail(&format!("{:#}", anyhow::Error::new(error)));
    }
    tracing::debug!(
        version = env!("CARGO_PKG_VERSION"),
        "ccpm-plugin-dkpm started"
    );
    let mut environment = match Environment::discover() {
        Ok(environment) => environment,
        Err(error) => return fail(&format!("{error:#}")),
    };
    environment.set_decompressed_limit(ByteLimit::new(cli.max_decompressed_bytes));
    match serve::serve(input, io::stdout().lock(), &environment) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(&format!("{error:#}")),
    }
}

/// Report a fatal error to stderr and yield a failure exit code.
fn fail(message: &str) -> ExitCode {
    let _ = writeln!(io::stderr(), "ccpm-plugin-dkpm: {message}");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn starts_without_arguments_at_the_default_limit() {
        Cli::command().debug_assert();
        let cli = Cli::parse_from(["ccpm-plugin-dkpm"]);
        assert_eq!(
            cli.max_decompressed_bytes,
            DEFAULT_DECOMPRESSED_LIMIT.bytes()
        );
    }

    #[test]
    fn takes_another_limit() {
        let cli = Cli::parse_from(["ccpm-plugin-dkpm", "--max-decompressed-bytes", "42"]);
        assert_eq!(cli.max_decompressed_bytes, 42);
    }
}
