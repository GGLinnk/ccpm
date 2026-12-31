//! What each request the registry accepts is answered.

use crate::support::{Registry, envelope};

const TEXT: &str = "text/plain; charset=utf-8";
const JSON: &str = "application/json";

#[test]
fn each_answer_has_its_status_type_length_and_body() {
    let registry = Registry::serve(&[], &[]);
    assert_eq!(
        registry.publish(&envelope("switch-glm", "1.0.0")),
        (201, "published".to_owned()),
    );
    let record = "{\"name\":\"switch-glm\",\"vers\":\"1.0.0\",\"deps\":[],\"cksum\":\
                  \"bc4a71180870f7945155fbb02f4b0a2e3faa2a62d6d31b7039013055ed19869a\",\"yanked\":false}";
    let records = format!("[{record}]");
    let line = format!("{record}\n");

    for (path, content_type, body) in [
        ("/health", Some(TEXT), "ok"),
        ("//health/?probe=1", Some(TEXT), "ok"),
        ("/api/v1/packages", Some(JSON), "[\"switch-glm\"]"),
        ("/api/v1/packages/switch-glm", Some(JSON), records.as_str()),
        ("/index/sw/it/switch-glm", None, line.as_str()),
        (
            "/archives/switch-glm/switch-glm-1.0.0.tar.zst",
            None,
            "package",
        ),
    ] {
        let response = registry.exchange(&format!("GET {path}"), "", b"");

        assert_eq!(response.status, 200, "{path}");
        assert_eq!(response.header("content-type"), content_type, "{path}");
        assert_eq!(
            response.header("content-length"),
            Some(body.len().to_string().as_str()),
            "{path}",
        );
        assert_eq!(response.body, body, "{path}");
    }
}

#[test]
fn a_version_is_yanked_and_restored() {
    let registry = Registry::serve(&[], &[]);
    assert_eq!(registry.publish(&envelope("switch-glm", "1.0.0")).0, 201);
    let yanked = || registry.get("/api/v1/packages/switch-glm").1;

    assert_eq!(
        registry.post("/api/v1/yank/switch-glm/1.0.0"),
        (200, "yanked".to_owned()),
    );
    assert!(yanked().contains("\"yanked\":true"));
    assert_eq!(
        registry.post("/api/v1/unyank/switch-glm/1.0.0"),
        (200, "unyanked".to_owned()),
    );
    assert!(yanked().contains("\"yanked\":false"));
}

#[test]
fn a_manual_refresh_is_scheduled_once() {
    // A closed proxy fails the refresh at once, so the test stays offline.
    let registry = Registry::serve(
        &["--allow-manual-refresh"],
        &[("HTTPS_PROXY", "http://127.0.0.1:9")],
    );

    assert_eq!(
        registry.post("/api/v1/mirror"),
        (202, "mirror refresh scheduled".to_owned()),
    );
    // Refused while the first runs, and for an hour after it.
    let (status, body) = registry.post("/api/v1/mirror");
    assert!(status == 409 || status == 429, "{status} {body}");
}
