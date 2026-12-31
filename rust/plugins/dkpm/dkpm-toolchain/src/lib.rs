//! devkitPro discovery, target presets, and toolchain flag generation.

mod constants;
mod devkitpro;
mod error;
mod host;
mod switch_target;

pub use devkitpro::Devkitpro;
pub use error::{Error, Result};
pub use switch_target::SwitchTarget;
