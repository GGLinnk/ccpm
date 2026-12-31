//! ccpm command-line interface.

mod cli;
mod commands;
mod config;
mod context;

use anyhow::{Context, Result};
use clap::Parser;

use crate::cli::{Cli, Command};

fn main() -> Result<()> {
    let cli = Cli::parse();
    ccpm_logging::init(&cli.log_level, cli.log_format).context("initializing logging")?;
    tracing::debug!(version = env!("CARGO_PKG_VERSION"), "ccpm started");
    match cli.command {
        Command::New(args) => commands::new::run(&args),
        Command::Init(args) => commands::init::run(&args),
        Command::Build(args) => commands::build::run(&args),
        Command::Run(args) => commands::run::run(&args),
        Command::Add(args) => commands::add::run(&args),
        Command::Remove(args) => commands::remove::run(&args),
        Command::Search(args) => commands::search::run(&args),
        Command::Update => commands::update::run(),
        Command::Publish(args) => commands::publish::run(&args),
        Command::Login(args) => commands::login::run(&args),
        Command::Clean => commands::clean::run(),
        Command::Tree => commands::tree::run(),
        Command::Toolchain(args) => commands::toolchain::run(&args),
        Command::Plugin(args) => commands::plugin::run(&args),
    }
}
