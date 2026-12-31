//! Format-preserving edits to a `ccpm.toml` manifest.

use toml_edit::{Array, DocumentMut, InlineTable, Item, TableLike, Value, value};

use crate::constants::{DEPENDENCIES, FEATURES, TARGETS};
use crate::error::{Error, Result};
use crate::feature::FeatureValue;
use crate::manifest::Dependency;

/// The keys of an entry that say how a package depends on it, whatever its source.
const FEATURE_KEYS: [&str; 3] = ["optional", "features", "default-features"];

/// Add or replace a dependency in a manifest's `[dependencies]` table,
/// preserving the surrounding formatting and comments.
///
/// A replaced entry keeps its `optional`, `features` and `default-features`,
/// unless `dependency` says otherwise, so `[features]` still finds what it names.
pub fn add_dependency(manifest_text: &str, name: &str, dependency: &Dependency) -> Result<String> {
    let mut document = parse(manifest_text)?;
    let table = document[DEPENDENCIES].or_insert(toml_edit::table());
    let added = with_feature_keys(dependency_item(dependency), table.get(name));
    table[name] = added;
    Ok(document.to_string())
}

/// Remove a dependency from a manifest's `[dependencies]` table.
///
/// When no table declares it any longer, `[features]` stops naming it.
/// Returns the text unchanged when the dependency is absent.
pub fn remove_dependency(manifest_text: &str, name: &str) -> Result<String> {
    let mut document = parse(manifest_text)?;
    let removed = document
        .get_mut(DEPENDENCIES)
        .and_then(Item::as_table_like_mut)
        .and_then(|table| table.remove(name))
        .is_some();
    if removed && !declared_by_a_target(&document, name) {
        forget_in_features(&mut document, name);
    }
    Ok(document.to_string())
}

/// `added`, with the feature keys of the entry it replaces that it does not set itself.
fn with_feature_keys(added: Item, replaced: Option<&Item>) -> Item {
    let Some(replaced) = replaced.and_then(Item::as_table_like) else {
        return added;
    };
    let kept: Vec<(&str, &Value)> = FEATURE_KEYS
        .iter()
        .filter_map(|key| Some((*key, replaced.get(key)?.as_value()?)))
        .collect();
    if kept.is_empty() {
        return added;
    }
    let mut table = match added.as_inline_table() {
        Some(table) => table.clone(),
        None => {
            let mut table = InlineTable::new();
            if let Some(requirement) = added.as_str() {
                table.insert("version", Value::from(requirement));
            }
            table
        }
    };
    for (key, kept) in kept {
        if !table.contains_key(key) {
            table.insert(key, kept.clone().decorated(" ", ""));
        }
    }
    table.fmt();
    value(table)
}

/// Whether the dependency table of any target declares `name`.
fn declared_by_a_target(document: &DocumentMut, name: &str) -> bool {
    document
        .get(TARGETS)
        .and_then(Item::as_table_like)
        .is_some_and(|targets| {
            targets.iter().any(|(_, spec)| {
                spec.as_table_like()
                    .and_then(|spec| spec.get(DEPENDENCIES))
                    .and_then(Item::as_table_like)
                    .is_some_and(|table| table.contains_key(name))
            })
        })
}

/// Drop from every feature the values naming the dependency `name`.
///
/// A bare `name` goes too, unless it is a feature the manifest declares.
fn forget_in_features(document: &mut DocumentMut, name: &str) {
    let Some(features) = document.get_mut(FEATURES).and_then(Item::as_table_like_mut) else {
        return;
    };
    let declared = features.contains_key(name);
    let names_it = |written: &Value| match written.as_str().map(FeatureValue::parse) {
        Some(FeatureValue::Feature(feature)) => !declared && feature == name,
        Some(
            FeatureValue::Dependency(dependency)
            | FeatureValue::DependencyFeature { dependency, .. },
        ) => dependency == name,
        None => false,
    };
    for values in arrays_of(features) {
        values.retain(|written| !names_it(written));
    }
}

/// Every array a table holds.
fn arrays_of(table: &mut dyn TableLike) -> impl Iterator<Item = &mut Array> {
    table.iter_mut().filter_map(|(_, item)| item.as_array_mut())
}

/// Parse manifest text into an editable document.
fn parse(manifest_text: &str) -> Result<DocumentMut> {
    manifest_text
        .parse()
        .map_err(|source| Error::Edit { source })
}

/// Render a dependency as a TOML value: a bare version string for the
/// shorthand form, an inline table otherwise.
fn dependency_item(dependency: &Dependency) -> Item {
    let mut table = InlineTable::new();
    match dependency {
        Dependency::Version(requirement) => return value(requirement.as_str()),
        Dependency::Registry(registry) => {
            if let Some(version) = &registry.version {
                table.insert("version", Value::from(version.as_str()));
            }
        }
        Dependency::Git(git) => {
            table.insert("git", Value::from(git.git.as_str()));
            if let Some(rev) = &git.rev {
                table.insert("rev", Value::from(rev.as_str()));
            }
        }
        Dependency::Path(path) => {
            table.insert("path", Value::from(path.path.display().to_string()));
        }
    }
    insert_links(&mut table, dependency.links());
    // A key left out says what these hold by default.
    if dependency.is_optional() {
        table.insert("optional", Value::from(true));
    }
    if !dependency.features().is_empty() {
        let features: Array = dependency.features().iter().map(String::as_str).collect();
        table.insert("features", Value::from(features));
    }
    if !dependency.uses_default_features() {
        table.insert("default-features", Value::from(false));
    }
    value(table)
}

