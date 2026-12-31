//! What the registry accepts from a client, checked before it names a file.

mod error;
mod package_name;
mod text;
mod version;

pub use error::{InputError, PublishRejection};
pub use package_name::check_package_name;
pub use text::check_length;
pub use version::{check_published_version, check_stored_version};
