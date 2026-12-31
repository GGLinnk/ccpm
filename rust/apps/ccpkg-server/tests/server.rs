//! The registry server, driven over its HTTP interface.

mod support;

use support::{Registry, TOKEN, ccpkg, serve_to_exit, serve_until_logged};
use tempfile::TempDir;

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

    let responses = registry.converse(requests.as_bytes());

    let statuses: Vec<&str> = responses
        .match_indices("HTTP/1.1 ")
        .map(|(start, version)| &responses[start + version.len()..][..3])
        .collect();
    assert_eq!(statuses, ["413", "200"], "{responses}");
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

#[test]
fn a_mirror_worker_that_cannot_start_ends_the_server_with_an_error() {
    // No host reserves a stack of half the address space, so starting any thread fails.
    let unobtainable = (usize::MAX / 2 + 1).to_string();
    let (succeeded, stderr) = serve_to_exit(&[("RUST_MIN_STACK", &unobtainable)]);
    assert!(!succeeded, "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(stderr.contains("starting the mirror worker"), "{stderr}");
}

#[test]
fn an_unreadable_mirror_timestamp_is_reported_and_the_server_serves() {
    // A refresh that is due fails at once on a closed proxy, so the test stays offline.
    let offline = [("HTTPS_PROXY", "http://127.0.0.1:9")];
    // The last record counts more seconds than any clock holds.
    for record in ["yesterday", "", "18446744073709551615"] {
        let log = serve_until_logged(Some(record), &offline, "serving the ccpkg registry");

        let report = log.lines().find(|line| line.contains("mirror-last-run"));
        let report = report.unwrap_or_else(|| panic!("{record:?} was not reported: {log}"));
        assert!(report.contains("WARN"), "{report}");
    }
}

#[test]
fn every_mirroring_command_takes_a_decompressed_limit() {
    for subcommand in ["serve", "mirror"] {
        let output = ccpkg(&[subcommand, "--help"], &[]);

        let help = String::from_utf8_lossy(&output.stdout);
        assert!(help.contains("--max-decompressed-bytes"), "{help}");
        assert!(help.contains("CCPKG_MAX_DECOMPRESSED_BYTES"), "{help}");
    }
}

#[test]
#[ignore = "needs the network"]
fn the_mirror_command_holds_the_database_to_its_limit() {
    let data = TempDir::new().unwrap();
    let data = data.path().to_str().unwrap();

    let output = ccpkg(
        &["mirror", "--data", data, "--max-decompressed-bytes", "1000"],
        &[],
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(
        stderr.contains("exceeds the limit of 1000 bytes"),
        "{stderr}",
    );
}

#[test]
#[ignore = "needs the network"]
fn the_served_mirror_holds_the_database_to_its_limit() {
    // The server's log renders the error with its fields.
    serve_until_logged(
        None,
        &[("CCPKG_MAX_DECOMPRESSED_BYTES", "1000")],
        "TooLarge { limit: ByteLimit(1000) }",
    );
}
