//! The arguments of `search`.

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
