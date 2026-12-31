//! Everything the registry refuses.

use std::fs;

use crate::support::{Registry, TOKEN, envelope};

/// A publish envelope of `a` 1.0.0 with these other fields.
fn with(fields: &str) -> Vec<u8> {
    format!("{{\"name\":\"a\",\"vers\":\"1.0.0\",{fields}}}").into_bytes()
}

#[test]
fn a_write_without_an_accepted_token_is_refused() {
    let registry = Registry::serve(&["--allow-manual-refresh"], &[]);
    let body = envelope("switch-glm", "1.0.0");
    let unaccepted = [
        String::new(),
        "Authorization: Bearer wrong-token\r\n".to_owned(),
        format!("Authorization: Basic {TOKEN}\r\n"),
        format!("Authorization: {TOKEN}\r\n"),
    ];
    for headers in &unaccepted {
        for (request_line, action) in [
            ("PUT /api/v1/publish", "publish"),
            ("POST /api/v1/yank/switch-glm/1.0.0", "yank"),
            ("POST /api/v1/unyank/switch-glm/1.0.0", "unyank"),
            ("POST /api/v1/mirror", "refresh the mirror"),
        ] {
            let headers = format!("{headers}Content-Length: {}\r\n", body.len());

            let response = registry.exchange(request_line, &headers, &body);

            assert_eq!(response.status, 401, "{request_line} {headers:?}");
            assert_eq!(
                response.body,
                format!("a valid API token is required to {action}"),
            );
        }
    }
    assert_eq!(registry.get("/api/v1/packages").1, "[]");
    assert!(!registry.log().contains("starting mirror refresh"));
}

#[test]
fn a_name_the_registry_cannot_serve_is_refused_on_every_route() {
    let registry = Registry::serve(&[], &[]);
    for path in [
        "/index/.hidden",
        "/index/a/b/nul",
        "/api/v1/packages/.hidden",
        "/api/v1/packages/nul",
        "/archives/.hidden/.hidden-1.0.0.tar.zst",
        "/archives/nul/nul-1.0.0.tar.zst",
    ] {
        let (status, body) = registry.get(path);

        assert_eq!(status, 400, "{path}: {body}");
    }
    for path in ["/api/v1/yank/.hidden/1.0.0", "/api/v1/unyank/nul/1.0.0"] {
        let (status, body) = registry.post(path);

        assert_eq!(status, 400, "{path}: {body}");
    }
}

#[test]
fn the_index_never_serves_a_file_outside_it() {
    let registry = Registry::serve(&[], &[]);
    for path in ["/index/..\\tokens", "/index/a/..\\..\\tokens"] {
        let (status, body) = registry.get(path);

        assert!(!body.contains(TOKEN), "{path} answered {status} {body:?}");
        assert_eq!(status, 400, "{path}");
    }
}

#[test]
fn a_version_no_file_can_be_named_by_is_refused() {
    let registry = Registry::serve(&[], &[]);
    let long = "1".repeat(65);
    for version in ["1\\2", long.as_str()] {
        let path = format!("/archives/a/a-{version}.tar.zst");
        assert_eq!(registry.get(&path).0, 400, "{path}");
        let path = format!("/api/v1/yank/a/{version}");
        assert_eq!(registry.post(&path).0, 400, "{path}");
    }
}

#[test]
fn a_publish_of_a_version_that_is_not_semantic_is_refused() {
    let registry = Registry::serve(&[], &[]);

    let (status, body) = registry.publish(&envelope("switch-glm", "1.0"));

    assert_eq!(
        (status, body.as_str()),
        (400, "the version is not a semantic version"),
    );
    assert_eq!(registry.get("/api/v1/packages").1, "[]");
}

#[test]
fn each_unacceptable_publish_is_refused_for_its_own_cause() {
    let registry = Registry::serve(&[], &[]);
    let long = "1".repeat(129);
    for (body, refusal) in [
        (b"not json".to_vec(), "the body is not valid JSON"),
        (b"{}".to_vec(), "the body is not a publish envelope"),
        (
            with("\"archive_base64\":\"***\""),
            "the archive is not valid base64",
        ),
        (with("\"archive_base64\":\"\""), "the archive is empty"),
        (envelope("-a", "1.0.0"), "the package name starts with '-'"),
        (envelope("a", ""), "the version is empty"),
        (
            with("\"deps\":[{\"name\":\"../b\",\"req\":\"*\"}],\"archive_base64\":\"eA==\""),
            "the dependency name holds '/'",
        ),
        (
            with(&format!(
                "\"deps\":[{{\"name\":\"b\",\"req\":\"{long}\"}}],\"archive_base64\":\"eA==\"",
            )),
            "the dependency requirement is longer than 128 bytes",
        ),
        (
            with("\"links\":\"\",\"archive_base64\":\"eA==\""),
            "the linker name is empty",
        ),
        (
            with(
                "\"deps\":[{\"name\":\"b\",\"req\":\"^1\"},{\"name\":\"B\",\"req\":\"^2\"}],\
                 \"archive_base64\":\"eA==\"",
            ),
            "the dependency B is named twice",
        ),
    ] {
        let (status, answer) = registry.publish(&body);

        assert_eq!(status, 400, "{refusal}: {answer}");
        assert!(answer.starts_with(refusal), "{refusal}: {answer}");
    }
    assert_eq!(registry.get("/api/v1/packages").1, "[]");
}

#[test]
fn a_version_or_a_name_already_taken_is_a_conflict() {
    let registry = Registry::serve(&[], &[]);
    assert_eq!(registry.publish(&envelope("foo", "1.0.0")).0, 201);

    let (status, body) = registry.publish(&envelope("foo", "1.0.0"));
    assert_eq!(
        (status, body.as_str()),
        (409, "that version is already published"),
    );
    let (status, body) = registry.publish(&envelope("FOO", "3.0.0"));
    assert_eq!(status, 409, "{body}");
    assert!(body.contains("published as foo"), "{body}");
    assert!(!registry.get("/index/fo/o/foo").1.contains("FOO"));
}

#[test]
fn what_the_registry_does_not_hold_is_not_found() {
    let registry = Registry::serve(&[], &[]);
    for path in [
        "/",
        "/index",
        "/index/sw/it/switch-glm",
        "/archives/a/b-1.0.0.tar.zst",
        "/archives/a/a-1.0.0.zip",
        "/archives/a/a-1.0.0.tar.zst",
        "/api/v1/publish",
    ] {
        assert_eq!(registry.get(path), (404, "not found".to_owned()), "{path}");
    }
    assert_eq!(
        registry.post("/api/v1/yank/a/1.0.0"),
        (404, "no such published version".to_owned()),
    );
    // The refresh route exists only when it is allowed.
    assert_eq!(registry.post("/api/v1/mirror").0, 404);
    assert_eq!(registry.exchange("DELETE /health", "", b"").status, 404);
    let mut connection = registry.connect();
    connection
        .send(b"HEAD /health HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .unwrap();
    assert_eq!(connection.head().map(|response| response.status), Some(404));
}

#[test]
fn a_failure_of_the_registry_says_nothing_of_it() {
    let registry = Registry::serve(&[], &[]);
    let index = registry.data().join("index").join("1");
    fs::create_dir_all(&index).unwrap();
    fs::write(index.join("a"), "not a record").unwrap();

    let (status, body) = registry.get("/api/v1/packages/a");

    assert_eq!((status, body.as_str()), (500, "internal server error"));
    assert!(registry.log().contains("Index"), "{}", registry.log());
}
