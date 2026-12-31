//! Running the steps of a build graph that are out of date.

mod depfile;
mod execution;
mod executor;
mod staleness;

pub(crate) use execution::Execution;
pub(crate) use executor::execute;