/// Insert the optional `links` key into a dependency inline table.
fn insert_links(table: &mut InlineTable, links: Option<&str>) {
    if let Some(links) = links {
        table.insert("links", Value::from(links));
    }
}

#[cfg(test)]
mod tests {
    use crate::Manifest;

    use super::*;

    use crate::manifest::{GitDependency, PathDependency, RegistryDependency};

    const MANIFEST: &str = "[package]\n\
        name = \"x\"\n\
        version = \"0.1.0\"\n\
        language = \"cpp\"\n\
        kind = \"app\"\n\
        \n\
        # keep this comment\n\
        [dependencies]\n\
        existing = { links = \"existing\" }\n";

    #[test]
    fn adds_a_registry_dependency_and_preserves_comments() {
        let edited = add_dependency(
            MANIFEST,
            "switch-deko3d",
            &Dependency::Registry(RegistryDependency {
                links: Some("deko3d".to_owned()),
                ..RegistryDependency::default()
            }),
        )
        .unwrap();

        assert!(edited.contains("# keep this comment"));
        let manifest = Manifest::from_toml_str(&edited).unwrap();
        assert_eq!(
            manifest.dependencies.get("switch-deko3d").unwrap().links(),
            Some("deko3d"),
        );
        assert!(manifest.dependencies.contains_key("existing"));
    }

    #[test]
    fn adds_a_version_shorthand_as_a_bare_string() {
        let edited = add_dependency(
            MANIFEST,
            "switch-glm",
            &Dependency::Version(">=0.9".to_owned()),
        )
        .unwrap();

        assert!(edited.contains("switch-glm = \">=0.9\""));
        let manifest = Manifest::from_toml_str(&edited).unwrap();
        assert_eq!(
            manifest.dependencies.get("switch-glm"),
            Some(&Dependency::Version(">=0.9".to_owned())),
        );
    }

    #[test]
    fn adds_a_git_dependency_with_a_revision() {
        let edited = add_dependency(
            MANIFEST,
            "nxdisplaylib",
            &Dependency::Git(GitDependency {
                rev: Some("main".to_owned()),
                ..GitDependency::new("https://example.invalid/lib.git")
            }),
        )
        .unwrap();

        let manifest = Manifest::from_toml_str(&edited).unwrap();
        assert!(matches!(
            manifest.dependencies.get("nxdisplaylib"),
            Some(Dependency::Git(GitDependency { rev: Some(rev), .. })) if rev == "main",
        ));
    }

    #[test]
    fn removes_a_dependency() {
        let edited = remove_dependency(MANIFEST, "existing").unwrap();
        let manifest = Manifest::from_toml_str(&edited).unwrap();
        assert!(!manifest.dependencies.contains_key("existing"));
    }

    #[test]
    fn removing_an_absent_dependency_leaves_the_text_unchanged() {
        assert_eq!(remove_dependency(MANIFEST, "absent").unwrap(), MANIFEST);
    }

    #[test]
    fn writes_the_keys_of_features_a_dependency_holds() {
        let dependency = Dependency::Path(PathDependency {
            optional: true,
            features: vec!["tls".to_owned()],
            default_features: false,
            ..PathDependency::new("libs/net")
        });

        let edited = add_dependency(MANIFEST, "net", &dependency).unwrap();

        let manifest = Manifest::from_toml_str(&edited).unwrap();
        assert_eq!(manifest.dependencies.get("net"), Some(&dependency));
    }

    /// A manifest whose features name its two dependencies every way.
    const WITH_FEATURES: &str = "[package]\n\
        name = \"x\"\n\
        version = \"0.1.0\"\n\
        language = \"cpp\"\n\
        kind = \"app\"\n\
        \n\
        [dependencies]\n\
        curl = { optional = true, features = [\"ssl\"] }\n\
        zlib = { optional = true }\n\
        \n\
        [features]\n\
        network = [\"dep:curl\", \"curl/http2\", \"curl?/ftp\", \"zlib\"]\n\
        tls = [\"curl\"]\n";

    #[test]
    fn a_replaced_dependency_keeps_what_features_it_takes_part_in() {
        let replaced = add_dependency(
            WITH_FEATURES,
            "curl",
            &Dependency::Version(">=8".to_owned()),
        )
        .unwrap();

        let manifest = Manifest::from_toml_str(&replaced).unwrap();
        let curl = &manifest.dependencies["curl"];
        assert_eq!(curl.version(), Some(">=8"));
        assert!(curl.is_optional(), "{replaced}");
        assert_eq!(curl.features(), ["ssl"]);
    }

    #[test]
    fn a_removed_dependency_leaves_no_feature_naming_it() {
        let edited = remove_dependency(WITH_FEATURES, "curl").unwrap();

        let manifest = Manifest::from_toml_str(&edited).unwrap();
        assert_eq!(manifest.features["network"], ["zlib"]);
        assert!(manifest.features["tls"].is_empty());
        manifest.validate().expect("the manifest still loads");
    }

    #[test]
    fn a_dependency_a_target_still_declares_stays_in_the_features() {
        let overlaid = format!(
            "{WITH_FEATURES}\n[targets.pc]\nbackends = [\"gcc\"]\n\n\
             [targets.pc.dependencies]\ncurl = {{ optional = true }}\n"
        );

        let edited = remove_dependency(&overlaid, "curl").unwrap();

        let manifest = Manifest::from_toml_str(&edited).unwrap();
        assert_eq!(manifest.features["tls"], ["curl"]);
    }
}
