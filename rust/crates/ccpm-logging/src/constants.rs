//! The constants of the crate.

/// Log targets whose trace records dump the bytes on the wire, credentials included.
///
/// `ureq-proto` writes every request header this way, `Authorization` among them.
pub(crate) const WIRE_DUMP_TARGETS: &[&str] = &["ureq_proto"];
