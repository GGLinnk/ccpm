//! The time, the number and the bodies of the connections.

use std::thread;
use std::time::{Duration, Instant};

use crate::support::{Connection, Registry, TOKEN, envelope};

/// Long enough to tell a client that is served from one that waits for another.
const PROMPT: Duration = Duration::from_secs(10);

const HEALTH: &[u8] = b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n";

/// The head of a request on a connection that stays open.
fn head(request_line: &str, headers: &str) -> Vec<u8> {
    format!("{request_line} HTTP/1.1\r\nHost: localhost\r\n{headers}\r\n").into_bytes()
}

/// The status answering on `connection`.
fn status(connection: &mut Connection) -> Option<u16> {
    connection.response().map(|response| response.status)
}

fn authorization() -> String {
    format!("Authorization: Bearer {TOKEN}\r\n")
}

#[test]
fn a_body_never_sent_holds_up_no_other_client() {
    let registry = Registry::serve(&[], &[]);
    for (request_line, answer) in [("PUT /api/v1/publish", 401), ("GET /health", 200)] {
        let mut holder = registry.connect();
        holder
            .send(&head(request_line, "Content-Length: 2000\r\n"))
            .unwrap();
        assert_eq!(status(&mut holder), Some(answer), "{request_line}");

        let mut other = registry.connect();
        other.wait_at_most(PROMPT);
        other.send(HEALTH).unwrap();

        assert_eq!(status(&mut other), Some(200), "{request_line}");
    }
}

#[test]
fn a_request_hidden_in_a_refused_body_is_not_served() {
    let registry = Registry::serve(&[], &[]);
    for (request_line, answer) in [("PUT /api/v1/publish", 401), ("GET /nope", 404)] {
        let mut connection = registry.connect();
        connection.wait_at_most(PROMPT);
        connection
            .send(&head(request_line, "Transfer-Encoding: chunked\r\n"))
            .unwrap();
        // The extension of the chunk reads as a request line once the size before it is skipped.
        connection
            .send(b"5;a /health HTTP/1.1\r\n\r\nabc\r\n0\r\n\r\n")
            .unwrap();
        assert_eq!(status(&mut connection), Some(answer), "{request_line}");

        connection
            .send(&head("GET /api/v1/packages", "Connection: close\r\n"))
            .unwrap();
        let after: Vec<String> = std::iter::from_fn(|| connection.response())
            .map(|response| format!("{} {}", response.status, response.body))
            .collect();

        assert_eq!(after, ["200 []"], "{request_line}");
    }
}

#[test]
fn every_route_reads_away_a_body_it_does_not_want() {
    let registry = Registry::serve(&["--max-publish-bytes", "1024"], &[]);
    let token = authorization();
    let body = vec![b'x'; 200 * 1024];
    let mut chunked = format!("{:x}\r\n", body.len()).into_bytes();
    chunked.extend_from_slice(&body);
    chunked.extend_from_slice(b"\r\n0\r\n\r\n");
    let declared = format!("Content-Length: {}\r\n", body.len());
    let framings = [
        (declared.as_str(), &body),
        ("Transfer-Encoding: chunked\r\n", &chunked),
    ];

    for (request_line, authorization, answer) in [
        ("GET /health", "", 200),
        ("GET /index/1/a", "", 404),
        ("GET /archives/a/a-1.0.0.tar.zst", "", 404),
        ("GET /api/v1/packages", "", 200),
        ("GET /api/v1/packages/a", "", 200),
        ("GET /nope", "", 404),
        ("DELETE /health", "", 404),
        ("PUT /api/v1/publish", "", 401),
        ("PUT /api/v1/publish", token.as_str(), 413),
        ("POST /api/v1/yank/a/1.0.0", "", 401),
        ("POST /api/v1/yank/a/1.0.0", token.as_str(), 404),
        ("POST /api/v1/unyank/a/1.0.0", "", 401),
        ("POST /api/v1/mirror", "", 404),
    ] {
        for (framing, sent) in framings {
            let mut connection = registry.connect();
            connection.wait_at_most(PROMPT);
            let request = head(request_line, &format!("{authorization}{framing}"));
            connection.send(&request).unwrap();
            connection.send(sent).unwrap();
            assert_eq!(
                status(&mut connection),
                Some(answer),
                "{request_line} {framing:?}",
            );

            connection.send(HEALTH).unwrap();

            assert_eq!(
                status(&mut connection),
                Some(200),
                "after {request_line} {framing:?}",
            );
        }
    }
}

