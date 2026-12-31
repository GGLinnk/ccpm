//! What the server does when its host asks it to stop.

use std::process::Command;

use crate::support::{Registry, TOKEN, envelope};

/// Ask the server to stop, as a container host does.
fn terminate(registry: &Registry) {
    let sent = Command::new("kill")
        .args(["-TERM", &registry.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success());
}

#[test]
fn an_idle_server_stops_with_success() {
    let mut registry = Registry::serve(&[], &[]);
    let _idle = registry.connect();

    terminate(&registry);

    let status = registry.exit_status().expect("the server did not stop");
    assert!(status.success(), "{status}: {}", registry.log());
}

#[test]
fn a_publish_under_way_ends_before_the_server_stops() {
    let mut registry = Registry::serve(&["--stop-timeout", "20"], &[]);
    let body = envelope("switch-glm", "1.0.0");
    let mut connection = registry.connect();
    let head = format!(
        "PUT /api/v1/publish HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {TOKEN}\r\n\
         Expect: 100-continue\r\nContent-Length: {}\r\n\r\n",
        body.len(),
    );
    connection.send(head.as_bytes()).unwrap();
    // The invitation says that the publish is under way.
    assert_eq!(
        connection.response().map(|response| response.status),
        Some(100)
    );

    terminate(&registry);
    while !registry.log().contains("asked to stop") {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    connection.send(&body).unwrap();

    assert_eq!(
        connection.response().map(|response| response.status),
        Some(201)
    );
    let status = registry.exit_status().expect("the server did not stop");
    assert!(status.success(), "{status}: {}", registry.log());
}
