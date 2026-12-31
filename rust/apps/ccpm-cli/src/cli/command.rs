//! The subcommands of `ccpm`.

use clap::Subcommand;

use crate::cli::{
    AddArgs, BuildArgs, InitArgs, LoginArgs, NewArgs, PluginArgs, PublishArgs, RemoveArgs, RunArgs,
    SearchArgs, ToolchainArgs, TreeArgs, UpdateArgs,
};

/// The ccpm subcommands.
#[derive(Subcommand)]
pub enum Command {
    /// Create a new ccpm project in a new directory.
    New(NewArgs),
    /// Add a ccpm.toml to an existing project directory.
    Init(InitArgs),
    /// Build the selected packages of the current project.
    Build(BuildArgs),
    /// Build the application and deploy it to a Switch.
    Run(RunArgs),
    /// Add a dependency to the project manifest.
    Add(AddArgs),
    /// Remove a dependency from the project manifest.
    Remove(RemoveArgs),
    /// Search the package index.
    Search(SearchArgs),
    /// Move the locked versions to what their sources offer, and rewrite ccpm.lock.
    Update(UpdateArgs),
    /// Publish the current package to a ccpkg registry.
    Publish(PublishArgs),
    /// Store the API token of a ccpkg registry, read from standard input or `CCPM_TOKEN`.
    Login(LoginArgs),
    /// Remove the build output directory.
    Clean,
    /// Print the resolved dependency tree.
    Tree(TreeArgs),
    /// Manage the devkitPro toolchain.
    Toolchain(ToolchainArgs),
    /// Manage ccpm plugins.
    Plugin(PluginArgs),
}
