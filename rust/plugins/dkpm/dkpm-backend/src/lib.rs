//! Native backend implementation that shells out to devkitPro tooling.
//!
//! Each capability is implemented by invoking the corresponding devkitPro
//! tool as a subprocess. When devkitPro is later reimplemented in-repo, these
//! subprocess calls become calls into in-repo Rust crates behind the same
//! traits.

mod native_backend;
mod process;

pub use native_backend::{
    NativeBuildBackend, NativeDebugBackend, NativePackageBackend, NativePackagingBackend,
};
