//! A registry server as a child process, and a client writing its own HTTP.

mod connection;
mod constants;
mod process;
mod registry;
mod response;

pub use connection::Connection;
pub use constants::TOKEN;
pub use process::{ccpkg, serve_to_exit, serve_until_logged};
pub use registry::{Registry, envelope};
