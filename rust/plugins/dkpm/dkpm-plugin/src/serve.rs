//! The plugin's handshake and request-serving loop.

use std::io::{Read, Write};

use anyhow::{Context, Result};
use ccpm_core::Target;
use ccpm_plugin_protocol::{
    Capability, Error, Hello, PROTOCOL_VERSION, Ready, RemoteError, Request, read_message,
    write_message,
};

use crate::dispatch::dispatch;
use crate::environment::Environment;

/// Read the host's handshake, which carries the settings of the session.
pub(crate) fn read_hello<R: Read>(reader: &mut R) -> Result<Hello> {
    read_message(reader).context("reading the host handshake")
}

/// Answer the handshake, then serve requests over `reader`/`writer` until the host disconnects.
///
/// A request that cannot be read is answered with an error, and the next one served.
///
/// # Errors
///
/// A broken frame or a failed transport ends the session with an error.
pub(crate) fn serve<R: Read, W: Write>(
    mut reader: R,
    mut writer: W,
    environment: &Environment,
) -> Result<()> {
    write_message(&mut writer, &ready()).context("writing the plugin handshake")?;

    let capabilities = environment.capabilities();
    loop {
        let response = match read_message::<_, Request>(&mut reader) {
            Ok(request) => dispatch(&request, &capabilities),
            Err(Error::Disconnected) => return Ok(()),
            Err(Error::Json(error)) => {
                tracing::error!(%error, "unreadable request");
                Err(RemoteError::failed(format!("unreadable request: {error}")))
            }
            Err(error) => return Err(error).context("reading a plugin request"),
        };
        write_message(&mut writer, &response).context("writing a plugin reply")?;
    }
}

/// The plugin's handshake reply, declaring its identity and capabilities.
fn ready() -> Ready {
    Ready {
        protocol_version: PROTOCOL_VERSION,
        name: "dkpm".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        targets: vec![Target::new("switch").expect("\"switch\" is a valid target identifier")],
        capabilities: vec![
            Capability::Package,
            Capability::Build,
            Capability::Packaging,
            Capability::Debug,
        ],
    }
}
