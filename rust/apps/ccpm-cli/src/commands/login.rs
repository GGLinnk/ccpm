//! The `login` subcommand.

use std::fs;
use std::io::{self, BufRead, IsTerminal, Read, Write};
use std::path::Path;

use anyhow::{Context, Result, bail};
use clap::parser::ValueSource;

use crate::cli::LoginArgs;
use crate::commands::publish::token_path;
use crate::constants::{LINE_ENDING_BYTES, MAX_TOKEN_BYTES};

/// Store a ccpkg API token for later publishes.
///
/// `source` says where the value of `args` came from.
/// A token on the command line stays in the shell history, so it is refused.
pub fn run(args: &LoginArgs, source: Option<ValueSource>) -> Result<()> {
    let (token, origin) = match source {
        Some(ValueSource::CommandLine) => bail!(
            "a token written on the command line stays in the shell history, so none is stored; \
             type it at the prompt of `ccpm login`, pipe it on standard input, or set CCPM_TOKEN",
        ),
        Some(ValueSource::EnvVariable) => {
            let token = args.token.first().cloned().unwrap_or_default();
            (token, " from CCPM_TOKEN")
        }
        _ => (read_token()?, ""),
    };
    let token = checked(&token)?;

    let path = token_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    store(&path, token).with_context(|| format!("writing {}", path.display()))?;
    println!("Stored the ccpkg API token{origin}");
    Ok(())
}

/// Read a token typed without echo at a terminal, or else the first line of standard input.
fn read_token() -> Result<String> {
    let input = io::stdin();
    if input.is_terminal() {
        return rpassword::prompt_password("ccpkg API token: ").context("reading the token");
    }
    let longest = MAX_TOKEN_BYTES + LINE_ENDING_BYTES;
    let mut line = String::new();
    input
        .lock()
        .take(longest as u64)
        .read_line(&mut line)
        .context("reading the token from standard input")?;
    Ok(line)
}

/// The token without surrounding white space, when a request header can carry it.
fn checked(token: &str) -> Result<&str> {
    let token = token.trim();
    if token.is_empty() {
        bail!("the token is empty");
    }
    if token.len() > MAX_TOKEN_BYTES {
        bail!("the token is longer than {MAX_TOKEN_BYTES} bytes");
    }
    if token.contains(char::is_whitespace) {
        bail!("the token holds white space");
    }
    if !token.chars().all(|character| character.is_ascii_graphic()) {
        bail!("the token holds a character outside visible ASCII");
    }
    Ok(token)
}

/// Write the token to a file which, on Unix, only its owner can read.
fn store(path: &Path, token: &str) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, crate::constants::OWNER_ONLY_MODE);
    let mut file = options.open(path)?;
    // A file that already exists keeps its mode unless it is set again.
    #[cfg(unix)]
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(
        crate::constants::OWNER_ONLY_MODE,
    ))?;
    file.write_all(token.as_bytes())
}
