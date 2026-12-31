//! Serving the registry over HTTP.

use std::net::TcpListener;
use std::sync::Arc;

use crate::connection::{self, ConnectionArgs, ServeError};
use crate::routes::{self, Registry};

/// Serve `registry` at `address` until the host asks the process to stop.
///
/// The address is bound before the runtime starts, which serves the connections alone.
///
/// # Errors
///
/// A [`ServeError`].
pub fn serve(
    address: &str,
    registry: Registry,
    connections: &ConnectionArgs,
) -> Result<(), ServeError> {
    let bind_failed = |source| ServeError::Bind {
        address: address.to_owned(),
        source,
    };
    let listener = TcpListener::bind(address).map_err(bind_failed)?;
    listener.set_nonblocking(true).map_err(ServeError::Listen)?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(ServeError::Runtime)?;
    let publish_limit = registry.publish_limit();
    let registry = Arc::new(registry);
    let served = runtime.block_on(async {
        let listener = tokio::net::TcpListener::from_std(listener).map_err(ServeError::Listen)?;
        // The port the host chose, when the address asked for any.
        let addr = listener.local_addr().map_err(ServeError::Listen)?;
        tracing::info!(
            %addr,
            version = env!("CARGO_PKG_VERSION"),
            %publish_limit,
            "serving the ccpkg registry",
        );
        connection::listen(listener, connections, publish_limit, move |request| {
            routes::route(Arc::clone(&registry), request)
        })
        .await
    });
    // Storage writes land by a rename, so work cut here leaves nothing half written.
    runtime.shutdown_background();
    served
}
