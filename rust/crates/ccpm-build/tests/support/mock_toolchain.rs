//! A toolchain stub, whose tools are never run.

use std::path::PathBuf;

use ccpm_core::Target;
use ccpm_toolchain::Toolchain;

use super::SYSTEM_INCLUDE;

/// A toolchain stub; the mock build backend never invokes real tools.
pub(super) struct MockToolchain;

impl Toolchain for MockToolchain {
    fn target(&self) -> Target {
        Target::new("switch").expect("\"switch\" is a valid target identifier")
    }
    fn c_compiler(&self) -> PathBuf {
        PathBuf::from("cc")
    }
    fn cxx_compiler(&self) -> PathBuf {
        PathBuf::from("c++")
    }
    fn compile_flags(&self) -> Vec<String> {
        Vec::new()
    }
    fn link_flags(&self) -> Vec<String> {
        Vec::new()
    }
    fn target_defines(&self) -> Vec<String> {
        Vec::new()
    }
    fn system_include_dirs(&self) -> Vec<PathBuf> {
        vec![PathBuf::from(SYSTEM_INCLUDE)]
    }
    fn system_library_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn default_libraries(&self) -> Vec<String> {
        Vec::new()
    }
}
