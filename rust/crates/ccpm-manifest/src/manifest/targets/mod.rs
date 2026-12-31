//! The `[targets]` table and the specs it maps each platform to.

mod backend_options;
mod backend_selector;
mod target_config;
mod target_spec;
mod target_table;

pub use backend_options::BackendOptions;
pub use backend_selector::BackendSelector;
pub use target_config::TargetConfig;
pub use target_spec::TargetSpec;
pub use target_table::Targets;