#[test]
fn a_client_that_sends_all_before_reading_reads_the_refusal() {
    let registry = Registry::serve(&[], &[]);
    let body = vec![b'x'; 8 * 1024 * 1024];
    let mut chunked = format!("{:x}\r\n", body.len()).into_bytes();
    chunked.extend_from_slice(&body);
    chunked.extend_from_slice(b"\r\n0\r\n\r\n");
    let declared = format!("Content-Length: {}\r\n", body.len());
    for (framing, sent) in [
        (declared.as_str(), &body),
        ("Transfer-Encoding: chunked\r\n", &chunked),
    ] {
        let mut connection = registry.connect();
        connection
            .send(&head("PUT /api/v1/publish", framing))
            .unwrap();
        connection.send(sent).unwrap();

        assert_eq!(status(&mut connection), Some(401), "{framing:?}");
    }
}

#[test]
fn a_refused_client_that_asks_first_is_not_invited_to_send() {
    let registry = Registry::serve(&[], &[]);
    let mut connection = registry.connect();
    connection.wait_at_most(PROMPT);
    let hidden = "GET /api/v1/packages HTTP/1.1\r\nHost: hidden\r\n\r\n";
    let headers = format!(
        "Expect: 100-continue\r\nContent-Length: {}\r\n",
        hidden.len()
    );
    connection
        .send(&head("PUT /api/v1/publish", &headers))
        .unwrap();

    let response = connection.response().expect("no answer before the body");
    assert_eq!(response.status, 401);
    assert_eq!(response.header("connection"), Some("close"));

    // A client that sends its body all the same is not answered a second time.
    let _ = connection.send(hidden.as_bytes());
    let (closed, after) = connection.until_closed();
    assert!(closed);
    assert_eq!(after, 0);
}

#[test]
fn an_accepted_client_that_asks_first_is_invited_to_send() {
    let registry = Registry::serve(&[], &[]);
    let body = envelope("switch-glm", "1.0.0");
    let mut connection = registry.connect();
    connection.wait_at_most(PROMPT);
    let headers = format!(
        "{}Expect: 100-continue\r\nContent-Length: {}\r\n",
        authorization(),
        body.len(),
    );
    connection
        .send(&head("PUT /api/v1/publish", &headers))
        .unwrap();
    assert_eq!(status(&mut connection), Some(100));

    connection.send(&body).unwrap();

    assert_eq!(status(&mut connection), Some(201));
}

#[test]
fn a_body_that_stops_arriving_is_given_up() {
    let registry = Registry::serve(&["--body-timeout", "1"], &[]);
    let mut connection = registry.connect();
    connection.wait_at_most(PROMPT);
    let headers = format!("{}Content-Length: 2000\r\n", authorization());
    connection
        .send(&head("PUT /api/v1/publish", &headers))
        .unwrap();
    connection.send(b"{\"name\":").unwrap();

    let response = connection.response().expect("no answer to a stalled body");

    assert_eq!(
        (response.status, response.body.as_str()),
        (408, "the request body stopped arriving"),
    );
    assert_eq!(response.header("connection"), Some("close"));
    assert!(connection.until_closed().0);
}

#[test]
fn a_body_that_trickles_is_given_up() {
    let registry = Registry::serve(&["--body-timeout", "1", "--min-body-rate", "1000"], &[]);
    let mut connection = registry.connect();
    let headers = format!("{}Content-Length: 2000\r\n", authorization());
    connection
        .send(&head("PUT /api/v1/publish", &headers))
        .unwrap();
    // A byte comes well within each silence limit, far below the rate.
    connection.wait_at_most(Duration::from_millis(200));
    let started = Instant::now();
    let response = loop {
        assert!(started.elapsed() < PROMPT, "a trickle was let run");
        let _ = connection.send(b"x");
        if let Some(response) = connection.response() {
            break response;
        }
    };

    assert_eq!(
        (response.status, response.body.as_str()),
        (408, "the request body arrives too slowly"),
    );
}

