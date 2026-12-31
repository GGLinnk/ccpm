//! Manifest schema validation.

mod constants;
mod error;
mod package_name;
mod schema;

pub use error::ValidationError;
pub use schema::validate;
