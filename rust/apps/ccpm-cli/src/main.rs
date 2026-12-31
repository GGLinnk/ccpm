//! ccpm command-line interface.

mod cli;
mod commands;
mod constants;
mod context;
mod registry;

use anyhow::{Context, Result};
use ccpm_logging::LogSettings;
use clap::{CommandFactory, FromArgMatches};

use crate::cli::{Cli, Command};

fn main() -> Result<()> {
    let matches = Cli::command().get_matches();
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
    // A plugin started by a command takes the same settings.
    let log = LogSettings {
        filter: cli.log_level,
        format: cli.log_format,
    };
    ccpm_logging::init(&log.filter, log.format).context("initializing logging")?;
    tracing::debug!(version = env!("CARGO_PKG_VERSION"), "ccpm started");
    match cli.command {
        Command::New(args) => commands::new::run(&args),
        Command::Init(args) => commands::init::run(&args),
        Command::Build(args) => commands::build::run(&args, &log),
        Command::Run(args) => commands::run::run(&args, &log),
        Command::Add(args) => commands::add::run(&args),
        Command::Remove(args) => commands::remove::run(&args),
        Command::Search(args) => commands::search::run(&args, &log),
        Command::Update(args) => commands::update::run(&args, &log),
        Command::Publish(args) => commands::publish::run(&args),
        Command::Login(args) => {
            let token_source = matches
                .subcommand_matches("login")
                .and_then(|login| login.value_source("token"));
            commands::login::run(&args, token_source)
        }
        Command::Clean => commands::clean::run(),
        Command::Tree(args) => commands::tree::run(&args, &log),
        Command::Toolchain(args) => commands::toolchain::run(&args, &log),
        Command::Plugin(args) => commands::plugin::run(&args),
    }
}
