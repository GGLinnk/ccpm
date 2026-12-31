//! The settings of publishing.

use ccpm_http::ByteLimit;

use crate::routes::defaults::{DEFAULT_MAX_CONCURRENT_PUBLISHES, DEFAULT_MAX_PUBLISH_BODY};

/// What bounds the publishes.
#[derive(clap::Args)]
pub struct PublishArgs {
    /// The largest publish request accepted, in bytes.
    #[arg(
        long,
        env = "CCPKG_MAX_PUBLISH_BYTES",
        default_value_t = DEFAULT_MAX_PUBLISH_BODY.bytes(),
    )]
    max_publish_bytes: u64,
    /// Most publishes decoded at once, each holding about twice its body in memory; 0 lifts the limit.
    #[arg(
        long,
        env = "CCPKG_MAX_CONCURRENT_PUBLISHES",
        default_value_t = DEFAULT_MAX_CONCURRENT_PUBLISHES,
    )]
    max_concurrent_publishes: usize,
}

impl PublishArgs {
    /// The largest publish request accepted.
    pub fn limit(&self) -> ByteLimit {
        ByteLimit::new(self.max_publish_bytes)
    }

    /// Most publishes decoded at once, `None` when their number has no limit.
    pub(super) fn concurrent(&self) -> Option<usize> {
        (self.max_concurrent_publishes > 0).then_some(self.max_concurrent_publishes)
    }
}
