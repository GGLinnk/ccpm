//! What a manifest writes beside `workspace = true` in a dependency table.

use serde::Deserialize;

use crate::manifest::{Dependency, RegistryDependency};

/// The member's side of an inherited dependency.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(super) struct MemberEntry {
    /// The marker, which only `true` makes inherit.
    pub workspace: bool,
    /// Whether this member leaves the dependency out until a feature activates it.
    #[serde(default)]
    optional: bool,
    /// The features this member asks for, beside those of the root.
    #[serde(default)]
    features: Vec<String>,
    /// Whether this member asks for the `default` feature, the root's answer when it says nothing.
    default_features: Option<bool>,
}

impl MemberEntry {
    /// The dependency the member declares, from the one the root shares.
    ///
    /// `optional` is the member's, and the features are those of both.
    /// The member's `default-features` wins when it sets one.
    pub(super) fn applied_to(self, shared: Dependency) -> Dependency {
        let says_nothing =
            !self.optional && self.features.is_empty() && self.default_features.is_none();
        let mut declared = match shared {
            // The shorthand holds no key to say anything in.
            Dependency::Version(requirement) if says_nothing => {
                return Dependency::Version(requirement);
            }
            Dependency::Version(requirement) => Dependency::Registry(RegistryDependency {
                version: Some(requirement),
                ..RegistryDependency::default()
            }),
            detailed @ (Dependency::Registry(_) | Dependency::Git(_) | Dependency::Path(_)) => {
                detailed
            }
        };
        let (optional, features, default_features) = match &mut declared {
            // Made a table above.
            Dependency::Version(_) => return declared,
            Dependency::Registry(registry) => (
                &mut registry.optional,
                &mut registry.features,
                &mut registry.default_features,
            ),
            Dependency::Git(git) => (
                &mut git.optional,
                &mut git.features,
                &mut git.default_features,
            ),
            Dependency::Path(path) => (
                &mut path.optional,
                &mut path.features,
                &mut path.default_features,
            ),
        };
        *optional = self.optional;
        features.extend(self.features);
        if let Some(asked) = self.default_features {
            *default_features = asked;
        }
        declared
    }
}
