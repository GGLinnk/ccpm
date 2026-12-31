//! The fixed values of the HTTP interface.

pub(crate) const STATUS_OK: u16 = 200;
pub(crate) const STATUS_CREATED: u16 = 201;
pub(crate) const STATUS_ACCEPTED: u16 = 202;
pub(crate) const STATUS_BAD_REQUEST: u16 = 400;
pub(crate) const STATUS_UNAUTHORIZED: u16 = 401;
pub(crate) const STATUS_NOT_FOUND: u16 = 404;
pub(crate) const STATUS_CONFLICT: u16 = 409;
pub(crate) const STATUS_PAYLOAD_TOO_LARGE: u16 = 413;
pub(crate) const STATUS_TOO_MANY_REQUESTS: u16 = 429;
pub(crate) const STATUS_INTERNAL_SERVER_ERROR: u16 = 500;
pub(crate) const STATUS_SERVICE_UNAVAILABLE: u16 = 503;

/// The unit a retry delay is told to a client in.
pub(crate) const SECONDS_PER_MINUTE: u64 = 60;
