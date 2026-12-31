//! Turning the sources of a package into object files.

pub(crate) mod flags;
mod package;
pub(crate) mod sources;

pub(crate) use package::{CompileSettings, compile_package};
