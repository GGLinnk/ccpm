//! The index-file path scheme.

/// The index-file path for a package, relative to the index base URL.
///
/// Follows cargo's sparse-index layout: packages are bucketed by name length
/// and leading characters so no directory grows without bound. The name is
/// lowercased for the path.
pub fn index_path(name: &str) -> String {
    let name = name.to_ascii_lowercase();
    match name.len() {
        0 => name,
        1 => format!("1/{name}"),
        2 => format!("2/{name}"),
        3 => format!("3/{}/{name}", &name[..1]),
        _ => format!("{}/{}/{name}", &name[..2], &name[2..4]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckets_by_name_length_and_prefix() {
        assert_eq!(index_path("a"), "1/a");
        assert_eq!(index_path("ab"), "2/ab");
        assert_eq!(index_path("abc"), "3/a/abc");
        assert_eq!(index_path("switch-glm"), "sw/it/switch-glm");
    }

    #[test]
    fn lowercases_the_name() {
        assert_eq!(index_path("Switch-GLM"), "sw/it/switch-glm");
    }
}
