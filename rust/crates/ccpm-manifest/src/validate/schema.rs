//! The invariants of the manifest schema.

use std::collections::BTreeMap;

use crate::manifest::{Dependency, Manifest, PackageKind, Targets};
use crate::validate::error::ValidationError;
use crate::validate::features::check_features;
use crate::validate::package_name::check_package_name;

/// Check a manifest against the schema invariants.
pub fn validate(manifest: &Manifest) -> Result<(), ValidationError> {
    if manifest.package.is_none() && manifest.lib.is_none() && manifest.workspace.is_none() {
        return Err(ValidationError::Empty);
    }

    if let Some(package) = &manifest.package {
        check_package_name(&package.name)?;
        match package.kind {
            PackageKind::Lib if manifest.lib.is_none() => {
                return Err(ValidationError::LibWithoutLibSection {
                    name: package.name.clone(),
                });
            }
            PackageKind::App if manifest.lib.is_some() => {
                return Err(ValidationError::AppWithLibSection {
                    name: package.name.clone(),
                });
            }
            PackageKind::Lib | PackageKind::App => {}
        }

        if let Some(standard) = package.build.cxx_std
            && !standard.is_cpp()
        {
            return Err(ValidationError::StandardLanguageMismatch {
                field: "cxx-std",
                expected: "C++",
                actual: "C",
                value: standard.to_string(),
            });
        }
        if let Some(standard) = package.build.c_std
            && standard.is_cpp()
        {
            return Err(ValidationError::StandardLanguageMismatch {
                field: "c-std",
                expected: "C",
                actual: "C++",
                value: standard.to_string(),
            });
        }
    }

    check_dependency_names(&manifest.dependencies)?;

    validate_targets(&manifest.targets)?;
    if let Some(workspace) = &manifest.workspace {
        check_dependency_names(&workspace.dependencies)?;
        validate_targets(&workspace.targets)?;
    }

    check_features(manifest)
}

/// Reject any empty dependency name in a `[dependencies]` table.
fn check_dependency_names(
    dependencies: &BTreeMap<String, Dependency>,
) -> Result<(), ValidationError> {
    for name in dependencies.keys() {
        if name.trim().is_empty() {
            return Err(ValidationError::EmptyDependencyName);
        }
    }
    Ok(())
}

/// Check the `[targets]` invariants: every target lists a backend, and at most
/// one target is the default.
fn validate_targets(targets: &Targets) -> Result<(), ValidationError> {
    let mut defaults = 0;
    for (target, spec) in targets.iter() {
        if spec.backends().is_empty() {
            return Err(ValidationError::TargetWithoutBackend {
                target: target.to_string(),
            });
        }
        if let Some(overlay) = spec.dependencies() {
            check_dependency_names(overlay)?;
        }
        if spec.is_default() {
            defaults += 1;
        }
    }
    if defaults > 1 {
        return Err(ValidationError::MultipleDefaultTargets);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Manifest {
        Manifest::from_toml_str(text).expect("manifest parses")
    }

    #[test]
    fn rejects_empty_manifest() {
        assert!(matches!(
            validate(&Manifest::default()),
            Err(ValidationError::Empty),
        ));
    }

    #[test]
    fn rejects_empty_package_name() {
        let manifest = parse(
            "[package]\nname = \"\"\nversion = \"0.1.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n",
        );
        assert!(matches!(
            validate(&manifest),
            Err(ValidationError::EmptyPackageName),
        ));
    }

    #[test]
    fn rejects_lib_kind_without_lib_section() {
        let manifest = parse(
            "[package]\nname = \"x\"\nversion = \"0.1.0\"\nlanguage = \"cpp\"\nkind = \"lib\"\n",
        );
        assert!(matches!(
            validate(&manifest),
            Err(ValidationError::LibWithoutLibSection { name }) if name == "x",
        ));
    }

    #[test]
    fn rejects_app_kind_with_lib_section() {
        let manifest = parse(
            "[package]\nname = \"x\"\nversion = \"0.1.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n[lib]\nsources = [\"src\"]\n",
        );
        assert!(matches!(
            validate(&manifest),
            Err(ValidationError::AppWithLibSection { name }) if name == "x",
        ));
    }

    #[test]
    fn accepts_valid_app_manifest() {
        let manifest = parse(
            "[package]\nname = \"x\"\nversion = \"0.1.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n",
        );
        assert!(validate(&manifest).is_ok());
    }

    #[test]
    fn rejects_a_c_standard_under_cxx_std() {
        let manifest = parse(
            "[package]\nname = \"x\"\nversion = \"0.1.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n[package.build]\ncxx-std = \"c11\"\n",
        );
        assert!(matches!(
            validate(&manifest),
            Err(ValidationError::StandardLanguageMismatch {
                field: "cxx-std",
                ..
            }),
        ));
    }

    #[test]
    fn accepts_a_c_standard_under_c_std() {
        let manifest = parse(
            "[package]\nname = \"x\"\nversion = \"0.1.0\"\nlanguage = \"c\"\nkind = \"app\"\n\n[package.build]\nc-std = \"c17\"\n",
        );
        assert!(validate(&manifest).is_ok());
    }

    #[test]
    fn rejects_a_target_without_a_backend() {
        let manifest = parse(
            "[package]\nname = \"x\"\nversion = \"0.1.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n[targets]\nlinux = []\n",
        );
        assert!(matches!(
            validate(&manifest),
            Err(ValidationError::TargetWithoutBackend { target }) if target == "linux",
        ));
    }

    #[test]
    fn rejects_more_than_one_default_target() {
        let manifest = parse(
            "[package]\nname = \"x\"\nversion = \"0.1.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n\
             [targets.switch]\nbackends = [\"dkpm\"]\ndefault = true\n\
             [targets.linux]\nbackends = [\"gcc\"]\ndefault = true\n",
        );
        assert!(matches!(
            validate(&manifest),
            Err(ValidationError::MultipleDefaultTargets),
        ));
    }

    #[test]
    fn accepts_a_valid_multi_target_manifest() {
        let manifest = parse(
            "[package]\nname = \"x\"\nversion = \"0.1.0\"\nlanguage = \"cpp\"\nkind = \"app\"\n\n\
             [targets]\nswitch = [\"dkpm\"]\nlinux = [\"gcc\", \"llvm\"]\n",
        );
        assert!(validate(&manifest).is_ok());
    }
}
