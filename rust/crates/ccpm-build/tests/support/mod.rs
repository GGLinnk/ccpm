//! Mock backends, a mock toolchain, and a project tree for driving `ccpm_build::build`.
//!
//! The mock tools write what they were asked to do into their outputs, so a test reads it from disk.

mod constants;
mod mock_build;
mod mock_debug;
mod mock_package;
mod mock_packaging;
mod mock_toolchain;
mod project;
mod stage;

pub use constants::{
    COMPILE_ERROR, COMPILE_WARNING, FIRST_VERSION, PARTIAL_OUTPUT, REGISTRY_PACKAGES,
    SYSTEM_INCLUDE,
};
pub use mock_package::MockPackage;
pub use project::{Project, file_name};
pub use stage::Stage;
