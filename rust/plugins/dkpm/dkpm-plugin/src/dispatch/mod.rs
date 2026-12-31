//! Translating plugin requests into native-backend calls.

mod capabilities;
mod toolchain_capabilities;
mod translate;

pub(crate) use capabilities::Capabilities;
pub(crate) use toolchain_capabilities::ToolchainCapabilities;
pub(crate) use translate::dispatch;
