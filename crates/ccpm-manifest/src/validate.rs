//! Manifest schema validation.

use crate::manifest::{Manifest, PackageKind};

/// A manifest schema violation.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ValidationError {
    /// The manifest declares none of `[package]`, `[lib]`, or `[workspace]`.
    #[error("manifest declares no [package], [lib], or [workspace] section")]
    Empty,

    /// A package was declared with an empty name.
    #[error("package name must not be empty")]
    EmptyPackageName,

    /// A package is `kind = \"lib\"` but carries no `[lib]` section.
    #[error("package {name:?} has kind \"lib\" but declares no [lib] section")]
    LibWithoutLibSection {
        /// The offending package name.
        name: String,
    },

    /// A package is `kind = \"app\"` but also carries a `[lib]` section.
    #[error("package {name:?} has kind \"app\" but also declares a [lib] section")]
    AppWithLibSection {
        /// The offending package name.
        name: String,
    },

    /// A dependency was declared under an empty name.
    #[error("dependency name must not be empty")]
    EmptyDependencyName,

    /// A standard was set on the wrong language field, e.g. a C standard
    /// under `cxx-std` or a C++ standard under `c-std`.
    #[error("{field} must name a {expected} standard, but {value:?} is a {actual} standard")]
    StandardLanguageMismatch {
        /// The manifest field that was set.
        field: &'static str,
        /// The language the field expects (`C` or `C++`).
        expected: &'static str,
        /// The language the given standard actually belongs to.
        actual: &'static str,
        /// The rejected standard, rendered as its flag token.
        value: String,
    },
}

/// Check a manifest against the schema invariants.
pub fn validate(manifest: &Manifest) -> Result<(), ValidationError> {
    if manifest.package.is_none() && manifest.lib.is_none() && manifest.workspace.is_none() {
        return Err(ValidationError::Empty);
    }

    if let Some(package) = &manifest.package {
        if package.name.trim().is_empty() {
            return Err(ValidationError::EmptyPackageName);
        }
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
            _ => {}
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

    for name in manifest.dependencies.keys() {
        if name.trim().is_empty() {
            return Err(ValidationError::EmptyDependencyName);
        }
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
}
