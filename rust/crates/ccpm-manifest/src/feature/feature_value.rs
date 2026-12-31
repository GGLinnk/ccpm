//! One item a feature enables.

use std::fmt;

/// The prefix naming an optional dependency rather than a feature.
const DEPENDENCY_PREFIX: &str = "dep:";

/// What separates a dependency from the feature asked of it.
const FEATURE_SEPARATOR: char = '/';

/// What marks a feature asked of a dependency only when something else activates it.
const WEAK_MARK: char = '?';

/// One item of a feature, in the syntax of cargo.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum FeatureValue {
    /// `name`: a feature of the same package.
    Feature(String),
    /// `dep:name`: an optional dependency.
    Dependency(String),
    /// `name/feature`, or `name?/feature` when `weak`: a feature of a dependency.
    DependencyFeature {
        /// The dependency, under the name its `[dependencies]` entry has.
        dependency: String,
        /// The feature asked of it.
        feature: String,
        /// Whether the feature waits for something else to activate the dependency.
        weak: bool,
    },
}

impl FeatureValue {
    /// Read a value as it is written.
    ///
    /// Every text reads as some value, whose names the caller checks.
    pub fn parse(written: &str) -> Self {
        if let Some((dependency, feature)) = written.split_once(FEATURE_SEPARATOR) {
            let weak = dependency.strip_suffix(WEAK_MARK);
            return FeatureValue::DependencyFeature {
                dependency: weak.unwrap_or(dependency).to_owned(),
                feature: feature.to_owned(),
                weak: weak.is_some(),
            };
        }
        match written.strip_prefix(DEPENDENCY_PREFIX) {
            Some(dependency) => FeatureValue::Dependency(dependency.to_owned()),
            None => FeatureValue::Feature(written.to_owned()),
        }
    }
}

impl fmt::Display for FeatureValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FeatureValue::Feature(feature) => formatter.write_str(feature),
            FeatureValue::Dependency(dependency) => {
                write!(formatter, "{DEPENDENCY_PREFIX}{dependency}")
            }
            FeatureValue::DependencyFeature {
                dependency,
                feature,
                weak,
            } => {
                formatter.write_str(dependency)?;
                if *weak {
                    write!(formatter, "{WEAK_MARK}")?;
                }
                write!(formatter, "{FEATURE_SEPARATOR}{feature}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(dependency: &str, feature: &str, weak: bool) -> FeatureValue {
        FeatureValue::DependencyFeature {
            dependency: dependency.to_owned(),
            feature: feature.to_owned(),
            weak,
        }
    }

    #[test]
    fn reads_each_form_of_cargo_and_writes_it_back() {
        let forms = [
            ("tls", FeatureValue::Feature("tls".to_owned())),
            ("dep:curl", FeatureValue::Dependency("curl".to_owned())),
            ("curl/ssl", of("curl", "ssl", false)),
            ("curl?/ssl", of("curl", "ssl", true)),
        ];

        for (written, value) in forms {
            assert_eq!(FeatureValue::parse(written), value);
            assert_eq!(value.to_string(), written);
        }
    }
}
