//! The `default-features` key of a dependency, which is on unless a manifest turns it off.

/// What the key holds when a manifest leaves it out.
pub(super) fn enabled() -> bool {
    true
}

/// Whether the key holds what leaving it out says.
pub(super) fn is_enabled(default_features: &bool) -> bool {
    *default_features
}
