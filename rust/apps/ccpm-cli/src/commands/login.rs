//! The `login` subcommand.

use std::io::{self, BufRead, IsTerminal, Read};

use anyhow::{Context, Result, bail};
use clap::parser::ValueSource;

use crate::cli::LoginArgs;
use crate::constants::{LINE_ENDING_BYTES, MAX_TOKEN_BYTES};
use crate::registry::{self, Credentials};

/// Store the API token of one ccpkg registry for later publishes.
///
/// `source` says where the token of `args` came from.
/// A token on the command line stays in the shell history, so it is refused.
pub fn run(args: &LoginArgs, source: Option<ValueSource>) -> Result<()> {
    if source == Some(ValueSource::CommandLine) {
        bail!(
            "a token written on the command line stays in the shell history, so none is stored; \
             type it at the prompt of `ccpm login`, pipe it on standard input, or set CCPM_TOKEN",
        );
    }
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let home = home::home_dir().context("could not determine the home directory")?;
    registry::warn_of_unread_token(&home);
    let registry = registry::login_registry(args.registry.as_deref(), &cwd, &home)?;
    let address = registry.root();
    let (token, origin) = match source {
        Some(ValueSource::EnvVariable) => {
            let token = args.token.first().cloned().unwrap_or_default();
            (token, " from CCPM_TOKEN")
        }
        _ => (read_token(address)?, ""),
    };
    let token = checked(&token)?;

    let path = Credentials::path(&home);
    let mut credentials = Credentials::load(&path)?;
    credentials.set(&registry, token);
    credentials.save(&path)?;
    println!("Stored the API token of {address}{origin}");
    Ok(())
}

/// Read a token typed without echo at a terminal, or else the first line of standard input.
fn read_token(address: &str) -> Result<String> {
    let input = io::stdin();
    if input.is_terminal() {
        return rpassword::prompt_password(format!("API token of {address}: "))
            .context("reading the token");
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
