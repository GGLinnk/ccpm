//! A home whose fake plugin has a package source and a record of what it installed.

use std::fs;
use std::path::PathBuf;
use std::process::Output;

use crate::{Home, printed};

impl Home {
    /// The file the fake plugin records its installed packages in.
    pub(crate) fn prefix(&self) -> PathBuf {
        self.0.path().join("installed")
    }

    /// Make the installed packages be these, listed as `name=version,name=version`.
    pub(crate) fn hold(&self, packages: &str) {
        fs::write(self.prefix(), packages.replace(',', "\n")).unwrap();
    }

    /// The installed packages as `name=version`, in order of name.
    pub(crate) fn held(&self) -> Vec<String> {
        let text = fs::read_to_string(self.prefix()).unwrap_or_default();
        let mut held: Vec<String> = text.lines().map(str::to_owned).collect();
        held.sort();
        held
    }

    /// Run a command with a working fake plugin, whose source offers `packages`.
    pub(crate) fn offering(
        &self,
        packages: &str,
        arguments: &[&str],
        environment: &[(&str, &str)],
    ) -> Output {
        let prefix = self.prefix();
        let mut all = vec![
            ("FAKE_PLUGIN_TOOLCHAIN", "ready"),
            ("FAKE_PLUGIN_PACKAGES", packages),
            ("FAKE_PLUGIN_PREFIX", prefix.to_str().unwrap()),
        ];
        all.extend_from_slice(environment);
        self.run(arguments, &all, "")
    }

    /// The text of `ccpm.lock`, empty when there is none.
    pub(crate) fn lock_text(&self) -> String {
        fs::read_to_string(self.0.path().join("ccpm.lock")).unwrap_or_default()
    }
}

/// What a command printed, having succeeded.
pub(crate) fn succeeded(output: &Output) -> String {
    let printed = printed(output);
    assert!(output.status.success(), "{printed}");
    printed
}

/// What a command printed, having failed.
pub(crate) fn failed(output: &Output) -> String {
    let printed = printed(output);
    assert!(!output.status.success(), "{printed}");
    printed
}
