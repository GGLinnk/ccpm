//! Every feature a package has.

use std::collections::{BTreeMap, BTreeSet};

use crate::feature::FeatureValue;
use crate::manifest::Manifest;

/// The features of a package and what each enables.
///
/// They are those `[features]` declares, and one for each optional dependency nothing names with `dep:`.
/// Such an implicit feature has the name of the dependency, and enables it alone.
/// A declared feature of the same name takes its place.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeatureTable(BTreeMap<String, Vec<FeatureValue>>);

impl FeatureTable {
    /// The feature of a package that is active unless its user says otherwise.
    pub const DEFAULT: &'static str = "default";

    /// The features of a manifest, whatever the target of its dependencies.
    pub fn of(manifest: &Manifest) -> Self {
        let mut features: BTreeMap<String, Vec<FeatureValue>> = manifest
            .features
            .iter()
            .map(|(name, values)| {
                let values = values.iter().map(|value| FeatureValue::parse(value));
                (name.clone(), values.collect())
            })
            .collect();
        let named: BTreeSet<String> = features
            .values()
            .flatten()
            .filter_map(|value| match value {
                FeatureValue::Dependency(dependency) => Some(dependency.clone()),
                FeatureValue::Feature(_) | FeatureValue::DependencyFeature { .. } => None,
            })
            .collect();
        for (dependency, declared) in manifest.declared_dependencies() {
            if declared.is_optional() && !named.contains(dependency) {
                features
                    .entry(dependency.to_owned())
                    .or_insert_with(|| vec![FeatureValue::Dependency(dependency.to_owned())]);
            }
        }
        FeatureTable(features)
    }

    /// What the feature `name` enables, none when the package has no such feature.
    pub fn get(&self, name: &str) -> Option<&[FeatureValue]> {
        self.0.get(name).map(Vec::as_slice)
    }

    /// Whether the package has the feature `name`.
    pub fn contains(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    /// Every feature with what it enables, in order of name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[FeatureValue])> {
        self.0
            .iter()
            .map(|(name, values)| (name.as_str(), values.as_slice()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(tables: &str) -> FeatureTable {
        let text = format!(
            "[package]\nname = \"x\"\nversion = \"0.1.0\"\nlanguage = \"c\"\nkind = \"app\"\n{tables}"
        );
        FeatureTable::of(&Manifest::from_toml_str(&text).unwrap())
    }

    fn names(table: &FeatureTable) -> Vec<&str> {
        table.iter().map(|(name, _)| name).collect()
    }

    #[test]
    fn an_optional_dependency_of_any_target_is_a_feature() {
        let table = table(
            "[dependencies]\ncurl = { optional = true }\nzlib = {}\n\n\
             [targets.pc]\nbackends = [\"gcc\"]\n\n\
             [targets.pc.dependencies]\nsdl = { optional = true }\n",
        );

        assert_eq!(names(&table), ["curl", "sdl"]);
        assert_eq!(
            table.get("curl").unwrap(),
            [FeatureValue::Dependency("curl".to_owned())]
        );
    }

    #[test]
    fn a_dependency_named_with_dep_is_no_feature_of_its_own() {
        let table = table(
            "[dependencies]\ncurl = { optional = true }\n\n[features]\nnetwork = [\"dep:curl\"]\n",
        );

        assert_eq!(names(&table), ["network"]);
    }

    #[test]
    fn a_declared_feature_takes_the_place_of_the_implicit_one() {
        let table = table(
            "[dependencies]\ncurl = { optional = true }\n\n\
             [features]\ncurl = [\"dep:curl\", \"tls\"]\ntls = []\n",
        );

        assert_eq!(names(&table), ["curl", "tls"]);
        assert_eq!(table.get("curl").unwrap().len(), 2);
    }
}
