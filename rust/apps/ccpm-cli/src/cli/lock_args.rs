//! The arguments that say what a command may do to the lockfile.

use ccpm_build::LockWrite;

/// Whether a command may change `ccpm.lock`.
#[derive(clap::Args)]
pub struct LockArgs {
    /// Fail rather than change `ccpm.lock`.
    #[arg(long, env = "CCPM_LOCKED")]
    pub locked: bool,
}

impl LockArgs {
    /// What these arguments let a command do to the lockfile.
    pub fn write(&self) -> LockWrite {
        if self.locked {
            LockWrite::Refused
        } else {
            LockWrite::Allowed
        }
    }
}
