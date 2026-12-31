//! The ccpkg registry server.
//!
//! Serves the sparse package index and package archives, and accepts
//! authenticated publishes and yanks.

mod auth;
mod connection;
mod defaults;
mod error;
mod mirror;
mod ops;
mod routes;
mod schedule;
mod server;
mod storage;
mod validate;

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use ccpm_logging::{DEFAULT_LOG_FILTER, LogFormat};
use clap::{Parser, Subcommand};

use crate::connection::ConnectionArgs;
use crate::defaults::{DEFAULT_ADDRESS, DEFAULT_DATA_DIRECTORY, DEFAULT_LOG_FORMAT};
use crate::mirror::MirrorArgs;
use crate::routes::{PublishArgs, Registry};

/// The ccpkg registry server.
#[derive(Parser)]
#[command(name = "ccpkg", version, about)]
struct Cli {
    /// The operation to run.
    #[command(subcommand)]
    command: Command,
    /// The log filter: a level such as `info`, or a target directive such as `ccpkg=debug`.
    #[arg(long, env = "CCPKG_LOG", default_value = DEFAULT_LOG_FILTER, global = true)]
    log_level: String,
    /// How log records are rendered.
    #[arg(
        long,
        env = "CCPKG_LOG_FORMAT",
        default_value = DEFAULT_LOG_FORMAT,
        global = true
    )]
    log_format: LogFormat,
}

/// The ccpkg server operations.
#[derive(Subcommand)]
enum Command {
    /// Serve the registry over HTTP.
    Serve {
        /// The address to bind.
        #[arg(long, env = "CCPKG_ADDR", default_value = DEFAULT_ADDRESS)]
        addr: String,
        /// The registry data directory.
        #[arg(long, env = "CCPKG_DATA", default_value = DEFAULT_DATA_DIRECTORY)]
        data: PathBuf,
        /// Enable the authenticated manual mirror-refresh endpoint, at most once an hour.
        ///
        /// It answers `POST /api/v1/mirror`.
        #[arg(long, env = "CCPKG_ALLOW_MANUAL_REFRESH")]
        allow_manual_refresh: bool,
        #[command(flatten)]
        publish: PublishArgs,
        #[command(flatten)]
        connections: ConnectionArgs,
        #[command(flatten)]
        mirror: MirrorArgs,
    },
    /// Mirror the devkitPro package repository into the registry.
    Mirror {
        /// The registry data directory.
        #[arg(long, env = "CCPKG_DATA", default_value = DEFAULT_DATA_DIRECTORY)]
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
            publish,
            connections,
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
            let registry = Registry::new(storage, tokens, mirror, &publish);
            server::serve(&addr, registry, &connections)?;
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
