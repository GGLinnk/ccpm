//! What the registry accepts from a client, checked before it names a file.

mod error;
mod record;
mod text;
mod version;

pub use error::{InputError, PublishRejection};
pub use record::{check_edges, check_named_once, check_record};
pub use version::{check_published_version, check_stored_version};
