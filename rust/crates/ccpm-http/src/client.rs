//! A blocking HTTPS client.

use std::sync::{Arc, LazyLock};

use rustls::crypto::CryptoProvider;
use ureq::tls::{RootCerts, TlsConfig};

use crate::byte_limit::ByteLimit;
use crate::defaults::{STATUS_NOT_FOUND, USER_AGENT};
use crate::error::HttpError;
use crate::tls::TlsSelection;

/// The provider of this process, chosen and reported once.
static PROVIDER: LazyLock<Arc<CryptoProvider>> = LazyLock::new(|| {
    let selection = TlsSelection::detect();
    selection.log();
    Arc::new(selection.crypto_provider())
});

/// A blocking HTTPS client with a pool of connections.
///
/// Every request and every redirect must use HTTPS.
#[derive(Debug, Clone)]
pub struct HttpClient {
    agent: ureq::Agent,
}

impl HttpClient {
    /// A client that trusts the public web certificate authorities.
    pub fn new() -> Self {
        Self::trusting(RootCerts::WebPki)
    }

    /// A client that trusts `roots`.
    fn trusting(roots: RootCerts) -> Self {
        let tls = TlsConfig::builder()
            .unversioned_rustls_crypto_provider(Arc::clone(&PROVIDER))
            .root_certs(roots)
            .build();
        let config = ureq::Agent::config_builder()
            .tls_config(tls)
            .https_only(true)
            .user_agent(USER_AGENT)
            .build();
        HttpClient {
            agent: ureq::Agent::new_with_config(config),
        }
    }

    /// The body of `url`, refused when it is larger than `limit`.
    ///
    /// # Errors
    ///
    /// Any [`HttpError`], an error status included.
    pub fn get(&self, url: &str, limit: ByteLimit) -> Result<Vec<u8>, HttpError> {
        let failed = |error| HttpError::of_request(url, error);
        let mut response = self.agent.get(url).call().map_err(failed)?;
        response
            .body_mut()
            .with_config()
            .limit(limit.bytes())
            .read_to_vec()
            .map_err(failed)
    }

    /// The body of `url`, or `None` when the server answers that it does not exist.
    ///
    /// # Errors
    ///
    /// Any [`HttpError`] other than the status of a missing resource.
    pub fn get_optional(&self, url: &str, limit: ByteLimit) -> Result<Option<Vec<u8>>, HttpError> {
        match self.get(url, limit) {
            Ok(body) => Ok(Some(body)),
            Err(HttpError::Status {
                status: STATUS_NOT_FOUND,
                ..
            }) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Send `body` to `url` in a `PUT` request authenticated by the bearer `token`.
    ///
    /// # Errors
    ///
    /// Any [`HttpError`], an error status included.
    pub fn put_with_token(&self, url: &str, token: &str, body: &[u8]) -> Result<(), HttpError> {
        self.agent
            .put(url)
            .header("Authorization", format!("Bearer {token}"))
            .send(body)
            .map(|_| ())
            .map_err(|error| HttpError::of_request(url, error))
    }
}

impl Default for HttpClient {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::{self, JoinHandle};

    use rustls::pki_types::pem::PemObject;
    use rustls::pki_types::{CertificateDer, PrivateKeyDer};
    use rustls::{ServerConfig, ServerConnection, StreamOwned};
    use ureq::tls::Certificate;

    use super::*;

    const ROOT: &[u8] = include_bytes!("../tests/fixtures/root.pem");
    const LEAF: &[u8] = include_bytes!("../tests/fixtures/rsa2048.pem");
    const LEAF_KEY: &[u8] = include_bytes!("../tests/fixtures/rsa2048.key");

    const SMALL: ByteLimit = ByteLimit::new(1024);

    /// A TLS server answering one request with `response`, yielding the request it read.
    fn serve_once(response: &'static str) -> (String, JoinHandle<String>) {
        let config = ServerConfig::builder_with_provider(Arc::new(rustls_rustcrypto::provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from_pem_slice(LEAF).unwrap()],
                PrivateKeyDer::from_pem_slice(LEAF_KEY).unwrap(),
            )
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!(
            "https://localhost:{}/file",
            listener.local_addr().unwrap().port(),
        );
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            let connection = ServerConnection::new(Arc::new(config)).unwrap();
            let mut stream = StreamOwned::new(connection, socket);
            let mut request = Vec::new();
            let mut chunk = [0_u8; 1024];
            while !is_complete(&request) {
                let read = stream.read(&mut chunk).unwrap();
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&chunk[..read]);
            }
            stream.write_all(response.as_bytes()).unwrap();
            stream.conn.send_close_notify();
            stream.flush().unwrap();
            String::from_utf8(request).unwrap()
        });
        (url, server)
    }

    /// Whether the headers and the declared body of a request have arrived.
    fn is_complete(request: &[u8]) -> bool {
        let text = String::from_utf8_lossy(request);
        let Some((headers, body)) = text.split_once("\r\n\r\n") else {
            return false;
        };
        let length = headers
            .lines()
            .filter_map(|line| line.split_once(':'))
            .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
            .map_or(0, |(_, value)| value.trim().parse().unwrap());
        body.len() >= length
    }

    fn client() -> HttpClient {
        let root = Certificate::from_pem(ROOT).unwrap();
        HttpClient::trusting(RootCerts::from(vec![root]))
    }

    #[test]
    fn returns_the_body_and_names_itself() {
        let (url, server) = serve_once("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello");
        assert_eq!(client().get(&url, SMALL).unwrap(), b"hello");
        let request = server.join().unwrap().to_ascii_lowercase();
        assert!(request.contains("user-agent: ccpm/"), "{request}");
    }

    #[test]
    fn a_missing_resource_is_no_body() {
        let (url, server) = serve_once("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
        assert_eq!(client().get_optional(&url, SMALL).unwrap(), None);
        server.join().unwrap();
    }

    #[test]
    fn an_error_status_is_reported_as_such() {
        let (url, server) = serve_once("HTTP/1.1 500 Oops\r\nContent-Length: 0\r\n\r\n");
        assert!(matches!(
            client().get_optional(&url, SMALL),
            Err(HttpError::Status { status: 500, .. }),
        ));
        server.join().unwrap();
    }

    #[test]
    fn a_body_over_the_limit_is_refused() {
        let (url, server) = serve_once("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello");
        let limit = ByteLimit::new(4);
        assert!(matches!(
            client().get(&url, limit),
            Err(HttpError::BodyTooLarge { limit: refused, .. }) if refused == limit,
        ));
        server.join().unwrap();
    }

    #[test]
    fn a_plain_http_address_is_refused() {
        assert!(matches!(
            client().get("http://localhost:1/file", SMALL),
            Err(HttpError::InsecureUrl { .. }),
        ));
    }

    #[test]
    fn a_redirect_to_plain_http_is_refused() {
        let (url, server) = serve_once(
            "HTTP/1.1 302 Found\r\nLocation: http://localhost:1/file\r\nContent-Length: 0\r\n\r\n",
        );
        assert!(matches!(
            client().get(&url, SMALL),
            Err(HttpError::InsecureUrl { .. }),
        ));
        server.join().unwrap();
    }

    #[test]
    fn sends_the_token_and_the_body() {
        let (url, server) = serve_once("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
        client().put_with_token(&url, "secret", b"payload").unwrap();
        let request = server.join().unwrap();
        assert!(request.starts_with("PUT /file "), "{request}");
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer secret"),
            "{request}",
        );
        assert!(request.ends_with("payload"), "{request}");
    }
}
