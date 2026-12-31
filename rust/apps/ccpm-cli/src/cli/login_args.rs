//! The arguments of `login`.

/// Arguments for the `login` subcommand.
#[derive(clap::Args)]
pub struct LoginArgs {
    /// The registry the token is for; defaults to the user's configured registry.
    #[arg(long, env = "CCPM_REGISTRY")]
    pub registry: Option<String>,
    /// The value of `CCPM_TOKEN`, or words of the command line, which are refused.
    ///
    /// Every word lands here, so that no parse error repeats a token.
    #[arg(
        env = "CCPM_TOKEN",
        hide = true,
        hide_env_values = true,
        num_args = 0..,
        trailing_var_arg = true,
        allow_hyphen_values = true,
    )]
    pub token: Vec<String>,
}
