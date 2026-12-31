//! The arguments of `new`.

/// Arguments for the `new` subcommand.
#[derive(clap::Args)]
pub struct NewArgs {
    /// The directory and package name to create.
    #[arg(env = "CCPM_NEW_NAME")]
    pub name: String,
}
