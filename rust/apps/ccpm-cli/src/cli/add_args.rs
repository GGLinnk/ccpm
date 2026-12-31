//! The arguments of `add`.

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
