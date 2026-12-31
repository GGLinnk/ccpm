//! The arguments of `add`.

use crate::cli::package_spec::PackageSpec;

/// Arguments for the `add` subcommand.
#[derive(clap::Args)]
pub struct AddArgs {
    /// The full package name, used verbatim by the resolver, with a version requirement after `@`.
    #[arg(env = "CCPM_ADD_NAME", value_name = "NAME[@VERSION]")]
    pub package: PackageSpec,
    /// The version requirement, in the source's requirement syntax (`>=1.3`).
    #[arg(long, env = "CCPM_ADD_VERSION")]
    pub version: Option<String>,
    /// The linker library name, when it differs from the package name.
    #[arg(long, env = "CCPM_ADD_LINKS")]
    pub links: Option<String>,
}
