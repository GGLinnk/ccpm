//! Command-line interface definition.

mod add_args;
mod build_args;
mod command;
mod error;
mod init_args;
mod login_args;
mod new_args;
mod package_spec;
mod plugin_args;
mod plugin_command;
mod publish_args;
mod remove_args;
mod root;
mod run_args;
mod search_args;
mod selection_args;
mod toolchain_args;
mod toolchain_command;
mod tree_args;

pub use add_args::AddArgs;
pub use build_args::BuildArgs;
pub use command::Command;
pub use init_args::InitArgs;
pub use login_args::LoginArgs;
pub use new_args::NewArgs;
pub use plugin_args::PluginArgs;
pub use plugin_command::PluginCommand;
pub use publish_args::PublishArgs;
pub use remove_args::RemoveArgs;
pub use root::Cli;
pub use run_args::RunArgs;
pub use search_args::SearchArgs;
pub use selection_args::SelectionArgs;
pub use toolchain_args::ToolchainArgs;
pub use toolchain_command::ToolchainCommand;
pub use tree_args::TreeArgs;
