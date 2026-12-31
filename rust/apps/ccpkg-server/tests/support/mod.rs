//! A registry server running as a child process.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tempfile::TempDir;

/// The API token the registry accepts.
pub const TOKEN: &str = "test-api-token";

/// How long the server may take to listen or to exit.
const PATIENCE: Duration = Duration::from_secs(30);

/// How often the server is polled while waiting for it.
const POLL_INTERVAL: Duration = Duration::from_millis(20);

/// A served registry, stopped when dropped.
pub struct Registry {
    child: Child,
    address: SocketAddr,
    root: TempDir,
}

impl Registry {
    /// Serve an empty registry with the extra `arguments` and `environment`.
    pub fn serve(arguments: &[&str], environment: &[(&str, &str)]) -> Self {
        let root = prepared_root();
        let address = free_address();
        let log = File::create(root.path().join("server.log")).unwrap();
        let child = command(&root.path().join("data"), &address.to_string())
            .args(arguments)
            .envs(environment.iter().copied())
            .stderr(log)
            .spawn()
            .unwrap();
        let mut registry = Registry {
            child,
            address,
            root,
        };
        registry.wait_until_listening();
        registry
    }

    /// The directory holding the data directory, where nothing else may appear.
    pub fn root(&self) -> &Path {
        self.root.path()
    }

    /// The status and body answering a request without a body.
    pub fn get(&self, path: &str) -> (u16, String) {
        self.exchange(&format!("GET {path} HTTP/1.1\r\n"), "", b"")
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

    /// Everything answering `requests`, sent one after the other on a single connection.
    pub fn converse(&self, requests: &[u8]) -> String {
        let mut stream = TcpStream::connect(self.address).unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        // A server refusing a body may answer before all of it is sent.
        let _ = stream.write_all(requests);
        let mut responses = Vec::new();
        let _ = stream.read_to_end(&mut responses);
        String::from_utf8_lossy(&responses).into_owned()
    }

    fn put_publish(&self, framing: &str, body: &[u8]) -> (u16, String) {
        let headers = format!("Authorization: Bearer {TOKEN}\r\n{framing}");
        self.exchange("PUT /api/v1/publish HTTP/1.1\r\n", &headers, body)
    }

    fn exchange(&self, request_line: &str, headers: &str, body: &[u8]) -> (u16, String) {
        let mut stream = TcpStream::connect(self.address).unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        let head = format!("{request_line}Host: localhost\r\nConnection: close\r\n{headers}\r\n");
        stream.write_all(head.as_bytes()).unwrap();
        // A server refusing a body may stop reading it before it is all sent.
        let _ = stream.write_all(body);
        let mut response = Vec::new();
        let mut chunk = [0_u8; 1024];
        // The status and the body arrive before any reset of a connection closed with unread data.
        while let Ok(read) = stream.read(&mut chunk) {
            if read == 0 {
                break;
            }
            response.extend_from_slice(&chunk[..read]);
        }
        let response = String::from_utf8_lossy(&response);
        let status = response
            .split_whitespace()
            .nth(1)
            .and_then(|status| status.parse().ok())
            .unwrap_or_else(|| panic!("no HTTP status in {response:?}"));
        let body = response
            .split_once("\r\n\r\n")
            .map_or_else(String::new, |(_, body)| body.to_owned());
        (status, body)
    }

    fn wait_until_listening(&mut self) {
        let deadline = Instant::now() + PATIENCE;
        while TcpStream::connect(self.address).is_err() {
            let exited = self.child.try_wait().unwrap();
            assert!(
                exited.is_none() && Instant::now() < deadline,
                "the server does not listen: {exited:?}\n{}",
                fs::read_to_string(self.root.path().join("server.log")).unwrap(),
            );
            thread::sleep(POLL_INTERVAL);
        }
    }
}

impl Drop for Registry {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Run `ccpkg serve` to its end, returning whether it succeeded and what it wrote to stderr.
pub fn serve_to_exit(environment: &[(&str, &str)]) -> (bool, String) {
    let root = prepared_root();
    let log_path = root.path().join("server.log");
    let mut child = command(&root.path().join("data"), "127.0.0.1:0")
        .envs(environment.iter().copied())
        .stderr(File::create(&log_path).unwrap())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + PATIENCE;
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            child.kill().unwrap();
            break child.wait().unwrap();
        }
        thread::sleep(POLL_INTERVAL);
    };
    (status.success(), fs::read_to_string(log_path).unwrap())
}

/// Run `ccpkg` to its end with `arguments`, returning what it printed.
pub fn ccpkg(arguments: &[&str], environment: &[(&str, &str)]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ccpkg"))
        .args(arguments)
        .envs(environment.iter().copied())
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// Serve a registry until its log holds `expected`, and return that log.
///
/// Without a `last_run` record, the first refresh starts at once, over the network.
pub fn serve_until_logged(
    last_run: Option<&str>,
    environment: &[(&str, &str)],
    expected: &str,
) -> String {
    let root = TempDir::new().unwrap();
    let data = root.path().join("data");
    if let Some(record) = last_run {
        fs::create_dir(&data).unwrap();
        fs::write(data.join("mirror-last-run"), record).unwrap();
    }
    let log_path = root.path().join("server.log");
    let mut child = command(&data, "127.0.0.1:0")
        .envs(environment.iter().copied())
        .stderr(File::create(&log_path).unwrap())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + PATIENCE;
    let mut log = String::new();
    while !log.contains(expected) && Instant::now() < deadline {
        let exited = child.try_wait().unwrap();
        thread::sleep(POLL_INTERVAL);
        log = fs::read_to_string(&log_path).unwrap();
        if exited.is_some() {
            break;
        }
    }
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(log.contains(expected), "{log}");
    log
}

/// A data directory holding one token and a mirror timestamp recent enough to stay offline.
fn prepared_root() -> TempDir {
    let root = TempDir::new().unwrap();
    let data = root.path().join("data");
    fs::create_dir(&data).unwrap();
    fs::write(data.join("tokens"), format!("{TOKEN}\n")).unwrap();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    fs::write(data.join("mirror-last-run"), now.as_secs().to_string()).unwrap();
    root
}

/// `ccpkg serve` on `address`, free of the configuration of the machine running the test.
fn command(data: &Path, address: &str) -> Command {
    let mut command = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_ccpkg")));
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("CCPKG_") {
            command.env_remove(name);
        }
    }
    command
        .args(["serve", "--addr", address, "--data"])
        .arg(data)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    command
}

/// A loopback address whose port is free.
fn free_address() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
}
