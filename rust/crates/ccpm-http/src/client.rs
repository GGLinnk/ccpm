//! A blocking HTTPS client.

use std::io::Read;
use std::sync::{Arc, LazyLock};

use rustls::crypto::CryptoProvider;
use ureq::http::header::LOCATION;
use ureq::tls::{RootCerts, TlsConfig};
use ureq::{Body, http::Response};

use crate::byte_limit::ByteLimit;
use crate::defaults::{REFUSAL_REASON_LIMIT, STATUS_NOT_FOUND, USER_AGENT};
use crate::error::HttpError;
use crate::time_limits::TimeLimits;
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
/// Only a success status counts as a success.
#[derive(Debug, Clone)]
pub struct HttpClient {
    agent: ureq::Agent,
}

impl HttpClient {
    /// A client that trusts the public web certificate authorities and waits no longer than `limits`.
    pub fn new(limits: TimeLimits) -> Self {
        Self::trusting(RootCerts::WebPki, limits)
    }

    /// A client that trusts `roots`.
    fn trusting(roots: RootCerts, limits: TimeLimits) -> Self {
        let tls = TlsConfig::builder()
            .unversioned_rustls_crypto_provider(Arc::clone(&PROVIDER))
            .root_certs(roots)
            .build();
        // No limit bears on a whole transfer: a slow download that advances is let finish.
        let config = ureq::Agent::config_builder()
            .tls_config(tls)
            .https_only(true)
            .user_agent(USER_AGENT)
            .timeout_resolve(limits.connect)
            .timeout_connect(limits.connect)
            .timeout_per_read(limits.idle)
            .timeout_per_write(limits.idle)
            .build();
        HttpClient {
            agent: ureq::Agent::new_with_config(config),
        }
    }

