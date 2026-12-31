//! What a step of a build answers: the file it made and what its tools reported.

mod built_file;
mod diagnostic;

pub use built_file::BuiltFile;
pub use diagnostic::Diagnostic;
