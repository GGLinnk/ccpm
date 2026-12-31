//! What every request is answered from.

use std::sync::Arc;

use ccpm_http::ByteLimit;
use tokio::sync::Semaphore;

use crate::auth::Tokens;
use crate::routes::args::PublishArgs;
use crate::schedule::MirrorService;
use crate::storage::Storage;

/// The registry a server serves.
pub struct Registry {
    pub(super) storage: Storage,
    pub(super) tokens: Tokens,
    pub(super) mirror: MirrorService,
    pub(super) publish_limit: ByteLimit,
    /// Held while a publish is decoded, which is what takes memory.
    pub(super) decoding: Option<Arc<Semaphore>>,
}

impl Registry {
    /// A registry over `storage`, writable with `tokens`.
    pub fn new(
        storage: Storage,
        tokens: Tokens,
        mirror: MirrorService,
        publish: &PublishArgs,
    ) -> Self {
        Registry {
            storage,
            tokens,
            mirror,
            publish_limit: publish.limit(),
            decoding: publish
                .concurrent()
                .map(|count| Arc::new(Semaphore::new(count))),
        }
    }

    /// The largest publish request accepted.
    pub fn publish_limit(&self) -> ByteLimit {
        self.publish_limit
    }
}
