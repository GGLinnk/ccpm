//! A plugin that answers the handshake and the toolchain query, for the tests of `ccpm`.
//!
//! `FAKE_PLUGIN_TOOLCHAIN` chooses what it says about its toolchain.
//! `FAKE_PLUGIN_PROTOCOL` makes it speak another protocol version than the current one.

use std::collections::BTreeMap;
use std::env;
use std::io;

use ccpm_core::Target;
use ccpm_plugin_protocol::{
    Capability, Error, PROTOCOL_VERSION, Ready, RemoteError, Request, Response, read_message,
    write_message,
};

/// What the fake plugin reads of the host's opening message.
#[derive(serde::Deserialize)]
struct Greeting {
    #[serde(default)]
    log: Option<BTreeMap<String, String>>,
}

fn main() -> Result<(), Error> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let greeting: Greeting = read_message(&mut input)?;
    match greeting.log {
        Some(log) => eprintln!("fake plugin log settings: {log:?}"),
        None => eprintln!("fake plugin log settings: none"),
    }
    write_message(
        &mut output,
        &Ready {
            protocol_version: spoken_protocol(),
            name: "fake".to_owned(),
            version: "0.0.0".to_owned(),
            targets: vec![Target::new("switch").expect("\"switch\" is a valid target identifier")],
            capabilities: vec![
                Capability::Package,
                Capability::Build,
                Capability::Packaging,
                Capability::Debug,
            ],
        },
    )?;
    loop {
        let _request: Request = match read_message(&mut input) {
            Ok(request) => request,
            Err(Error::Disconnected) => return Ok(()),
            Err(error) => return Err(error),
        };
        let response: Response = Err(toolchain_refusal());
        write_message(&mut output, &response)?;
    }
}

/// The protocol version the handshake declares.
fn spoken_protocol() -> u32 {
    env::var("FAKE_PLUGIN_PROTOCOL")
        .ok()
        .and_then(|version| version.parse().ok())
        .unwrap_or(PROTOCOL_VERSION)
}

/// The error answering the toolchain query.
fn toolchain_refusal() -> RemoteError {
    match env::var("FAKE_PLUGIN_TOOLCHAIN").as_deref() {
        Ok("missing") => RemoteError::ToolchainNotInstalled,
        _ => RemoteError::failed("the toolchain database is corrupt"),
    }
}
