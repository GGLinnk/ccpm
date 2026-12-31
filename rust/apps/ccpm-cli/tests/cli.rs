//! The `ccpm` executable and its log stream.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

/// A token no output may carry.
const TOKEN: &str = "hunter2-token-value";

/// An empty home directory holding the only files `ccpm` may write.
struct Home(TempDir);

impl Home {
    fn new() -> Self {
        Home(TempDir::new().unwrap())
    }

    fn token_file(&self) -> PathBuf {
        self.0.path().join(".ccpm").join("ccpkg-token")
    }

    /// Run `ccpm` in this home with `input` on standard input.
    fn run(&self, arguments: &[&str], environment: &[(&str, &str)], input: &str) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ccpm"));
        for (name, _) in std::env::vars_os() {
            let upper = name.to_string_lossy().to_ascii_uppercase();
            if upper.starts_with("CCPM_") || upper.ends_with("_PROXY") {
                command.env_remove(name);
            }
        }
        let mut child = command
            .args(arguments)
            .current_dir(self.0.path())
            .env("HOME", self.0.path())
            .env("USERPROFILE", self.0.path())
            .envs(environment.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // A command that ends without reading its input closes the pipe first.
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        child.wait_with_output().unwrap()
    }

    /// Publish a small project to an HTTPS address nothing listens on, which builds a TLS client.
    fn publish(&self, arguments: &[&str], environment: &[(&str, &str)]) -> Output {
        fs::write(
            self.0.path().join("ccpm.toml"),
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nlanguage = \"c\"\nkind = \"app\"\n",
        )
        .unwrap();
        fs::create_dir_all(self.token_file().parent().unwrap()).unwrap();
        fs::write(self.token_file(), TOKEN).unwrap();
        let mut all = arguments.to_vec();
        all.extend(["publish", "--registry", "https://127.0.0.1:1"]);
        self.run(&all, environment, "")
    }
}

/// Everything a run printed.
fn printed(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    )
}

#[test]
fn logs_the_tls_provider_to_standard_error() {
    let output = Home::new().publish(&[], &[]);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("TLS provider"), "{stderr}");
    assert!(output.stdout.is_empty(), "{output:?}");
}

#[test]
fn takes_its_log_filter_from_its_option_and_variable() {
    let by_option = Home::new().publish(&["--log-level", "off"], &[]);
    let by_variable = Home::new().publish(&[], &[("CCPM_LOG", "off")]);

    for output in [by_option, by_variable] {
        let printed = printed(&output);
        assert!(!printed.contains("TLS provider"), "{printed}");
        assert!(printed.contains("publishing to the registry"), "{printed}");
    }
}

#[test]
fn never_reads_rust_log() {
    let output = Home::new().publish(&[], &[("RUST_LOG", "off")]);

    let printed = printed(&output);
    assert!(printed.contains("TLS provider"), "{printed}");
}

#[test]
fn never_prints_the_token_it_publishes_with() {
    let output = Home::new().publish(&["--log-level", "trace"], &[]);

    let printed = printed(&output);
    assert!(printed.contains("publishing to the registry"), "{printed}");
    assert!(!printed.contains(TOKEN), "{printed}");
}
