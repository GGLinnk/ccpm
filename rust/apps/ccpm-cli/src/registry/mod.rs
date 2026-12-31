//! The registry a command addresses, and the token given for it.

mod config;
mod credentials;
mod defaults;
mod selection;
mod unread_token;

pub use credentials::Credentials;
pub use selection::{login_registry, publish_registry};
pub use unread_token::warn_of_unread_token;
