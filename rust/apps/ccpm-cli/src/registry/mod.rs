//! The registry a command addresses, and the token given for it.

mod config;
mod credentials;
mod defaults;
mod selection;

pub use credentials::Credentials;
pub use selection::{login_registry, publish_registry};
