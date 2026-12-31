//! The root of the command line.

use ccpm_logging::{DEFAULT_LOG_FILTER, LogFormat};
use clap::Parser;

use crate::cli::Command;

/// Project and package manager for devkitPro.
#[derive(Parser)]
#[command(name = "ccpm", version, about)]
pub struct Cli {
    /// The subcommand to run.
    #[command(subcommand)]
    pub command: Command,
    /// The log filter: a level such as `info`, or a target directive such as `ccpm_build=debug`.
    #[arg(long, env = "CCPM_LOG", default_value = DEFAULT_LOG_FILTER, global = true)]
    pub log_level: String,
    /// How log records are rendered on standard error.
    #[arg(long, env = "CCPM_LOG_FORMAT", default_value = "human", global = true)]
    pub log_format: LogFormat,
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use clap::CommandFactory;

    use super::*;
    use crate::cli::{PluginCommand, ToolchainCommand};

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn parses_build_with_release() {
        let cli = Cli::try_parse_from(["ccpm", "build", "--release"]).expect("build args parse");
        match cli.command {
            Command::Build(args) => assert!(args.release),
            _ => panic!("expected the build subcommand"),
        }
    }

    #[test]
    fn parses_new_with_a_name() {
        let cli = Cli::try_parse_from(["ccpm", "new", "demoapp"]).expect("new args parse");
        assert!(matches!(cli.command, Command::New(args) if args.name == "demoapp"));
    }

    #[test]
    fn parses_toolchain_install() {
        let cli =
            Cli::try_parse_from(["ccpm", "toolchain", "install"]).expect("toolchain args parse");
        assert!(matches!(
            cli.command,
            Command::Toolchain(args) if matches!(args.command, ToolchainCommand::Install { .. }),
        ));
    }

    #[test]
    fn parses_plugin_add_with_a_path() {
        let cli = Cli::try_parse_from(["ccpm", "plugin", "add", "./vendor/dkpm"])
            .expect("plugin args parse");
        let Command::Plugin(args) = cli.command else {
            panic!("expected the plugin subcommand");
        };
        let PluginCommand::Add { path } = args.command else {
            panic!("expected the add operation");
        };
        assert_eq!(path, PathBuf::from("./vendor/dkpm"));
    }

    #[test]
    fn parses_plugin_link_with_a_path() {
        let cli =
            Cli::try_parse_from(["ccpm", "plugin", "link", "./dkpm"]).expect("plugin args parse");
        let Command::Plugin(args) = cli.command else {
            panic!("expected the plugin subcommand");
        };
        let PluginCommand::Link { path } = args.command else {
            panic!("expected the link operation");
        };
        assert_eq!(path, PathBuf::from("./dkpm"));
    }
}
