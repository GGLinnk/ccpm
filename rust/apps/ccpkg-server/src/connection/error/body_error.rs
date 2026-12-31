//! Why a request body was not read to its end.

/// A request body that did not arrive whole.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BodyError {
    /// Nothing more arrived within the silence limit.
    #[error("the request body stopped arriving")]
    Stalled,

    /// The body arrives below the minimum rate.
    #[error("the request body arrives too slowly")]
    TooSlow,

    /// The client broke off, or framed the body wrongly.
    #[error("could not read the request body")]
    Broken(#[source] hyper::Error),
}
