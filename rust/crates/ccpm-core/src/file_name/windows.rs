//! How Windows reads a file name.

use crate::file_name::constants::WINDOWS_DEVICE_NAMES;

/// The device `name` stands for, when its part before the first dot names one.
pub fn windows_device(name: &str) -> Option<&'static str> {
    let stem = name.split('.').next()?.trim_end_matches(' ');
    WINDOWS_DEVICE_NAMES
        .iter()
        .copied()
        .find(|device| stem.eq_ignore_ascii_case(device))
}

/// Whether Windows drops the end of `name`, which would then name another file.
pub fn windows_drops_the_end(name: &str) -> bool {
    name.ends_with(['.', ' '])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_device_with_or_without_an_extension() {
        for (name, device) in [
            ("con", "CON"),
            ("NUL.tar.gz", "NUL"),
            ("Com7", "COM7"),
            ("lpt²", "LPT²"),
            ("aux .a", "AUX"),
        ] {
            assert_eq!(windows_device(name), Some(device), "{name:?}");
        }
        for name in ["console", "nul_", ".nul", "com10"] {
            assert_eq!(windows_device(name), None, "{name:?}");
        }
    }

    #[test]
    fn drops_a_trailing_dot_or_space() {
        assert!(windows_drops_the_end("name."));
        assert!(windows_drops_the_end("name "));
        assert!(!windows_drops_the_end(".name"));
    }
}
