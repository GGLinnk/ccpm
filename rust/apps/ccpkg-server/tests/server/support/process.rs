//! Running the `ccpkg` executable.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use tempfile::TempDir;

use super::constants::{PATIENCE, POLL_INTERVAL, TOKEN};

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
pub fn prepared_root() -> TempDir {
    let root = TempDir::new().unwrap();
    let data = root.path().join("data");
    fs::create_dir(&data).unwrap();
    fs::write(data.join("tokens"), format!("{TOKEN}\n")).unwrap();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    fs::write(data.join("mirror-last-run"), now.as_secs().to_string()).unwrap();
    root
}

/// `ccpkg serve` on `address`, free of the configuration of the machine running the test.
pub fn command(data: &Path, address: &str) -> Command {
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
