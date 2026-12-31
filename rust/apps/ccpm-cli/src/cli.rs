//! Command-line interface definition.

use std::path::PathBuf;

use ccpm_logging::LogFormat;
use clap::{Parser, Subcommand};

/// Project and package manager for devkitPro.
#[derive(Parser)]
#[command(name = "ccpm", version, about)]
pub struct Cli {
    /// The subcommand to run.
    #[command(subcommand)]
    pub command: Command,
    /// The log filter directive (a level like `info`, or a target directive like
    /// `ccpm_build=debug`).
    #[arg(long, env = "CCPM_LOG", default_value = "info", global = true)]
    pub log_level: String,
    /// How log records are rendered on standard error.
    #[arg(long, env = "CCPM_LOG_FORMAT", default_value = "human", global = true)]
    pub log_format: LogFormat,
}

/// The ccpm subcommands.
#[derive(Subcommand)]
pub enum Command {
    /// Create a new ccpm project in a new directory.
    New(NewArgs),
    /// Add a ccpm.toml to an existing project directory.
    Init(InitArgs),
    /// Build the application in the current project.
    Build(BuildArgs),
    /// Build the application and deploy it to a Switch.
    Run(RunArgs),
    /// Add a dependency to the project manifest.
    Add(AddArgs),
    /// Remove a dependency from the project manifest.
    Remove(RemoveArgs),
    /// Search the package index.
    Search(SearchArgs),
    /// Re-resolve dependencies and rewrite ccpm.lock.
    Update,
    /// Publish the current package to a ccpkg registry.
    Publish(PublishArgs),
    /// Store a ccpkg registry API token, read from standard input or `CCPM_TOKEN`.
    Login(LoginArgs),
    /// Remove the build output directory.
    Clean,
    /// Print the resolved dependency tree.
    Tree,
    /// Manage the devkitPro toolchain.
    Toolchain(ToolchainArgs),
    /// Manage ccpm plugins.
    Plugin(PluginArgs),
}

/// Arguments for the `new` subcommand.
#[derive(clap::Args)]
pub struct NewArgs {
    /// The directory and package name to create.
    #[arg(env = "CCPM_NEW_NAME")]
    pub name: String,
}

/// Arguments for the `init` subcommand.
#[derive(clap::Args)]
pub struct InitArgs {
    /// The project directory; defaults to the current directory.
    #[arg(env = "CCPM_INIT_PATH", default_value = ".")]
    pub path: PathBuf,
}

/// Arguments for the `add` subcommand.
#[derive(clap::Args)]
pub struct AddArgs {
    /// The full package name, used verbatim by the resolver.
    #[arg(env = "CCPM_ADD_NAME")]
    pub name: String,
    /// The version requirement, in the source's requirement syntax (`>=1.3`).
    #[arg(long, env = "CCPM_ADD_VERSION")]
    pub version: Option<String>,
    /// The linker library name, when it differs from the package name.
    #[arg(long, env = "CCPM_ADD_LINKS")]
    pub links: Option<String>,
}

/// Arguments for the `remove` subcommand.
#[derive(clap::Args)]
pub struct RemoveArgs {
    /// The dependency name to remove.
    #[arg(env = "CCPM_REMOVE_NAME")]
    pub name: String,
}

/// Arguments for the `search` subcommand.
#[derive(clap::Args)]
pub struct SearchArgs {
    /// The substring to search package names for.
    #[arg(env = "CCPM_SEARCH_QUERY")]
    pub query: String,
    /// The backend plugin to query; defaults to the enclosing project's
    /// default target's backend.
    #[arg(long, env = "CCPM_BACKEND")]
    pub backend: Option<String>,
}

/// Arguments for the `publish` subcommand.
#[derive(clap::Args)]
pub struct PublishArgs {
    /// The registry to publish to; defaults to the configured registry.
    #[arg(long, env = "CCPM_REGISTRY")]
    pub registry: Option<String>,
}

/// Arguments for the `login` subcommand.
#[derive(clap::Args)]
pub struct LoginArgs {
    /// The value of `CCPM_TOKEN`, or words of the command line, which are refused.
    ///
    /// Every word lands here, so that no parse error repeats a token.
    #[arg(
        env = "CCPM_TOKEN",
        hide = true,
        hide_env_values = true,
        num_args = 0..,
        trailing_var_arg = true,
        allow_hyphen_values = true,
    )]
    pub token: Vec<String>,
}

/// Arguments for the `toolchain` subcommand.
#[derive(clap::Args)]
pub struct ToolchainArgs {
    /// The toolchain operation to run.
    #[command(subcommand)]
    pub command: ToolchainCommand,
    /// The backend plugin that provides the toolchain; defaults to the
    /// enclosing project's default target's backend.
    #[arg(long, env = "CCPM_BACKEND")]
    pub backend: Option<String>,
}

/// The `toolchain` operations.
#[derive(Subcommand)]
pub enum ToolchainCommand {
    /// Report whether the backend's toolchain is installed.
    Status,
    /// Install a console's toolchain through the backend plugin.
    Install {
        /// The target console whose toolchain to install.
        #[arg(long, env = "CCPM_TARGET", default_value = "switch")]
        target: String,
    },
}

/// Arguments for the `plugin` subcommand.
#[derive(clap::Args)]
pub struct PluginArgs {
    /// The plugin operation to run.
    #[command(subcommand)]
    pub command: PluginCommand,
}

/// The `plugin` operations.
#[derive(Subcommand)]
pub enum PluginCommand {
    /// List the installed plugins.
    List,
    /// Install a plugin into the store from a directory.
    Add {
        /// The plugin directory to install.
        #[arg(env = "CCPM_PLUGIN_PATH")]
        path: PathBuf,
    },
    /// Register a locally built plugin directory in place.
    Link {
        /// The plugin directory to register.
        #[arg(env = "CCPM_PLUGIN_PATH")]
        path: PathBuf,
    },
    /// Remove an installed or linked plugin.
    Remove {
        /// The name of the plugin to remove.
        #[arg(env = "CCPM_PLUGIN_NAME")]
        name: String,
    },
}

/// Arguments for the `build` subcommand.
#[derive(clap::Args)]
pub struct BuildArgs {
    /// Build with the release profile.
    #[arg(long, env = "CCPM_RELEASE")]
    pub release: bool,
    /// The target to build; defaults to the manifest's default target.
    #[arg(long, env = "CCPM_TARGET")]
    pub target: Option<String>,
    /// The backend to build with; defaults to the target's first candidate.
    #[arg(long, env = "CCPM_BACKEND")]
    pub backend: Option<String>,
}

/// Arguments for the `run` subcommand.
#[derive(clap::Args)]
pub struct RunArgs {
    /// Build with the release profile.
    #[arg(long, env = "CCPM_RELEASE")]
    pub release: bool,
    /// The Switch host address to deploy to.
    #[arg(long, env = "CCPM_HOST")]
    pub host: Option<String>,
    /// The target to build; defaults to the manifest's default target.
    #[arg(long, env = "CCPM_TARGET")]
    pub target: Option<String>,
    /// The backend to build with; defaults to the target's first candidate.
    #[arg(long, env = "CCPM_BACKEND")]
    pub backend: Option<String>,
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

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
