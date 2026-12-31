//! Turning the sources of a package into object files.

mod compile_settings;
mod compiled;
pub(crate) mod flags;
mod package;
pub(crate) mod sources;

pub(crate) use compile_settings::CompileSettings;
pub(crate) use package::compile_package;
