//! The invariants of `[features]` and of the keys of a dependency that go with it.

use std::collections::{BTreeMap, BTreeSet};

use ccpm_core::feature_define;
use unicode_ident::{is_xid_continue, is_xid_start};

use crate::feature::{FeatureTable, FeatureValue};
use crate::manifest::{Dependency, Manifest};
use crate::validate::error::{FeatureTableError, ValidationError};

/// The characters a feature name holds beside those of an identifier, though not first.
const NAME_PUNCTUATION: [char; 3] = ['-', '+', '.'];

/// Check `[features]`, the features each dependency asks for, and the shared dependencies.
pub(super) fn check_features(manifest: &Manifest) -> Result<(), ValidationError> {
    check_requested(manifest.declared_dependencies())?;
    if let Some(workspace) = &manifest.workspace {
        let shared = workspace
            .dependencies
            .iter()
            .map(|(name, dependency)| (name.as_str(), dependency));
        check_requested(shared)?;
        // Whether a dependency is optional is each member's to say.
        if let Some((name, _)) = workspace
            .dependencies
            .iter()
            .find(|(_, dependency)| dependency.is_optional())
        {
            return Err(ValidationError::OptionalWorkspaceDependency {
                dependency: name.clone(),
            });
        }
    }
    // A virtual workspace root builds nothing, and its `[features]` have no effect.
    if manifest.package.is_some() {
        check_table(manifest)?;
    }
    Ok(())
}

/// Refuse a requested feature that is anything but the name of one.
fn check_requested<'a>(
    dependencies: impl Iterator<Item = (&'a str, &'a Dependency)>,
) -> Result<(), ValidationError> {
    for (name, dependency) in dependencies {
        let refused = dependency.features().iter().find(|feature| {
            !matches!(FeatureValue::parse(feature), FeatureValue::Feature(plain) if !plain.is_empty())
        });
        if let Some(feature) = refused {
            return Err(ValidationError::RequestedFeatureNotAName {
                dependency: name.to_owned(),
                feature: feature.clone(),
            });
        }
    }
    Ok(())
}

/// Check what each feature is called and includes, that each optional dependency can be
/// activated, and that no features include one another.
fn check_table(manifest: &Manifest) -> Result<(), FeatureTableError> {
    if let Some(name) = manifest.features.keys().find(|name| !is_name(name)) {
        return Err(FeatureTableError::InvalidName {
            feature: name.clone(),
        });
    }

    // A dependency declared optional in any table is optional.
    let mut optional: BTreeMap<&str, bool> = BTreeMap::new();
    for (name, dependency) in manifest.declared_dependencies() {
        *optional.entry(name).or_default() |= dependency.is_optional();
    }
    let table = FeatureTable::of(manifest);
    for (feature, values) in table.iter() {
        for value in values {
            check_value(feature, value, &table, &optional)?;
        }
    }

    let activatable: BTreeSet<&str> = table
        .iter()
        .flat_map(|(_, values)| values)
        .filter_map(|value| match value {
            FeatureValue::Dependency(dependency)
            | FeatureValue::DependencyFeature { dependency, .. } => Some(dependency.as_str()),
            FeatureValue::Feature(_) => None,
        })
        .collect();
    let unused = optional
        .iter()
        .find(|(name, is_optional)| **is_optional && !activatable.contains(**name));
    if let Some((dependency, _)) = unused {
        return Err(FeatureTableError::UnusedOptionalDependency {
            dependency: (*dependency).to_owned(),
        });
    }
    check_defines(&table)?;
    check_cycles(&table)
}

/// Refuse two features that source code would see as one.
fn check_defines(table: &FeatureTable) -> Result<(), FeatureTableError> {
    let mut defined: BTreeMap<String, &str> = BTreeMap::new();
    for (feature, _) in table.iter() {
        let define = feature_define(feature);
        if let Some(first) = defined.get(&define) {
            return Err(FeatureTableError::SharedDefine {
                first: (*first).to_owned(),
                second: feature.to_owned(),
                define,
            });
        }
        defined.insert(define, feature);
    }
    Ok(())
}

/// Whether `name` may name a feature.
fn is_name(name: &str) -> bool {
    let mut characters = name.chars();
    let starts = characters
        .next()
        .is_some_and(|first| is_xid_start(first) || first == '_' || first.is_ascii_digit());
    starts && characters.all(|next| is_xid_continue(next) || NAME_PUNCTUATION.contains(&next))
}

