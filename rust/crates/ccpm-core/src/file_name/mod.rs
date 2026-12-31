//! What a file name stands for on the supported hosts.

mod constants;
mod windows;

pub use windows::{windows_device, windows_drops_the_end};
