//! The targets the plugin builds for.

use ccpm_core::Target;

/// The targets the plugin builds for, as its handshake declares them.
pub(crate) fn provided_targets() -> Vec<Target> {
    vec![Target::new("switch").expect("\"switch\" is a valid target identifier")]
}
