//! The registry server, driven over its HTTP interface.

mod support;

use support::{Registry, TOKEN, serve_to_exit};

/// A publish envelope carrying a small archive.
fn envelope(name: &str, version: &str) -> Vec<u8> {
    format!("{{\"name\":\"{name}\",\"vers\":\"{version}\",\"archive_base64\":\"cGFja2FnZQ==\"}}")
        .into_bytes()
}

#[test]
fn a_publish_within_the_limit_is_accepted() {
    let registry = Registry::serve(&[], &[]);
    let (status, body) = registry.publish(&envelope("switch-glm", "1.0.0"));
    assert_eq!(status, 201, "{body}");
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
