//! The constants of the crate.

/// The filter of a process nothing asked for another one.
pub const DEFAULT_LOG_FILTER: &str = "info";

/// Log targets whose trace records dump the bytes on the wire, credentials included.
///
/// `ureq-proto` writes every request header this way, `Authorization` among them.
pub(crate) const WIRE_DUMP_TARGETS: &[&str] = &["ureq_proto"];
