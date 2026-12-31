//! The failure of an HTTPS request.

use crate::byte_limit::ByteLimit;

/// A failed HTTPS request.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum HttpError {
    /// The requested address, or one it redirected to, is not HTTPS.
    #[error("refusing the non-HTTPS address {insecure} while requesting {url}")]
    InsecureUrl {
        /// The requested URL.
        url: String,
        /// The address that was refused.
        insecure: String,
    },

    /// The server answered with an error status.
    #[error("{url} answered HTTP status {status}")]
    Status {
        /// The requested URL.
        url: String,
        /// The status of the answer.
        status: u16,
    },

    /// The response body is larger than the request allows.
    #[error("the response of {url} exceeds {limit}")]
    BodyTooLarge {
        /// The requested URL.
        url: String,
        /// The limit of the request.
        limit: ByteLimit,
    },

    /// The connection, the TLS session or the transfer failed.
    #[error("requesting {url} failed")]
    Transport {
        /// The requested URL.
        url: String,
        /// The underlying failure.
        #[source]
        source: Box<ureq::Error>,
    },
}

impl HttpError {
    /// The failure of a request for `url`.
    pub(crate) fn of_request(url: &str, error: ureq::Error) -> Self {
        let url = url.to_owned();
        match error {
            ureq::Error::RequireHttpsOnly(insecure) => HttpError::InsecureUrl { url, insecure },
            ureq::Error::StatusCode(status) => HttpError::Status { url, status },
            ureq::Error::BodyExceedsLimit(limit) => HttpError::BodyTooLarge {
                url,
                limit: ByteLimit::new(limit),
            },
            source => HttpError::Transport {
                url,
                source: Box::new(source),
            },
        }
    }
}
