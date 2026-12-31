//! The arguments of `remove`.

/// Arguments for the `remove` subcommand.
#[derive(clap::Args)]
pub struct RemoveArgs {
    /// The dependency name to remove.
    #[arg(env = "CCPM_REMOVE_NAME")]
    pub name: String,
}
