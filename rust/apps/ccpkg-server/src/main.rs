//! The ccpkg registry server.
//!
//! Serves the sparse package index and package archives, and accepts
//! authenticated publishes and yanks.

mod auth;
mod constants;
mod defaults;
mod error;
mod mirror;
mod ops;
mod schedule;
mod server;
mod storage;
mod validate;

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use ccpm_http::ByteLimit;
use ccpm_logging::LogFormat;
use clap::{Parser, Subcommand};

use crate::mirror::MirrorArgs;

/// The ccpkg registry server.
#[derive(Parser)]
#[command(name = "ccpkg", version, about)]
struct Cli {
    /// The operation to run.
    #[command(subcommand)]
    command: Command,
    /// The log filter directive (a level like `info`, or a target directive
    /// like `ccpkg=debug`).
    #[arg(long, env = "CCPKG_LOG", default_value = "info", global = true)]
    log_level: String,
    /// How log records are rendered.
    #[arg(long, env = "CCPKG_LOG_FORMAT", default_value = "human", global = true)]
    log_format: LogFormat,
}

/// The ccpkg server operations.
#[derive(Subcommand)]
enum Command {
    /// Serve the registry over HTTP.
    Serve {
        /// The address to bind.
        #[arg(long, env = "CCPKG_ADDR", default_value = "127.0.0.1:8080")]
        addr: String,
        /// The registry data directory.
        #[arg(long, env = "CCPKG_DATA", default_value = "ccpkg-data")]
        data: PathBuf,
        /// Enable the authenticated manual mirror-refresh endpoint
        /// (`POST /api/v1/mirror`), rate-limited to once an hour.
        #[arg(long, env = "CCPKG_ALLOW_MANUAL_REFRESH")]
        allow_manual_refresh: bool,
        /// The largest publish request accepted, in bytes.
        #[arg(
            long,
            env = "CCPKG_MAX_PUBLISH_BYTES",
            default_value_t = defaults::DEFAULT_MAX_PUBLISH_BODY.bytes(),
        )]
        max_publish_bytes: u64,
        #[command(flatten)]
        mirror: MirrorArgs,
    },
    /// Mirror the devkitPro package repository into the registry.
    Mirror {
        /// The registry data directory.
        #[arg(long, env = "CCPKG_DATA", default_value = "ccpkg-data")]
        data: PathBuf,
        #[command(flatten)]
        mirror: MirrorArgs,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    ccpm_logging::init(&cli.log_level, cli.log_format).context("initializing logging")?;
    match cli.command {
        Command::Serve {
            addr,
            data,
            allow_manual_refresh,
            max_publish_bytes,
            mirror,
        } => {
            let storage = storage::Storage::open(&data).context("opening the registry storage")?;
            let tokens = auth::Tokens::load(&data.join("tokens")).context("loading API tokens")?;
            let mirror = schedule::MirrorService::start(
                storage.clone(),
                &data,
                allow_manual_refresh,
                mirror.settings(),
            )?;
            let publish_limit = ByteLimit::new(max_publish_bytes);
            server::serve(&addr, storage, tokens, mirror, publish_limit)?;
            Ok(())
        }
        Command::Mirror { data, mirror } => {
            let storage = storage::Storage::open(&data).context("opening the registry storage")?;
            let scratch = data.join(mirror::SCRATCH_DIRECTORY);
            let report = mirror::mirror(&storage, &scratch, mirror.settings())?;
            tracing::info!(
                mirrored = report.mirrored,
                already_present = report.already_present,
                not_mirrored = report.failures.len(),
                "mirror complete",
            );
            if !report.failures.is_empty() {
                let names: Vec<String> = report
                    .failures
                    .iter()
                    .map(|failure| format!("{} {}", failure.package, failure.version))
                    .collect();
                bail!("not mirrored: {}", names.join(", "));
            }
            Ok(())
        }
    }
}
