//! The registry server, driven over its HTTP interface.

mod answers;
mod connections;
mod publish;
mod refusals;
mod startup;
#[cfg(unix)]
mod stopping;
mod support;
