//! Projects and workspaces: discovery, membership and the choice of what to build.

mod error;
mod loaded_package;
mod member_pattern;
mod project;
mod selected;
mod selection;
mod target_group;
mod workspace_root;

pub use error::{Error, Result};
pub use loaded_package::LoadedPackage;
pub use project::Project;
pub use selected::Selected;
pub use selection::Selection;
pub use target_group::{TargetGroup, group_by_target};
pub use workspace_root::WorkspaceRoot;
