//! Why the `[features]` table of a manifest cannot be used.

/// A `[features]` table that names what is not there, or that no dependency can follow.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum FeatureTableError {
    /// A feature has a name no feature may have.
    #[error(
        "{feature:?} is no feature name: it starts with a letter, a digit or `_`, \
         and goes on with those, `-`, `+` and `.`"
    )]
    InvalidName {
        /// The name refused.
        feature: String,
    },

    /// A value holds an empty name, two `/`, or `dep:` with a `/`.
    #[error("feature `{feature}` includes `{value}`, which reads as no value of a feature")]
    MalformedValue {
        /// The feature holding the value.
        feature: String,
        /// The value.
        value: String,
    },

    /// A feature includes a name that is neither a feature nor a dependency.
    #[error("feature `{feature}` includes `{value}`, which is neither a feature nor a dependency")]
    UnknownValue {
        /// The feature holding the value.
        feature: String,
        /// The value.
        value: String,
    },

    /// A value names a dependency no `[dependencies]` table declares.
    #[error("feature `{feature}` includes `{value}`, but `{dependency}` is not a dependency")]
    UnknownDependency {
        /// The feature holding the value.
        feature: String,
        /// The value.
        value: String,
        /// The name it takes for a dependency.
        dependency: String,
    },

    /// A value treats as optional a dependency that is not.
    #[error(
        "feature `{feature}` includes `{value}`, but `{dependency}` is not an optional dependency; \
         add `optional = true` to it"
    )]
    DependencyNotOptional {
        /// The feature holding the value.
        feature: String,
        /// The value.
        value: String,
        /// The dependency.
        dependency: String,
    },

    /// A feature includes by its bare name a dependency that `dep:` left without a feature.
    #[error(
        "feature `{feature}` includes `{dependency}`, an optional dependency with no feature \
         of its own since `dep:{dependency}` names it; write `dep:{dependency}`"
    )]
    NoImplicitFeature {
        /// The feature holding the value.
        feature: String,
        /// The dependency.
        dependency: String,
    },

    /// An optional dependency no feature can activate.
    #[error(
        "optional dependency `{dependency}` is in no feature; include `dep:{dependency}` in one"
    )]
    UnusedOptionalDependency {
        /// The dependency.
        dependency: String,
    },

    /// Two features whose names give one preprocessor define.
    #[error(
        "features `{first}` and `{second}` would both be the define {define}, \
         so no source could tell them apart; rename one"
    )]
    SharedDefine {
        /// The feature whose name comes first.
        first: String,
        /// The other one.
        second: String,
        /// The define both give.
        define: String,
    },

    /// Features that include one another.
    #[error("features include one another in a cycle: {}", .cycle.join(" -> "))]
    Cycle {
        /// The features of the cycle, the first repeated at the end.
        cycle: Vec<String>,
    },
}