    /// The body of `url`, refused when it is larger than `limit`.
    ///
    /// # Errors
    ///
    /// Any [`HttpError`], a status other than a success included.
    pub fn get(&self, url: &str, limit: ByteLimit) -> Result<Vec<u8>, HttpError> {
        let failed = |error| HttpError::of_request(url, error);
        let mut response = self.agent.get(url).call().map_err(failed)?;
        if !response.status().is_success() {
            return Err(HttpError::Status {
                url: url.to_owned(),
                status: response.status().as_u16(),
                reason: None,
            });
        }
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
    /// No redirect is followed: the write reaches `url` or fails.
    /// The server is asked before the body is sent, so that a refusal arrives without it.
    ///
    /// # Errors
    ///
    /// Any [`HttpError`], a status other than a success included.
    pub fn put_with_token(&self, url: &str, token: &str, body: &[u8]) -> Result<(), HttpError> {
        let mut response = self
            .agent
            .put(url)
            .config()
            .max_redirects(0)
            // The answer of a refusal is read for its reason.
            .http_status_as_error(false)
            .build()
            .header("Authorization", format!("Bearer {token}"))
            .header("Expect", "100-continue")
            .send(body)
            .map_err(|error| HttpError::of_request(url, error))?;
        let status = response.status();
        if status.is_success() {
            return Ok(());
        }
        let url = url.to_owned();
        let status_code = status.as_u16();
        match response.headers().get(LOCATION) {
            Some(location) if status.is_redirection() => Err(HttpError::Redirected {
                url,
                status: status_code,
                location: String::from_utf8_lossy(location.as_bytes()).into_owned(),
            }),
            _ => Err(HttpError::Status {
                reason: refusal_reason(&mut response, token),
                url,
                status: status_code,
            }),
        }
    }
}

impl Default for HttpClient {
    fn default() -> Self {
        Self::new(TimeLimits::default())
    }
}

/// What the server wrote of a refusal, fit to be shown: bounded, on one line, without `token`.
fn refusal_reason(response: &mut Response<Body>, token: &str) -> Option<String> {
    // Read past the bound by one token, so that the bound never cuts one in two.
    let longest = REFUSAL_REASON_LIMIT.bytes() + token.len() as u64;
    let mut answer = Vec::new();
    if let Err(error) = response
        .body_mut()
        .as_reader()
        .take(longest)
        .read_to_end(&mut answer)
    {
        tracing::warn!(%error, "could not read why the server refused the request");
    }
    let mut text = String::from_utf8_lossy(&answer).into_owned();
    if !token.is_empty() {
        text = text.replace(token, "[token]");
    }
    let shown: String = text
        .trim()
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .scan(0, |bytes, character| {
            *bytes += character.len_utf8() as u64;
            (*bytes <= REFUSAL_REASON_LIMIT.bytes()).then_some(character)
        })
        .collect();
    (!shown.is_empty()).then_some(shown)
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::net::{TcpListener, TcpStream};
    use std::sync::mpsc::{self, Receiver};
    use std::thread;
    use std::time::Duration;

    use rustls::pki_types::pem::PemObject;
    use rustls::pki_types::{CertificateDer, PrivateKeyDer};
    use rustls::version::{TLS12, TLS13};
    use rustls::{ServerConfig, ServerConnection, StreamOwned, SupportedProtocolVersion};
    use ureq::tls::Certificate;

    use super::*;
    #[cfg(target_arch = "x86_64")]
    use crate::tls::{CpuFeature, FallbackReason};

    const ROOT: &[u8] = include_bytes!("../tests/fixtures/root.pem");
    const LEAF: &[u8] = include_bytes!("../tests/fixtures/rsa2048.pem");
    const LEAF_KEY: &[u8] = include_bytes!("../tests/fixtures/rsa2048.key");

    const SMALL: ByteLimit = ByteLimit::new(1024);
    const VERSIONS: [&SupportedProtocolVersion; 2] = [&TLS12, &TLS13];
    const HELLO: &str = "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello";
    const DONE: &str = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

    /// The limit a test waits for, short enough to be waited out.
    const SHORT: Duration = Duration::from_secs(1);
    /// The longest a test lets a request take before calling it unbounded.
    const HANG: Duration = Duration::from_secs(20);
    /// How long a server that has gone silent keeps its connection open.
    const SILENCE: Duration = Duration::from_secs(60);

    type Stream = StreamOwned<ServerConnection, TcpStream>;

    /// What a server does with one connection once it has the request.
    type Answer = Box<dyn FnOnce(&mut Stream) + Send>;

    /// Write `response`, then close the TLS session.
    fn answer(response: impl Into<String>) -> Answer {
        let response = response.into();
        Box::new(move |stream| {
            stream.write_all(response.as_bytes()).unwrap();
            stream.conn.send_close_notify();
            stream.flush().unwrap();
        })
    }

    /// The configuration of a TLS server of `version` with the test certificate.
    fn server_config(version: &'static SupportedProtocolVersion) -> Arc<ServerConfig> {
        let config = ServerConfig::builder_with_provider(Arc::new(rustls_rustcrypto::provider()))
            .with_protocol_versions(&[version])
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from_pem_slice(LEAF).unwrap()],
                PrivateKeyDer::from_pem_slice(LEAF_KEY).unwrap(),
            )
            .unwrap();
        Arc::new(config)
    }

    /// A TLS server of `version` handing each connection, in turn, to the next of `answers`.
    ///
    /// Each request it reads is sent to the receiver.
    fn serve_version(
        version: &'static SupportedProtocolVersion,
        answers: Vec<Answer>,
    ) -> (String, Receiver<String>) {
        let config = server_config(version);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!(
            "https://localhost:{}/file",
            listener.local_addr().unwrap().port(),
        );
        let (requests, received) = mpsc::channel();
        thread::spawn(move || {
            for answer in answers {
                let (socket, _) = listener.accept().unwrap();
                let connection = ServerConnection::new(Arc::clone(&config)).unwrap();
                let mut stream = StreamOwned::new(connection, socket);
                let mut request = Vec::new();
                let mut chunk = [0_u8; 1024];
                let mut invited = false;
                while !is_complete(&request) {
                    if !invited && asks_first(&request) {
                        stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").unwrap();
                        invited = true;
                    }
                    let read = stream.read(&mut chunk).unwrap();
                    if read == 0 {
                        break;
                    }
                    request.extend_from_slice(&chunk[..read]);
                }
                requests.send(String::from_utf8(request).unwrap()).unwrap();
                answer(&mut stream);
            }
        });
        (url, received)
    }

    fn serve(answers: Vec<Answer>) -> (String, Receiver<String>) {
        serve_version(&TLS13, answers)
    }

    /// Whether the headers of a request have arrived and ask before its body is sent.
    fn asks_first(request: &[u8]) -> bool {
        let text = String::from_utf8_lossy(request).to_ascii_lowercase();
        text.split_once("\r\n\r\n")
            .is_some_and(|(headers, _)| headers.contains("\r\nexpect: 100-continue"))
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

    fn client_within(limits: TimeLimits) -> HttpClient {
        let root = Certificate::from_pem(ROOT).unwrap();
        HttpClient::trusting(RootCerts::from(vec![root]), limits)
    }

    fn client() -> HttpClient {
        client_within(TimeLimits::default())
    }

    /// What `request` returns, unless it is still waiting after [`HANG`].
    fn bounded<T: Send + 'static>(request: impl FnOnce() -> T + Send + 'static) -> T {
        let (sender, outcome) = mpsc::channel();
        thread::spawn(move || sender.send(request()));
        outcome.recv_timeout(HANG).expect("the request never ended")
    }

    #[test]
    fn returns_the_body_and_names_itself() {
        let (url, requests) = serve(vec![answer(HELLO)]);
        assert_eq!(client().get(&url, SMALL).unwrap(), b"hello");
        let request = requests.recv().unwrap().to_ascii_lowercase();
        assert!(request.contains("user-agent: ccpm/"), "{request}");
    }

    #[test]
    fn uses_the_provider_selected_for_this_cpu() {
        let client = client();
        let used = client
            .agent
            .config()
            .tls_config()
            .unversioned_rustls_crypto_provider()
            .as_ref()
            .expect("the client names its provider");

        let selected = TlsSelection::detect().crypto_provider();

        assert_eq!(format!("{used:?}"), format!("{selected:?}"));
    }

    #[test]
    fn a_missing_resource_is_no_body() {
        let (url, _requests) = serve(vec![answer(
            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n",
        )]);
        assert_eq!(client().get_optional(&url, SMALL).unwrap(), None);
    }

    #[test]
    fn an_error_status_is_reported_as_such() {
        let (url, _requests) = serve(vec![answer(
            "HTTP/1.1 500 Oops\r\nContent-Length: 0\r\n\r\n",
        )]);
        assert!(matches!(
            client().get_optional(&url, SMALL),
            Err(HttpError::Status { status: 500, .. }),
        ));
    }

    #[test]
    fn a_status_that_is_no_success_is_no_answer() {
        let not_modified = "HTTP/1.1 304 Not Modified\r\n\r\n";
        let (url, _requests) = serve(vec![answer(not_modified)]);
        assert!(matches!(
            client().get(&url, SMALL),
            Err(HttpError::Status { status: 304, .. }),
        ));

        let (url, _requests) = serve(vec![answer(not_modified)]);
        assert!(matches!(
            client().put_with_token(&url, "secret", b"payload"),
            Err(HttpError::Status { status: 304, .. }),
        ));
    }

    #[test]
    fn a_write_follows_no_redirect() {
        let redirect = "HTTP/1.1 302 Found\r\nLocation: /page\r\nContent-Length: 0\r\n\
                        Connection: close\r\n\r\n";
        // The page redirected to would answer with a success.
        let (url, requests) = serve(vec![answer(redirect), answer(DONE)]);

        let outcome = client().put_with_token(&url, "secret", b"payload");

        assert!(
            matches!(
                &outcome,
                Err(HttpError::Redirected { status: 302, location, .. }) if location == "/page",
            ),
            "{outcome:?}",
        );
        assert!(requests.recv().unwrap().starts_with("PUT /file "));
        assert!(requests.try_recv().is_err());
    }

    #[test]
    fn a_refused_write_carries_the_reason_the_server_gave() {
        let (url, _requests) = serve(vec![answer(
            "HTTP/1.1 409 Conflict\r\nContent-Length: 33\r\n\r\nthat version is already published",
        )]);

        let error = client()
            .put_with_token(&url, "secret", b"payload")
            .unwrap_err();

        assert!(
            error
                .to_string()
                .ends_with("answered HTTP status 409: that version is already published"),
            "{error}",
        );
    }

    #[test]
    fn a_reason_is_bounded_printable_and_without_the_token() {
        let reason = format!("no\u{1b}[2J\r\nBearer secret-token {}", "x".repeat(5000));
        let response = format!(
            "HTTP/1.1 401 Unauthorized\r\nContent-Length: {}\r\n\r\n{reason}",
            reason.len(),
        );
        let (url, _requests) = serve(vec![answer(response)]);

        let outcome = client().put_with_token(&url, "secret-token", b"payload");

        let Err(HttpError::Status {
            reason: Some(shown),
            ..
        }) = outcome
        else {
            panic!("expected a reason, got {outcome:?}");
        };
        assert!(shown.starts_with("no [2J  Bearer [token] xxx"), "{shown:?}");
        assert_eq!(shown.len() as u64, REFUSAL_REASON_LIMIT.bytes());
    }

    #[test]
    fn a_body_over_the_limit_is_refused() {
        let (url, _requests) = serve(vec![answer(HELLO)]);
        let limit = ByteLimit::new(4);
        assert!(matches!(
            client().get(&url, limit),
            Err(HttpError::BodyTooLarge { limit: refused, .. }) if refused == limit,
        ));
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
        let (url, _requests) = serve(vec![answer(
            "HTTP/1.1 302 Found\r\nLocation: http://localhost:1/file\r\nContent-Length: 0\r\n\r\n",
        )]);
        assert!(matches!(
            client().get(&url, SMALL),
            Err(HttpError::InsecureUrl { .. }),
        ));
    }

    #[test]
    fn sends_the_token_and_the_body() {
        let (url, requests) = serve(vec![answer(DONE)]);
        client().put_with_token(&url, "secret", b"payload").unwrap();
        let request = requests.recv().unwrap();
        assert!(request.starts_with("PUT /file "), "{request}");
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer secret"),
            "{request}",
        );
        assert!(request.ends_with("payload"), "{request}");
    }

    #[test]
    fn a_write_refused_before_its_body_sends_none_of_it() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!(
            "https://localhost:{}/file",
            listener.local_addr().unwrap().port()
        );
        let config = server_config(&TLS13);
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            let connection = ServerConnection::new(config).unwrap();
            let mut stream = StreamOwned::new(connection, socket);
            let mut request = Vec::new();
            let mut chunk = [0_u8; 1024];
            while !String::from_utf8_lossy(&request).contains("\r\n\r\n") {
                let read = stream.read(&mut chunk).unwrap();
                request.extend_from_slice(&chunk[..read]);
            }
            stream
                .write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 6\r\n\r\ndenied")
                .unwrap();
            stream.conn.send_close_notify();
            stream.flush().unwrap();
            // Whatever the client still sends, until it closes.
            while let Ok(read) = stream.read(&mut chunk) {
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&chunk[..read]);
            }
            String::from_utf8_lossy(&request).into_owned()
        });

        let outcome = client().put_with_token(&url, "secret", b"payload");

        assert!(
            matches!(
                &outcome,
                Err(HttpError::Status { status: 401, reason: Some(reason), .. })
                    if reason == "denied",
            ),
            "{outcome:?}",
        );
        let request = server.join().unwrap();
        assert!(!request.contains("payload"), "{request}");
    }

    #[test]
    fn gives_up_connecting_to_a_server_that_never_handshakes() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!(
            "https://localhost:{}/file",
            listener.local_addr().unwrap().port()
        );
        thread::spawn(move || {
            let held: Vec<_> = listener.incoming().collect();
            drop(held);
        });
        let limits = TimeLimits {
            connect: Some(SHORT),
            idle: None,
        };

        let outcome = bounded(move || client_within(limits).get(&url, SMALL));

        assert!(
            matches!(outcome, Err(HttpError::TimedOut { .. })),
            "{outcome:?}"
        );
    }

    #[test]
    fn gives_up_on_an_answer_that_stops_coming() {
        let stalls: Answer = Box::new(|stream| {
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhe")
                .unwrap();
            stream.flush().unwrap();
            thread::sleep(SILENCE);
        });
        let (url, _requests) = serve(vec![stalls]);
        let limits = TimeLimits {
            connect: None,
            idle: Some(SHORT),
        };

        let outcome = bounded(move || client_within(limits).get(&url, SMALL));

        assert!(
            matches!(outcome, Err(HttpError::TimedOut { .. })),
            "{outcome:?}"
        );
    }

    #[test]
    fn gives_up_on_a_server_that_stops_reading() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!(
            "https://localhost:{}/file",
            listener.local_addr().unwrap().port()
        );
        let config = ServerConfig::builder_with_provider(Arc::new(rustls_rustcrypto::provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from_pem_slice(LEAF).unwrap()],
                PrivateKeyDer::from_pem_slice(LEAF_KEY).unwrap(),
            )
            .unwrap();
        thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut connection = ServerConnection::new(Arc::new(config)).unwrap();
            while connection.is_handshaking() {
                connection.complete_io(&mut socket).unwrap();
            }
            thread::sleep(SILENCE);
        });
        let limits = TimeLimits {
            connect: None,
            idle: Some(SHORT),
        };
        // Far more than the buffers of a connection hold.
        let body = vec![0_u8; 64 * 1024 * 1024];

        let outcome = bounded(move || client_within(limits).put_with_token(&url, "secret", &body));

        assert!(
            matches!(outcome, Err(HttpError::TimedOut { .. })),
            "{outcome:?}"
        );
    }

    #[test]
    fn lets_a_slow_answer_that_advances_finish() {
        let slow: Answer = Box::new(|stream| {
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\n")
                .unwrap();
            // Longer than the limit in all, never that long between two bytes.
            for byte in b"slowly" {
                thread::sleep(SHORT / 4);
                stream.write_all(&[*byte]).unwrap();
                stream.flush().unwrap();
            }
        });
        let (url, _requests) = serve(vec![slow]);
        let limits = TimeLimits {
            connect: Some(SHORT),
            idle: Some(SHORT),
        };

        let body = bounded(move || client_within(limits).get(&url, SMALL));

        assert_eq!(body.unwrap(), b"slowly");
    }

    /// Check that the client serves a CPU without `absent`, on both TLS versions.
    ///
    /// On such a CPU a client that took graviola would end the process.
    #[cfg(target_arch = "x86_64")]
    fn serves_without(absent: CpuFeature) {
        // Only the named feature may be missing, or the case would not show that it is tested.
        assert_eq!(
            TlsSelection::detect(),
            TlsSelection::RustCrypto(FallbackReason::MissingCpuFeatures(vec![absent])),
        );
        for version in VERSIONS {
            let (url, _requests) = serve_version(version, vec![answer(HELLO)]);
            assert_eq!(client().get(&url, SMALL).unwrap(), b"hello", "{version:?}");
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    #[ignore = "needs qemu-x86_64 -cpu Haswell, which has no ADX"]
    fn a_cpu_without_adx_is_served_by_the_fallback() {
        serves_without(CpuFeature::Adx);
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    #[ignore = "needs qemu-x86_64 -cpu Broadwell,-bmi2"]
    fn a_cpu_without_bmi2_is_served_by_the_fallback() {
        serves_without(CpuFeature::Bmi2);
    }
}
