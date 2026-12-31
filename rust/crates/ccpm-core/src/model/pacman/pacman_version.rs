//! Pacman package versions.
//!
//! devkitPro packages are versioned in pacman's `[epoch:]pkgver[-pkgrel]` scheme.
//! The `vercmp` algorithm orders them, not semver.

use std::cmp::Ordering;
use std::fmt;

/// A pacman package version, ordered by the pacman `vercmp` algorithm.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PacmanVersion(String);

impl PacmanVersion {
    /// Wrap a raw `[epoch:]pkgver[-pkgrel]` version string.
    pub fn new(raw: impl Into<String>) -> Self {
        PacmanVersion(raw.into())
    }

    /// The raw version string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PacmanVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl PartialOrd for PacmanVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for PacmanVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        version_compare(&self.0, &other.0)
    }
}

/// Compare two pacman version strings: epoch, then pkgver, then pkgrel.
fn version_compare(a: &str, b: &str) -> Ordering {
    let (epoch_a, version_a, release_a) = split_version(a);
    let (epoch_b, version_b, release_b) = split_version(b);
    epoch_a
        .cmp(&epoch_b)
        .then_with(|| compare_segments(version_a, version_b))
        .then_with(|| match (release_a, release_b) {
            (Some(release_a), Some(release_b)) => compare_segments(release_a, release_b),
            // A missing pkgrel does not break a tie, matching pacman.
            _ => Ordering::Equal,
        })
}

/// Split `[epoch:]pkgver[-pkgrel]` into its three parts.
fn split_version(version: &str) -> (u64, &str, Option<&str>) {
    let (epoch, rest) = match version.split_once(':') {
        Some((epoch, rest)) if epoch.bytes().all(|byte| byte.is_ascii_digit()) => {
            (epoch.parse().unwrap_or(0), rest)
        }
        _ => (0, version),
    };
    match rest.rsplit_once('-') {
        Some((pkgver, pkgrel)) => (epoch, pkgver, Some(pkgrel)),
        None => (epoch, rest, None),
    }
}

/// Compare two version strings segment by segment, after pacman's `rpmvercmp`.
///
/// A segment is a run of digits or a run of letters; separators are skipped.
/// A numeric segment outranks an alphabetic one, numeric segments compare by
/// value, and a leftover numeric segment wins while a leftover alphabetic one
/// loses.
fn compare_segments(a: &str, b: &str) -> Ordering {
    let segments_a = segments(a);
    let segments_b = segments(b);
    for (segment_a, segment_b) in segments_a.iter().zip(&segments_b) {
        let ordering = compare_segment(segment_a, segment_b);
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
    match segments_a.len().cmp(&segments_b.len()) {
        Ordering::Equal => Ordering::Equal,
        Ordering::Greater => leftover_ordering(segments_a[segments_b.len()].numeric, true),
        Ordering::Less => leftover_ordering(segments_b[segments_a.len()].numeric, false),
    }
}

/// The ordering contributed by a leftover segment on the longer string.
fn leftover_ordering(numeric: bool, longer_is_first: bool) -> Ordering {
    // A leftover numeric segment makes its string the greater one; a leftover
    // alphabetic segment makes it the lesser one.
    let longer_wins = if numeric {
        Ordering::Greater
    } else {
        Ordering::Less
    };
    if longer_is_first {
        longer_wins
    } else {
        longer_wins.reverse()
    }
}

/// One alphanumeric run of a version string.
struct Segment<'a> {
    numeric: bool,
    text: &'a str,
}

/// Split a version string into its alphanumeric segments.
fn segments(text: &str) -> Vec<Segment<'_>> {
    let bytes = text.as_bytes();
    let mut segments = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if !bytes[index].is_ascii_alphanumeric() {
            index += 1;
            continue;
        }
        let numeric = bytes[index].is_ascii_digit();
        let start = index;
        while index < bytes.len()
            && bytes[index].is_ascii_alphanumeric()
            && bytes[index].is_ascii_digit() == numeric
        {
            index += 1;
        }
        segments.push(Segment {
            numeric,
            text: &text[start..index],
        });
    }
    segments
}

/// Compare two like-positioned segments.
fn compare_segment(a: &Segment<'_>, b: &Segment<'_>) -> Ordering {
    match (a.numeric, b.numeric) {
        // A numeric segment is always newer than an alphabetic one.
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (true, true) => {
            // Numeric segments compare by value: with leading zeros stripped,
            // the longer digit run is larger, ties broken lexically.
            let digits_a = a.text.trim_start_matches('0');
            let digits_b = b.text.trim_start_matches('0');
            digits_a
                .len()
                .cmp(&digits_b.len())
                .then_with(|| digits_a.cmp(digits_b))
        }
        (false, false) => a.text.cmp(b.text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(raw: &str) -> PacmanVersion {
        PacmanVersion::new(raw)
    }

    #[test]
    fn orders_numeric_release_versions() {
        assert!(version("1.0.0-1") < version("1.0.1-1"));
        assert!(version("1.3-1") < version("1.3.1-1"));
        assert!(version("1.0.0-1") < version("1.0.0-2"));
        assert_eq!(
            version("2.30.0-1").cmp(&version("2.30.0-1")),
            Ordering::Equal
        );
    }

    #[test]
    fn numeric_segments_compare_by_value_not_lexically() {
        assert!(version("1.9.0-1") < version("1.10.0-1"));
        assert!(version("1.0.0-1") < version("1.0.0-10"));
    }

    #[test]
    fn epoch_outranks_the_version() {
        assert!(version("1.0.0-1") < version("1:0.1.0-1"));
        assert!(version("2:1.0-1") > version("1:9.9-9"));
    }

    #[test]
    fn an_absent_pkgrel_does_not_break_a_tie() {
        assert_eq!(version("1.2.3").cmp(&version("1.2.3-5")), Ordering::Equal);
    }
}
