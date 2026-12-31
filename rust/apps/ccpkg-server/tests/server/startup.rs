//! What the server and its commands do when they start.

use tempfile::TempDir;

use crate::support::{ccpkg, serve_to_exit, serve_until_logged};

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
fn every_mirroring_command_takes_the_limits_of_a_mirror_run() {
    for subcommand in ["serve", "mirror"] {
        let output = ccpkg(&[subcommand, "--help"], &[]);

        let help = String::from_utf8_lossy(&output.stdout);
        for setting in [
            "--max-decompressed-bytes",
            "CCPKG_MAX_DECOMPRESSED_BYTES",
            "CCPKG_MIRROR_CONNECT_TIMEOUT",
            "CCPKG_MIRROR_IDLE_TIMEOUT",
        ] {
            assert!(help.contains(setting), "{setting}: {help}");
        }
    }
}

#[test]
fn every_limit_of_the_server_is_an_option_and_a_variable() {
    let output = ccpkg(&["serve", "--help"], &[]);

    let help = String::from_utf8_lossy(&output.stdout);
    for name in [
        "max-connections",
        "header-timeout",
        "max-header-bytes",
        "max-headers",
        "body-timeout",
        "min-body-rate",
        "write-timeout",
        "drain-timeout",
        "max-drained-bytes",
        "linger-timeout",
        "stop-timeout",
        "max-publish-bytes",
        "max-concurrent-publishes",
    ] {
        let variable = format!("CCPKG_{}", name.to_ascii_uppercase().replace('-', "_"));
        assert!(help.contains(&format!("--{name}")), "{name}: {help}");
        assert!(help.contains(&variable), "{variable}: {help}");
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
