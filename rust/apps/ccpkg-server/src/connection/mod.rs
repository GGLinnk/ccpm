//! The connections of the server: their number, their time, their bodies and their end.

mod args;
mod constants;
mod defaults;
mod drain;
mod drain_limits;
mod error;
mod limits;
mod lingering_stream;
mod listener;
mod pace;
mod pace_limits;
mod request_body;
mod stop_signal;
mod within;

pub use args::ConnectionArgs;
pub use error::{BodyError, ServeError};
pub use listener::listen;
pub use request_body::RequestBody;
