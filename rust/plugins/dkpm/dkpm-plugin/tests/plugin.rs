//! The plugin executable, driven over its standard streams as ccpm drives it.

use std::io::Write;
use std::process::{Command, Output, Stdio};

use ccpm_plugin_protocol::{
    Error, Hello, PROTOCOL_VERSION, Ready, Response, read_message, write_message,
};
use tempfile::TempDir;

/// Run the plugin on `input` in an empty home directory, until it exits.
fn run(arguments: &[&str], environment: &[(&str, &str)], input: &[u8]) -> Output {
    let home = TempDir::new().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ccpm-plugin-dkpm"));
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("CCPM_") {
            command.env_remove(name);
        }
    }
    let mut child = command
        .args(arguments)
        .env("HOME", home.path())
        .env("USERPROFILE", home.path())
        .envs(environment.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

/// A handshake of a host that asks for these log settings.
fn session_logging(filter: &str, format: &str) -> Vec<u8> {
    let hello = format!(
        r#"{{"protocol_version":{PROTOCOL_VERSION},"log":{{"filter":"{filter}","format":"{format}"}}}}"#
    );
    frame(hello.len() as u32, hello.as_bytes())
}

/// The host's handshake followed by `frames`.
fn session(frames: &[u8]) -> Vec<u8> {
    let mut input = Vec::new();
    write_message(
        &mut input,
        &Hello {
            protocol_version: PROTOCOL_VERSION,
            log: None,
        },
    )
    .unwrap();
    input.extend_from_slice(frames);
    input
}

/// A frame whose length prefix declares `declared` bytes, followed by `payload`.
fn frame(declared: u32, payload: &[u8]) -> Vec<u8> {
    let mut bytes = declared.to_be_bytes().to_vec();
    bytes.extend_from_slice(payload);
    bytes
}

/// The replies following the handshake, when standard output holds protocol frames only.
fn replies(mut stdout: &[u8]) -> Vec<Response> {
    let _ready: Ready = read_message(&mut stdout).unwrap();
    let mut replies = Vec::new();
    while !stdout.is_empty() {
        let reply: Result<Response, Error> = read_message(&mut stdout);
        replies.push(reply.expect("standard output holds protocol frames only"));
    }
    replies
}

#[test]
fn a_host_closing_between_requests_ends_the_plugin_successfully() {
    let output = run(&[], &[], &session(&[]));
    assert!(output.status.success(), "{output:?}");
    assert!(replies(&output.stdout).is_empty());
}

#[test]
fn an_unreadable_request_is_answered_and_the_next_one_served() {
    let mut frames = frame(4, b"{{{{");
    let installed = br#"{"Installed":{"name":"switch-glm"}}"#;
    frames.extend(frame(installed.len() as u32, installed));

    let output = run(&[], &[], &session(&frames));

    let replies = replies(&output.stdout);
    assert_eq!(replies.len(), 2, "{output:?}");
    assert!(replies[0].is_err(), "{replies:?}");
    assert!(replies[1].is_ok(), "{replies:?}");
    assert!(output.status.success(), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unreadable request"), "{stderr}");
}

#[test]
fn a_frame_cut_short_is_a_reported_failure() {
    let output = run(&[], &[], &session(&frame(100, b"{}")));

    assert!(!output.status.success(), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("ended inside a frame"), "{stderr}");
}

#[test]
fn a_frame_over_the_size_limit_is_a_reported_failure() {
    let output = run(&[], &[], &session(&frame(u32::MAX, b"")));

    assert!(!output.status.success(), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("too large"), "{stderr}");
}

#[test]
fn logs_the_tls_provider_to_standard_error_only() {
    let output = run(&[], &[], &session(&[]));

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("TLS provider"), "{stderr}");
    assert!(replies(&output.stdout).is_empty());
}

#[test]
fn takes_its_log_filter_from_its_own_option_and_variable() {
    let by_option = run(&["--log-level", "off"], &[], &session(&[]));
    let by_variable = run(&[], &[("CCPM_PLUGIN_DKPM_LOG", "off")], &session(&[]));

    for output in [by_option, by_variable] {
        assert!(output.status.success(), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
    }
}

#[test]
fn takes_the_log_filter_of_the_host() {
    let output = run(&[], &[], &session_logging("off", "human"));

    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[test]
fn takes_the_log_format_of_the_host() {
    let output = run(&[], &[], &session_logging("info", "json"));

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("TLS provider"), "{stderr}");
    assert!(stderr.lines().all(|line| line.starts_with('{')), "{stderr}");
}

#[test]
fn its_own_log_settings_win_over_those_of_the_host() {
    let by_option = run(
        &["--log-level", "info", "--log-format", "human"],
        &[],
        &session_logging("off", "json"),
    );
    let by_variable = run(
        &[],
        &[
            ("CCPM_PLUGIN_DKPM_LOG", "info"),
            ("CCPM_PLUGIN_DKPM_LOG_FORMAT", "human"),
        ],
        &session_logging("off", "json"),
    );

    for output in [by_option, by_variable] {
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("TLS provider"), "{stderr}");
        assert!(!stderr.starts_with('{'), "{stderr}");
    }
}

#[test]
fn never_reads_rust_log() {
    let output = run(&[], &[("RUST_LOG", "off")], &session(&[]));

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("TLS provider"), "{stderr}");
}
