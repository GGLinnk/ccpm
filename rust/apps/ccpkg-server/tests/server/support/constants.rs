//! The constants of the test support.

use std::time::Duration;

/// The API token the registry accepts.
pub const TOKEN: &str = "test-api-token";

/// How long the server may take to listen, to answer or to exit.
pub const PATIENCE: Duration = Duration::from_secs(30);

/// How often the server is polled while waiting for it.
pub const POLL_INTERVAL: Duration = Duration::from_millis(20);

/// What the server logs once it accepts connections, its address among the fields.
pub const SERVING: &str = "serving the ccpkg registry";
