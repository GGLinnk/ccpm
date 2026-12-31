//! ccpm command-line interface.

mod cli;
mod commands;
mod config;
mod constants;
mod context;

use anyhow::{Context, Result};
use clap::{CommandFactory, FromArgMatches};

use crate::cli::{Cli, Command};

fn main() -> Result<()> {
    let matches = Cli::command().get_matches();
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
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
        Command::Login(args) => {
            let token_source = matches
                .subcommand_matches("login")
                .and_then(|login| login.value_source("token"));
            commands::login::run(&args, token_source)
        }
        Command::Clean => commands::clean::run(),
        Command::Tree => commands::tree::run(),
        Command::Toolchain(args) => commands::toolchain::run(&args),
        Command::Plugin(args) => commands::plugin::run(&args),
    }
}
