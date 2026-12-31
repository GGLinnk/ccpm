//! A toolchain stub for the tests of the planning modules.

use std::path::PathBuf;

use ccpm_core::Target;
use ccpm_toolchain::Toolchain;

/// A minimal toolchain, whose tools are never run.
pub(super) struct StubToolchain;

impl Toolchain for StubToolchain {
    fn target(&self) -> Target {
        Target::new("stub").expect("\"stub\" is a valid target identifier")
    }
    fn c_compiler(&self) -> PathBuf {
        PathBuf::from("cc")
    }
    fn cxx_compiler(&self) -> PathBuf {
        PathBuf::from("c++")
    }
    fn compile_flags(&self) -> Vec<String> {
        vec!["-march=stub".to_owned()]
    }
    fn link_flags(&self) -> Vec<String> {
        vec!["-march=stub".to_owned()]
    }
    fn target_defines(&self) -> Vec<String> {
        vec!["STUB_TARGET".to_owned()]
    }
    fn system_include_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn system_library_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn default_libraries(&self) -> Vec<String> {
        vec!["c".to_owned()]
    }
}
