//! The plugin's handshake and request-serving loop.

use std::io::{Read, Write};

use anyhow::{Context, Result};
use ccpm_core::Target;
use ccpm_plugin_protocol::{
    Capability, Hello, PROTOCOL_VERSION, Ready, Request, read_message, write_message,
};

use crate::dispatch::dispatch;
use crate::environment::Environment;

/// Serve plugin requests over `reader`/`writer` until the host disconnects.
pub(crate) fn serve<R: Read, W: Write>(
    mut reader: R,
    mut writer: W,
    environment: &Environment,
) -> Result<()> {
    let _hello: Hello = read_message(&mut reader).context("reading the host handshake")?;
    write_message(&mut writer, &ready()).context("writing the plugin handshake")?;

    let capabilities = environment.capabilities();
    loop {
        let request: Request = match read_message(&mut reader) {
            Ok(request) => request,
            // A read failure here is the host closing the connection.
            Err(_) => return Ok(()),
        };
        let response = dispatch(&request, &capabilities);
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
