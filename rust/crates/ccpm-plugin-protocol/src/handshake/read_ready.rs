//! Reading the plugin's reply, whatever protocol it speaks.

use std::io::Read;

use serde::Deserialize;
use serde_json::Value;

use crate::PROTOCOL_VERSION;
use crate::error::Result;
use crate::frame::read_message;
use crate::handshake::{Ready, check_version};

/// The one field the handshake reply of every release carries.
#[derive(Deserialize)]
struct Versioned {
    protocol_version: u32,
}

/// Read the plugin's handshake reply, refusing another protocol version before anything else.
///
/// The rest of a reply of another version is not read, since its shape may differ.
///
/// # Errors
///
/// [`Error::VersionMismatch`](crate::Error::VersionMismatch) for another version.
/// Otherwise the failures of [`read_message`].
pub fn read_ready<R: Read>(reader: &mut R) -> Result<Ready> {
    let reply: Value = read_message(reader)?;
    let Versioned { protocol_version } = Versioned::deserialize(&reply)?;
    check_version(PROTOCOL_VERSION, protocol_version)?;
    Ok(serde_json::from_value(reply)?)
}
