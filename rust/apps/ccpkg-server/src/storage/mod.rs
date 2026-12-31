//! The registry's storage and the outcomes of its mutations.

mod add_outcome;
mod data_directory;
mod yank_outcome;

pub use add_outcome::AddOutcome;
pub use data_directory::Storage;
pub use yank_outcome::YankOutcome;
