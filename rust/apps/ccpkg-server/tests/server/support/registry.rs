//! A registry server running as a child process.

use std::fs::{self, File};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Child;
#[cfg(unix)]
use std::process::ExitStatus;
use std::thread;
use std::time::Instant;

use tempfile::TempDir;

use super::connection::Connection;
use super::constants::{PATIENCE, POLL_INTERVAL, SERVING, TOKEN};
use super::process::{command, prepared_root};
use super::response::Response;

/// A publish envelope carrying a small archive.
pub fn envelope(name: &str, version: &str) -> Vec<u8> {
    format!("{{\"name\":\"{name}\",\"vers\":\"{version}\",\"archive_base64\":\"cGFja2FnZQ==\"}}")
        .into_bytes()
}

/// A served registry, stopped when dropped.
pub struct Registry {
    child: Child,
    address: SocketAddr,
    root: TempDir,
}

impl Registry {
    /// Serve an empty registry with the extra `arguments` and `environment`.
    ///
    /// The server takes a port of its own choosing, so that no other test can be reached through it.
    pub fn serve(arguments: &[&str], environment: &[(&str, &str)]) -> Self {
        let root = prepared_root();
        let log_path = root.path().join("server.log");
        let log = File::create(&log_path).unwrap();
        let mut child = command(&root.path().join("data"), "127.0.0.1:0")
            .args(arguments)
            .envs(environment.iter().copied())
            .stderr(log)
            .spawn()
            .unwrap();
        let deadline = Instant::now() + PATIENCE;
        let address = loop {
            let log = fs::read_to_string(&log_path).unwrap();
            if let Some(address) = served_address(&log) {
                break address;
            }
            let exited = child.try_wait().unwrap();
            assert!(
                exited.is_none() && Instant::now() < deadline,
                "the server does not listen: {exited:?}\n{log}",
            );
            thread::sleep(POLL_INTERVAL);
        };
        Registry {
            child,
            address,
            root,
        }
    }

    /// The directory holding the data directory, where nothing else may appear.
    pub fn root(&self) -> &Path {
        self.root.path()
    }

    /// The data directory.
    pub fn data(&self) -> PathBuf {
        self.root.path().join("data")
    }

    /// What the server has logged.
    pub fn log(&self) -> String {
        fs::read_to_string(self.root.path().join("server.log")).unwrap()
    }

    /// A new connection to the server.
    pub fn connect(&self) -> Connection {
        Connection::open(self.address)
    }

    /// The process of the server.
    #[cfg(unix)]
    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// How the server ended, waiting for it no longer than the patience of a test.
    #[cfg(unix)]
    pub fn exit_status(&mut self) -> Option<ExitStatus> {
        let deadline = Instant::now() + PATIENCE;
        while Instant::now() < deadline {
            if let Some(status) = self.child.try_wait().unwrap() {
                return Some(status);
            }
            thread::sleep(POLL_INTERVAL);
        }
        None
    }

    /// The answer to one request on a connection of its own.
    pub fn exchange(&self, request_line: &str, headers: &str, body: &[u8]) -> Response {
        let mut connection = self.connect();
        let head = format!(
            "{request_line} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n{headers}\r\n"
        );
        connection.send(head.as_bytes()).unwrap();
        // A server refusing a body may stop reading it before it is all sent.
        let _ = connection.send(body);
        connection
            .response()
            .unwrap_or_else(|| panic!("no answer to {request_line}\n{}", self.log()))
    }

    /// The status and body answering a request without a body.
    pub fn get(&self, path: &str) -> (u16, String) {
        let response = self.exchange(&format!("GET {path}"), "", b"");
        (response.status, response.body)
    }

    /// The status and body answering an authenticated request without a body.
    pub fn post(&self, path: &str) -> (u16, String) {
        let authorization = format!("Authorization: Bearer {TOKEN}\r\n");
        let response = self.exchange(&format!("POST {path}"), &authorization, b"");
        (response.status, response.body)
    }

    /// The status and body answering an authenticated publish of `body`.
    pub fn publish(&self, body: &[u8]) -> (u16, String) {
        let framing = format!("Content-Length: {}\r\n", body.len());
        self.put_publish(&framing, body)
    }

    /// The status and body answering an authenticated publish sent without a declared length.
    pub fn publish_chunked(&self, body: &[u8]) -> (u16, String) {
        let mut chunked = format!("{:x}\r\n", body.len()).into_bytes();
        chunked.extend_from_slice(body);
        chunked.extend_from_slice(b"\r\n0\r\n\r\n");
        self.put_publish("Transfer-Encoding: chunked\r\n", &chunked)
    }

    fn put_publish(&self, framing: &str, body: &[u8]) -> (u16, String) {
        let headers = format!("Authorization: Bearer {TOKEN}\r\n{framing}");
        let response = self.exchange("PUT /api/v1/publish", &headers, body);
        (response.status, response.body)
    }
}

impl Drop for Registry {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The address the log of a server says it serves, once it does.
fn served_address(log: &str) -> Option<SocketAddr> {
    let line = log.lines().find(|line| line.contains(SERVING))?;
    let (_, rest) = line.split_once("addr=")?;
    rest.split_whitespace().next()?.parse().ok()
}
