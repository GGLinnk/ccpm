//! Manifest schema validation.

mod constants;
mod error;
mod features;
mod package_name;
mod schema;

pub use error::{FeatureTableError, ValidationError};
pub use schema::validate;
