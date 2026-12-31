//! The arguments that choose the packages of a project.

use ccpm_workspace::Selection;

/// Which packages of a project a command operates on.
#[derive(clap::Args)]
pub struct SelectionArgs {
    /// A member to operate on, by name; repeat the option to name several.
    #[arg(short, long = "package", env = "CCPM_PACKAGE", value_delimiter = ',')]
    pub packages: Vec<String>,
    /// Operate on every member of the workspace.
    #[arg(long, env = "CCPM_WORKSPACE")]
    pub workspace: bool,
    /// A member to leave out; repeat the option to leave out several.
    #[arg(long, env = "CCPM_EXCLUDE", value_delimiter = ',')]
    pub exclude: Vec<String>,
}

impl SelectionArgs {
    /// The selection these arguments name.
    pub fn selection(&self) -> Selection<'_> {
        Selection {
            packages: &self.packages,
            workspace: self.workspace,
            exclude: &self.exclude,
        }
    }
}