/// Check that one value of `feature` names what is there, optional where it has to be.
fn check_value(
    feature: &str,
    value: &FeatureValue,
    table: &FeatureTable,
    optional: &BTreeMap<&str, bool>,
) -> Result<(), FeatureTableError> {
    let malformed = || FeatureTableError::MalformedValue {
        feature: feature.to_owned(),
        value: value.to_string(),
    };
    let unknown_dependency = |dependency: &str| FeatureTableError::UnknownDependency {
        feature: feature.to_owned(),
        value: value.to_string(),
        dependency: dependency.to_owned(),
    };
    let not_optional = |dependency: &str| FeatureTableError::DependencyNotOptional {
        feature: feature.to_owned(),
        value: value.to_string(),
        dependency: dependency.to_owned(),
    };
    match value {
        FeatureValue::Feature(name) if name.is_empty() => Err(malformed()),
        FeatureValue::Feature(name) if table.contains(name) => Ok(()),
        FeatureValue::Feature(name) => match optional.get(name.as_str()) {
            None => Err(FeatureTableError::UnknownValue {
                feature: feature.to_owned(),
                value: name.clone(),
            }),
            Some(true) => Err(FeatureTableError::NoImplicitFeature {
                feature: feature.to_owned(),
                dependency: name.clone(),
            }),
            Some(false) => Err(not_optional(name)),
        },
        FeatureValue::Dependency(name) if name.is_empty() => Err(malformed()),
        FeatureValue::Dependency(name) => match optional.get(name.as_str()) {
            None => Err(unknown_dependency(name)),
            Some(false) => Err(not_optional(name)),
            Some(true) => Ok(()),
        },
        FeatureValue::DependencyFeature {
            dependency,
            feature: asked,
            weak,
        } => {
            let prefixed = matches!(FeatureValue::parse(dependency), FeatureValue::Dependency(_));
            let doubled = !matches!(FeatureValue::parse(asked), FeatureValue::Feature(_));
            if dependency.is_empty() || asked.is_empty() || prefixed || doubled {
                return Err(malformed());
            }
            match optional.get(dependency.as_str()) {
                None => Err(unknown_dependency(dependency)),
                Some(false) if *weak => Err(not_optional(dependency)),
                Some(_) => Ok(()),
            }
        }
    }
}

/// Refuse features that include one another, a feature including itself among them.
fn check_cycles(table: &FeatureTable) -> Result<(), FeatureTableError> {
    let mut cleared = BTreeSet::new();
    let mut path = Vec::new();
    for (feature, _) in table.iter() {
        follow(table, feature, &mut path, &mut cleared)?;
    }
    Ok(())
}

