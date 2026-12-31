//! What is asked of the packages at the roots of a graph.

use std::collections::BTreeSet;

use ccpm_manifest::FeatureValue;

use crate::features::ActivationError;

/// The features asked of the root packages of a graph.
///
/// The default asks each for its `default` feature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureRequest {
    /// The values named one by one.
    pub(super) values: BTreeSet<FeatureValue>,
    /// Whether every feature is asked for.
    pub(super) all_features: bool,
    /// Whether the `default` feature is asked for.
    pub(super) default_features: bool,
}

impl Default for FeatureRequest {
    fn default() -> Self {
        FeatureRequest {
            values: BTreeSet::new(),
            all_features: false,
            default_features: true,
        }
    }
}

impl FeatureRequest {
    /// Every feature of every root, which is the graph a lockfile records.
    pub fn all() -> Self {
        FeatureRequest {
            all_features: true,
            ..FeatureRequest::default()
        }
    }

    /// A request as the command line writes one.
    ///
    /// Each entry of `written` holds values separated by commas or spaces.
    ///
    /// # Errors
    ///
    /// [`ActivationError::DependencyRequested`] and [`ActivationError::MalformedRequest`].
    pub fn new(
        written: &[String],
        all_features: bool,
        default_features: bool,
    ) -> Result<Self, ActivationError> {
        let values = written
            .iter()
            .flat_map(|entry| entry.split(|next: char| next == ',' || next.is_whitespace()))
            .filter(|value| !value.is_empty())
            .map(requested)
            .collect::<Result<_, _>>()?;
        Ok(FeatureRequest {
            values,
            all_features,
            default_features,
        })
    }
}

/// One value of the command line.
fn requested(written: &str) -> Result<FeatureValue, ActivationError> {
    let value = FeatureValue::parse(written);
    let readable = match &value {
        FeatureValue::Feature(_) => true,
        FeatureValue::Dependency(_) => {
            return Err(ActivationError::DependencyRequested {
                value: written.to_owned(),
            });
        }
        FeatureValue::DependencyFeature {
            dependency,
            feature,
            ..
        } => {
            let plain = |name: &str| matches!(FeatureValue::parse(name), FeatureValue::Feature(name) if !name.is_empty());
            plain(dependency) && plain(feature)
        }
    };
    if !readable {
        return Err(ActivationError::MalformedRequest {
            value: written.to_owned(),
        });
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(written: &str) -> Result<FeatureRequest, ActivationError> {
        FeatureRequest::new(&[written.to_owned()], false, true)
    }

    #[test]
    fn separates_the_values_at_commas_and_spaces() {
        let asked = request(" tls,net/ssl  net?/http2,").unwrap();

        let mut values: Vec<String> = asked.values.iter().map(ToString::to_string).collect();
        values.sort();
        assert_eq!(values, ["net/ssl", "net?/http2", "tls"]);
        assert!(request("").unwrap().values.is_empty());
    }

    #[test]
    fn refuses_what_only_a_manifest_may_write_and_what_reads_as_nothing() {
        assert_eq!(
            request("dep:curl"),
            Err(ActivationError::DependencyRequested {
                value: "dep:curl".to_owned(),
            }),
        );
        for written in ["curl/", "/ssl", "a/b/c"] {
            assert_eq!(
                request(written),
                Err(ActivationError::MalformedRequest {
                    value: written.to_owned(),
                }),
            );
        }
    }
}
