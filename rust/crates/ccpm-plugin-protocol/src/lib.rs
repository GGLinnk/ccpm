//! The ccpm host/plugin wire protocol.
//!
//! ccpm and a plugin exchange length-prefixed JSON frames over the plugin's
//! standard input and output. This crate owns the framing, the handshake
//! that opens every session, and the protocol version. Per-capability
//! request and response messages are added as each capability is wired
//! through the subprocess backend.

mod capability;
mod error;
mod frame;
mod handshake;
mod remote_error;
mod reply;
mod request;

pub use capability::Capability;
pub use error::{Error, Result};
pub use frame::{read_message, write_message};
pub use handshake::{Hello, Ready, check_version};
pub use remote_error::RemoteError;
pub use reply::{Reply, Response};
pub use request::Request;

/// The host/plugin protocol version this build of ccpm speaks.
pub const PROTOCOL_VERSION: u32 = 1;
