//! The defaults of the registry settings.

/// The name of the token file ccpm does not read, inside `~/.ccpm`.
pub(super) const UNREAD_TOKEN_FILE: &str = "ccpkg-token";

/// The registry addressed when neither the command line nor a configuration file names one.
pub(super) const DEFAULT_REGISTRY: &str = "https://pkg.ccpm-rs.com";