#[test]
fn a_slow_body_that_keeps_its_pace_is_accepted() {
    let registry = Registry::serve(&["--body-timeout", "2", "--min-body-rate", "10"], &[]);
    let body = envelope("switch-glm", "1.0.0");
    let mut connection = registry.connect();
    let headers = format!("{}Content-Length: {}\r\n", authorization(), body.len());
    connection
        .send(&head("PUT /api/v1/publish", &headers))
        .unwrap();
    // Longer than the silence limit in all, never that long between two pieces.
    for piece in body.chunks(body.len().div_ceil(6)) {
        thread::sleep(Duration::from_millis(400));
        connection.send(piece).unwrap();
    }

    assert_eq!(status(&mut connection), Some(201));
}

#[test]
fn headers_that_never_finish_and_idle_connections_are_closed() {
    let registry = Registry::serve(&["--header-timeout", "1"], &[]);
    for sent in [&b"GET /health HTTP/1.1\r\nHo"[..], b"", HEALTH] {
        let mut connection = registry.connect();
        connection.wait_at_most(PROMPT);
        connection.send(sent).unwrap();

        assert!(connection.until_closed().0, "{sent:?}");
    }
}

#[test]
fn headers_past_their_limit_are_refused() {
    let registry = Registry::serve(&["--max-header-bytes", "16384"], &[]);
    let fitting = format!("X-Filler: {}\r\n", "x".repeat(8 * 1024));
    let past = format!("X-Filler: {}\r\n", "x".repeat(32 * 1024));

    assert_eq!(registry.exchange("GET /health", &fitting, b"").status, 200);
    assert_eq!(registry.exchange("GET /health", &past, b"").status, 431);
}

#[test]
fn more_header_fields_than_the_limit_are_refused() {
    let registry = Registry::serve(&["--max-headers", "8"], &[]);
    let fields = |count: usize| {
        (0..count)
            .map(|index| format!("X-{index}: a\r\n"))
            .collect()
    };
    // Two fields are those of every request of the test.
    let fitting: String = fields(6);
    let past: String = fields(7);

    assert_eq!(registry.exchange("GET /health", &fitting, b"").status, 200);
    assert_eq!(registry.exchange("GET /health", &past, b"").status, 431);
}

#[test]
fn a_client_that_takes_nothing_of_its_answer_is_cut() {
    let registry = Registry::serve(&["--write-timeout", "1"], &[]);
    let archive = "AAAA".repeat(4 * 1024 * 1024);
    let body = format!(r#"{{"name":"big","vers":"1.0.0","archive_base64":"{archive}"}}"#);
    assert_eq!(registry.publish(body.as_bytes()).0, 201);
    let length = archive.len() / 4 * 3;

    let mut connection = registry.connect();
    connection
        .send(&head("GET /archives/big/big-1.0.0.tar.zst", ""))
        .unwrap();
    // Longer than the limit, reading nothing.
    thread::sleep(Duration::from_secs(3));
    let (closed, received) = connection.until_closed();

    assert!(closed);
    assert!(
        received < length,
        "{received} bytes of {length} were kept for it"
    );
}

#[test]
fn clients_past_the_connection_limit_wait_their_turn() {
    let registry = Registry::serve(&["--max-connections", "1"], &[]);
    let mut first = registry.connect();
    first.send(HEALTH).unwrap();
    assert_eq!(status(&mut first), Some(200));

    let mut second = registry.connect();
    second.wait_at_most(Duration::from_secs(1));
    second.send(HEALTH).unwrap();
    assert_eq!(status(&mut second), None);

    drop(first);
    second.wait_at_most(PROMPT);
    assert_eq!(status(&mut second), Some(200));
}

#[test]
fn a_client_that_closes_its_side_is_still_answered() {
    let registry = Registry::serve(&[], &[]);
    let body = envelope("switch-glm", "1.0.0");
    let mut connection = registry.connect();
    let headers = format!("{}Content-Length: {}\r\n", authorization(), body.len());
    connection
        .send(&head("PUT /api/v1/publish", &headers))
        .unwrap();
    connection.send(&body).unwrap();

    connection.end_sending();

    assert_eq!(status(&mut connection), Some(201));
}
