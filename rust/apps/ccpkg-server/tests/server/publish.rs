//! Publishing, within the limit and past it.

use std::fs;

use crate::support::{Registry, TOKEN, envelope};

#[test]
fn a_publish_within_the_limit_is_accepted() {
    let registry = Registry::serve(&[], &[]);
    let (status, body) = registry.publish(&envelope("switch-glm", "1.0.0"));
    assert_eq!(status, 201, "{body}");
}

#[test]
fn a_publish_over_the_limit_option_is_refused() {
    let registry = Registry::serve(&["--max-publish-bytes", "64"], &[]);
    let body = envelope("switch-glm", "1.0.0");
    assert_eq!(registry.publish(&body).0, 413);
    assert_eq!(registry.get("/api/v1/packages").1, "[]");
}

#[test]
fn a_publish_over_the_limit_variable_is_refused() {
    let registry = Registry::serve(&[], &[("CCPKG_MAX_PUBLISH_BYTES", "64")]);
    assert_eq!(registry.publish(&envelope("switch-glm", "1.0.0")).0, 413);
}

#[test]
fn a_publish_of_undeclared_length_over_the_limit_is_refused() {
    let registry = Registry::serve(&["--max-publish-bytes", "64"], &[]);
    let body = envelope("switch-glm", "1.0.0");
    assert_eq!(registry.publish_chunked(&body).0, 413);
    assert_eq!(registry.get("/api/v1/packages").1, "[]");
}

#[test]
fn a_publish_of_undeclared_length_within_the_limit_is_accepted() {
    let registry = Registry::serve(&[], &[]);
    let (status, body) = registry.publish_chunked(&envelope("switch-glm", "1.0.0"));
    assert_eq!(status, 201, "{body}");
}

#[test]
fn a_refused_body_is_never_taken_for_the_next_request() {
    let registry = Registry::serve(&["--max-publish-bytes", "64"], &[]);
    // Past the first byte over the limit, the body reads as a request of its own.
    let hidden = "GET /api/v1/packages HTTP/1.1\r\nHost: hidden\r\n\r\n";
    let body = format!("{}{hidden}", "x".repeat(65));
    let requests = format!(
        "PUT /api/v1/publish HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {TOKEN}\r\n\
         Transfer-Encoding: chunked\r\n\r\n{:x}\r\n{body}\r\n0\r\n\r\n\
         GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        body.len(),
    );

    let mut connection = registry.connect();
    connection.send(requests.as_bytes()).unwrap();
    let statuses: Vec<u16> = std::iter::from_fn(|| connection.response())
        .map(|response| response.status)
        .collect();

    assert_eq!(statuses, [413, 200]);
}

#[test]
fn a_publish_cannot_write_outside_the_data_directory() {
    let registry = Registry::serve(&[], &[]);
    let (status, body) = registry.publish(&envelope("../../escaped", "1.0.0"));
    assert_eq!(status, 400, "{body}");
    assert!(!registry.root().join("escaped").exists());
}

#[test]
fn a_name_the_index_cannot_hold_is_refused_and_the_server_keeps_serving() {
    let registry = Registry::serve(&[], &[]);
    // The second byte of this name is inside a character, where its index path would split it.
    let (status, body) = registry.publish(&envelope("aébc", "1.0.0"));
    assert_eq!(registry.get("/health").0, 200);
    assert_eq!(status, 400, "{body}");
}

#[test]
fn a_publish_leaves_no_upload_behind() {
    let registry = Registry::serve(&[], &[]);
    assert_eq!(registry.publish(&envelope("switch-glm", "1.0.0")).0, 201);
    assert_eq!(registry.publish(b"not json").0, 400);

    let mut entries: Vec<String> = fs::read_dir(registry.data())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    entries.sort();

    assert_eq!(entries, ["archives", "index", "mirror-last-run", "tokens"]);
}
