//! Why a body nothing wants was given up.

/// A drain that did not reach the end of its body.
#[derive(Debug, thiserror::Error)]
pub enum DrainError {
    /// Nothing more arrived within the silence limit.
    #[error("the client stopped sending")]
    Stalled,

    /// The body is larger than a drain reads.
    #[error("the body is larger than what is read away")]
    TooLarge,

    /// The client broke off, or framed the body wrongly.
    #[error("the body broke off")]
    Broken(#[source] hyper::Error),
}