/// Walk the features `feature` includes, `path` holding those that led to it.
///
/// `cleared` holds the features already known to lead to no cycle.
fn follow<'a>(
    table: &'a FeatureTable,
    feature: &'a str,
    path: &mut Vec<&'a str>,
    cleared: &mut BTreeSet<&'a str>,
) -> Result<(), FeatureTableError> {
    if cleared.contains(feature) {
        return Ok(());
    }
    if let Some(start) = path.iter().position(|led| *led == feature) {
        let mut cycle: Vec<String> = path[start..].iter().map(|led| (*led).to_owned()).collect();
        cycle.push(feature.to_owned());
        return Err(FeatureTableError::Cycle { cycle });
    }
    path.push(feature);
    for value in table.get(feature).unwrap_or_default() {
        if let FeatureValue::Feature(included) = value {
            follow(table, included, path, cleared)?;
        }
    }
    path.pop();
    cleared.insert(feature);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate::validate;

    /// The violation of an application holding `tables`.
    fn violation(tables: &str) -> Option<ValidationError> {
        let text = format!(
            "[package]\nname = \"x\"\nversion = \"0.1.0\"\nlanguage = \"c\"\nkind = \"app\"\n{tables}"
        );
        validate(&Manifest::from_toml_str(&text).unwrap()).err()
    }

    /// The violation of the `[features]` of an application with these dependencies and features.
    fn table_violation(features: &str) -> Option<FeatureTableError> {
        let tables = format!(
            "[dependencies]\ncurl = {{ optional = true }}\nzlib = {{}}\n\n[features]\n{features}"
        );
        violation(&tables).map(|error| match error {
            ValidationError::Features(error) => error,
            other => panic!("expected a violation of [features], got {other:?}"),
        })
    }

    #[test]
    fn accepts_every_form_of_value() {
        for features in [
            "",
            "default = [\"tls\"]\ntls = []",
            "network = [\"dep:curl\"]",
            "curl = [\"dep:curl\", \"curl/ssl\"]",
            "tls = [\"curl/ssl\"]\nextra = [\"curl?/http2\", \"zlib/shared\"]",
            "1st = []\n_x = []\n\"c++20.a-b\" = []",
        ] {
            assert_eq!(table_violation(features), None, "{features}");
        }
    }

    #[test]
    fn refuses_a_value_naming_neither_a_feature_nor_a_dependency() {
        assert!(matches!(
            table_violation("tls = [\"ssl\"]"),
            Some(FeatureTableError::UnknownValue { feature, value })
                if feature == "tls" && value == "ssl",
        ));
        for features in [
            "tls = [\"dep:ssl\"]",
            "tls = [\"ssl/x\"]",
            "tls = [\"ssl?/x\"]",
        ] {
            assert!(
                matches!(
                    table_violation(features),
                    Some(FeatureTableError::UnknownDependency { dependency, .. })
                        if dependency == "ssl",
                ),
                "{features}",
            );
        }
    }

    #[test]
    fn refuses_an_optional_dependency_that_is_not_one() {
        for features in ["a = [\"dep:zlib\"]", "a = [\"zlib?/x\"]", "a = [\"zlib\"]"] {
            assert!(
                matches!(
                    table_violation(features),
                    Some(FeatureTableError::DependencyNotOptional { dependency, .. })
                        if dependency == "zlib",
                ),
                "{features}",
            );
        }
    }

    #[test]
    fn refuses_the_bare_name_of_a_dependency_left_without_a_feature() {
        assert_eq!(
            table_violation("a = [\"dep:curl\"]\nb = [\"curl\"]"),
            Some(FeatureTableError::NoImplicitFeature {
                feature: "b".to_owned(),
                dependency: "curl".to_owned(),
            }),
        );
    }

    #[test]
    fn refuses_an_optional_dependency_no_feature_can_activate() {
        assert_eq!(
            table_violation("curl = []"),
            Some(FeatureTableError::UnusedOptionalDependency {
                dependency: "curl".to_owned(),
            }),
        );
    }

    #[test]
    fn refuses_a_feature_including_itself_through_any_number_of_others() {
        let cycles = [
            ("a = [\"a\"]", vec!["a", "a"]),
            (
                "a = [\"b\"]\nb = [\"c\"]\nc = [\"a\"]",
                vec!["a", "b", "c", "a"],
            ),
            ("a = [\"b\"]\nb = [\"c\"]\nc = [\"b\"]", vec!["b", "c", "b"]),
        ];
        for (features, cycle) in cycles {
            assert_eq!(
                table_violation(features),
                Some(FeatureTableError::Cycle {
                    cycle: cycle.into_iter().map(str::to_owned).collect(),
                }),
                "{features}",
            );
        }
        // Two features that include a third make no cycle.
        assert_eq!(
            table_violation("a = [\"b\", \"c\"]\nb = [\"c\"]\nc = []"),
            None
        );
    }

    #[test]
    fn refuses_a_name_and_a_value_that_read_as_nothing() {
        for name in ["-a", "a b", "a/b", "\"\""] {
            let quoted = if name.starts_with('"') {
                name.to_owned()
            } else {
                format!("\"{name}\"")
            };
            assert!(
                matches!(
                    table_violation(&format!("{quoted} = []")),
                    Some(FeatureTableError::InvalidName { .. }),
                ),
                "{name}",
            );
        }
        for value in ["", "dep:", "curl/", "/x", "curl/a/b", "dep:curl/x"] {
            assert!(
                matches!(
                    table_violation(&format!("a = [\"{value}\"]")),
                    Some(FeatureTableError::MalformedValue { .. }),
                ),
                "{value:?}",
            );
        }
    }

    #[test]
    fn refuses_two_features_that_give_one_define() {
        for features in ["a-b = []\na_b = []", "Tls = []\ntls = []"] {
            assert!(
                matches!(
                    table_violation(features),
                    Some(FeatureTableError::SharedDefine { .. })
                ),
                "{features}",
            );
        }
        // The implicit feature of an optional dependency is one of them.
        assert!(matches!(
            table_violation("Curl = []\n"),
            Some(FeatureTableError::SharedDefine { define, .. }) if define == "CCPM_FEATURE_CURL",
        ));
    }

    #[test]
    fn refuses_a_requested_feature_that_is_not_a_name() {
        for requested in ["dep:x", "x/y", ""] {
            let tables = format!("[dependencies]\ncurl = {{ features = [\"{requested}\"] }}\n");

            assert!(
                matches!(
                    violation(&tables),
                    Some(ValidationError::RequestedFeatureNotAName { dependency, feature })
                        if dependency == "curl" && feature == requested,
                ),
                "{requested:?}",
            );
        }
    }

    #[test]
    fn refuses_an_optional_shared_dependency() {
        let manifest =
            Manifest::from_toml_str("[workspace.dependencies]\ncurl = { optional = true }\n")
                .unwrap();

        assert!(matches!(
            validate(&manifest),
            Err(ValidationError::OptionalWorkspaceDependency { dependency }) if dependency == "curl",
        ));
    }
}
