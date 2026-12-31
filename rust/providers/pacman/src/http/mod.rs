//! HTTPS fetching for repository databases and package archives.

mod client;

pub(crate) use client::HttpFetcher;
