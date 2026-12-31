//! The Nintendo Switch build target preset.

use std::path::PathBuf;

use ccpm_core::Target;
use ccpm_toolchain::Toolchain;

use crate::devkitpro::Devkitpro;
use crate::host::exe_name;

/// Tool-name prefix for the devkitA64 (aarch64) cross toolchain.
const TOOL_PREFIX: &str = "aarch64-none-elf-";

/// The Switch build target: devkitA64 toolchain, libnx, and portlibs paths
/// plus the architecture flag preset.
#[derive(Debug, Clone)]
pub struct SwitchTarget {
    devkita64: PathBuf,
    libnx: PathBuf,
    portlibs: PathBuf,
}

impl SwitchTarget {
    /// Architecture flags every Switch translation unit is compiled with.
    pub const ARCH_FLAGS: &'static [&'static str] = &[
        "-march=armv8-a+crc+crypto",
        "-mtune=cortex-a57",
        "-mtp=soft",
        "-fPIE",
    ];

    /// Preprocessor defines mandated by the Switch target.
    pub const TARGET_DEFINES: &'static [&'static str] = &["__SWITCH__"];

    /// Build the Switch preset from a devkitPro installation.
    pub fn new(devkitpro: &Devkitpro) -> Self {
        let root = devkitpro.root();
        SwitchTarget {
            devkita64: root.join("devkitA64"),
            libnx: root.join("libnx"),
            portlibs: root.join("portlibs").join("switch"),
        }
    }

    /// The path to a prefixed devkitA64 cross tool.
    pub fn tool(&self, name: &str) -> PathBuf {
        self.devkita64
            .join("bin")
            .join(exe_name(&format!("{TOOL_PREFIX}{name}")))
    }

    /// The C compiler.
    pub fn cc(&self) -> PathBuf {
        self.tool("gcc")
    }

    /// The C++ compiler.
    pub fn cxx(&self) -> PathBuf {
        self.tool("g++")
    }

    /// The symbol-listing tool.
    pub fn nm(&self) -> PathBuf {
        self.tool("nm")
    }

    /// The ELF inspection tool.
    pub fn readelf(&self) -> PathBuf {
        self.tool("readelf")
    }

    /// The target-aware pkg-config wrapper used to query portlib flags.
    pub fn pkg_config(&self) -> PathBuf {
        self.tool("pkg-config")
    }

    /// The libnx include directory.
    pub fn libnx_include(&self) -> PathBuf {
        self.libnx.join("include")
    }

    /// The libnx library directory.
    pub fn libnx_lib(&self) -> PathBuf {
        self.libnx.join("lib")
    }

    /// The libnx linker specs file.
    pub fn specs(&self) -> PathBuf {
        self.libnx.join("switch.specs")
    }

    /// The `-specs=` linker flag pointing at the libnx specs file.
    pub fn specs_flag(&self) -> String {
        format!("-specs={}", self.specs().display())
    }

    /// The libnx default application icon.
    pub fn default_icon(&self) -> PathBuf {
        self.libnx.join("default_icon.jpg")
    }

    /// The shared portlibs include directory.
    pub fn portlibs_include(&self) -> PathBuf {
        self.portlibs.join("include")
    }

    /// The shared portlibs library directory.
    pub fn portlibs_lib(&self) -> PathBuf {
        self.portlibs.join("lib")
    }
}

impl Toolchain for SwitchTarget {
    fn target(&self) -> Target {
        Target::new("switch").expect("\"switch\" is a valid target identifier")
    }

    fn c_compiler(&self) -> PathBuf {
        self.cc()
    }

    fn cxx_compiler(&self) -> PathBuf {
        self.cxx()
    }

    fn compile_flags(&self) -> Vec<String> {
        Self::ARCH_FLAGS
            .iter()
            .map(|flag| (*flag).to_owned())
            .collect()
    }

    fn link_flags(&self) -> Vec<String> {
        let mut flags: Vec<String> = Self::ARCH_FLAGS
            .iter()
            .map(|flag| (*flag).to_owned())
            .collect();
        flags.push(self.specs_flag());
        flags
    }

    fn target_defines(&self) -> Vec<String> {
        Self::TARGET_DEFINES
            .iter()
            .map(|define| (*define).to_owned())
            .collect()
    }

    fn system_include_dirs(&self) -> Vec<PathBuf> {
        vec![self.libnx_include(), self.portlibs_include()]
    }

    fn system_library_dirs(&self) -> Vec<PathBuf> {
        vec![self.libnx_lib(), self.portlibs_lib()]
    }

    fn default_libraries(&self) -> Vec<String> {
        vec!["nx".to_owned(), "m".to_owned()]
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn fake_target() -> (TempDir, SwitchTarget) {
        let temp = TempDir::new().unwrap();
        let devkitpro = Devkitpro::from_root(temp.path()).unwrap();
        let target = SwitchTarget::new(&devkitpro);
        (temp, target)
    }

    #[test]
    fn builds_prefixed_cross_tool_paths() {
        let (temp, target) = fake_target();
        let expected = temp.path().join("devkitA64").join("bin").join(format!(
            "aarch64-none-elf-g++{}",
            std::env::consts::EXE_SUFFIX
        ));
        assert_eq!(target.cxx(), expected);
    }

    #[test]
    fn points_the_specs_flag_at_libnx() {
        let (temp, target) = fake_target();
        assert_eq!(
            target.specs(),
            temp.path().join("libnx").join("switch.specs")
        );
        assert!(target.specs_flag().starts_with("-specs="));
        assert!(target.specs_flag().contains("switch.specs"));
    }

    #[test]
    fn portlibs_resolve_under_the_switch_subtree() {
        let (temp, target) = fake_target();
        assert_eq!(
            target.portlibs_include(),
            temp.path().join("portlibs").join("switch").join("include"),
        );
    }

    #[test]
    fn arch_preset_carries_the_switch_flags() {
        assert!(SwitchTarget::ARCH_FLAGS.contains(&"-mtp=soft"));
        assert!(SwitchTarget::ARCH_FLAGS.contains(&"-march=armv8-a+crc+crypto"));
        assert_eq!(SwitchTarget::TARGET_DEFINES, &["__SWITCH__"]);
    }

    #[test]
    fn satisfies_the_generic_toolchain_trait() {
        let (_temp, target) = fake_target();
        let toolchain: &dyn Toolchain = &target;

        assert!(toolchain.cxx_compiler().to_string_lossy().contains("g++"));
        assert!(toolchain.compile_flags().contains(&"-mtp=soft".to_owned()));
        assert!(
            toolchain
                .target_defines()
                .contains(&"__SWITCH__".to_owned())
        );
        assert_eq!(toolchain.default_libraries(), ["nx", "m"]);
        assert!(
            toolchain
                .link_flags()
                .iter()
                .any(|flag| flag.starts_with("-specs="))
        );
    }
}
