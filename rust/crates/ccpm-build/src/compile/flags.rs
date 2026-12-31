//! Compiler and linker flag composition.

use ccpm_core::{BackendKind, LanguageStandard, Profile, Target};
use ccpm_manifest::{BuildConfig, ProfileConfig};
use ccpm_toolchain::Toolchain;

/// The default C++ standard when a manifest does not set one.
const DEFAULT_CXX_STD: LanguageStandard = LanguageStandard::GnuCpp17;

/// Toolchain and profile flags applied to every translation unit.
pub(crate) fn arch_and_profile_flags(
    profile: Profile,
    config: &ProfileConfig,
    toolchain: &dyn Toolchain,
) -> Vec<String> {
    let mut flags = toolchain.compile_flags();
    let opt_level = config.opt_level.unwrap_or(match profile {
        Profile::Dev => 0,
        Profile::Release => 2,
        _ => 0,
    });
    flags.push(format!("-O{opt_level}"));
    let debug = config.debug.unwrap_or(matches!(profile, Profile::Dev));
    if debug {
        flags.push("-g".to_owned());
    }
    if config.lto.unwrap_or(false) {
        flags.push("-flto".to_owned());
    }
    flags
}

/// Flags applied only to C++ translation units.
pub(crate) fn cxx_only_flags(build: &BuildConfig) -> Vec<String> {
    let standard = build.cxx_std.unwrap_or(DEFAULT_CXX_STD);
    let mut flags = vec![format!("-std={}", standard.as_flag())];
    flags.extend(build.cxxflags.iter().cloned());
    flags
}

/// Flags applied only to C translation units.
///
/// Unlike C++, C carries no default standard: a C unit is built against the
/// compiler's own default unless the manifest names a `c-std`.
pub(crate) fn c_only_flags(build: &BuildConfig) -> Vec<String> {
    match build.c_std {
        Some(standard) => vec![format!("-std={}", standard.as_flag())],
        None => Vec::new(),
    }
}

/// Preprocessor defines: the toolchain's target defines plus the manifest's.
pub(crate) fn all_defines(build: &BuildConfig, toolchain: &dyn Toolchain) -> Vec<String> {
    let mut defines = toolchain.target_defines();
    defines.extend(build.defines.iter().cloned());
    defines
}

/// Defines that announce the build's target and backend to source code, so a
/// project can adapt with `#ifdef CCPM_TARGET_SWITCH` or
/// `#ifdef CCPM_BACKEND_GCC`.
pub(crate) fn target_backend_defines(target: &Target, backend: &BackendKind) -> Vec<String> {
    vec![
        format!("CCPM_TARGET_{}", define_token(target.as_str())),
        format!("CCPM_BACKEND_{}", define_token(backend.as_str())),
    ]
}

/// Uppercase an identifier and map every non-alphanumeric byte to `_`, so it
/// is a valid C preprocessor identifier.
fn define_token(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// Linked libraries: the dependency link names followed by the toolchain's
/// default libraries.
pub(crate) fn link_libraries(library_links: &[String], toolchain: &dyn Toolchain) -> Vec<String> {
    let mut libraries = library_links.to_vec();
    libraries.extend(toolchain.default_libraries());
    libraries
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ccpm_core::Target;

    use super::*;

    /// A minimal toolchain stub for flag-composition tests.
    struct StubToolchain;

    impl Toolchain for StubToolchain {
        fn target(&self) -> Target {
            Target::new("stub").unwrap()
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

    #[test]
    fn release_profile_defaults_to_optimisation_level_two() {
        let flags =
            arch_and_profile_flags(Profile::Release, &ProfileConfig::default(), &StubToolchain);
        assert!(flags.contains(&"-O2".to_owned()));
        assert!(!flags.contains(&"-g".to_owned()));
    }

    #[test]
    fn dev_profile_defaults_to_debug_info() {
        let flags = arch_and_profile_flags(Profile::Dev, &ProfileConfig::default(), &StubToolchain);
        assert!(flags.contains(&"-O0".to_owned()));
        assert!(flags.contains(&"-g".to_owned()));
        assert!(flags.contains(&"-march=stub".to_owned()));
    }

    #[test]
    fn manifest_overrides_take_precedence() {
        let config = ProfileConfig {
            opt_level: Some(3),
            debug: Some(false),
            strip: None,
            lto: Some(true),
        };
        let flags = arch_and_profile_flags(Profile::Dev, &config, &StubToolchain);
        assert!(flags.contains(&"-O3".to_owned()));
        assert!(!flags.contains(&"-g".to_owned()));
        assert!(flags.contains(&"-flto".to_owned()));
    }

    #[test]
    fn cxx_flags_default_the_standard_and_keep_manifest_flags() {
        let build = BuildConfig {
            cxxflags: vec!["-fno-rtti".to_owned()],
            ..BuildConfig::default()
        };
        let flags = cxx_only_flags(&build);
        assert!(flags.contains(&"-std=gnu++17".to_owned()));
        assert!(flags.contains(&"-fno-rtti".to_owned()));
    }

    #[test]
    fn c_flags_carry_the_standard_only_when_set() {
        assert!(c_only_flags(&BuildConfig::default()).is_empty());

        let build = BuildConfig {
            c_std: Some(LanguageStandard::C17),
            ..BuildConfig::default()
        };
        assert_eq!(c_only_flags(&build), ["-std=c17"]);
    }

    #[test]
    fn link_libraries_append_the_toolchain_defaults() {
        let libraries = link_libraries(&["deko3d".to_owned()], &StubToolchain);
        assert_eq!(libraries, ["deko3d", "c"]);
    }

    #[test]
    fn target_and_backend_defines_are_uppercased() {
        let defines = target_backend_defines(
            &Target::new("switch").unwrap(),
            &BackendKind::new("dkpm").unwrap(),
        );
        assert!(defines.contains(&"CCPM_TARGET_SWITCH".to_owned()));
        assert!(defines.contains(&"CCPM_BACKEND_DKPM".to_owned()));
    }

    #[test]
    fn defines_combine_toolchain_and_manifest() {
        let build = BuildConfig {
            defines: vec!["APP_DEFINE".to_owned()],
            ..BuildConfig::default()
        };
        let defines = all_defines(&build, &StubToolchain);
        assert!(defines.contains(&"STUB_TARGET".to_owned()));
        assert!(defines.contains(&"APP_DEFINE".to_owned()));
    }
}
