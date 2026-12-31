//! The index-file path scheme.

/// The index-file path for a package, relative to the index base URL.
///
/// Cargo's sparse-index layout: buckets by name length and leading characters bound each directory.
/// The ASCII letters of the name are lowercased.
/// Every name has a path, a name the registry refuses included.
pub fn index_path(name: &str) -> String {
    let name = name.to_ascii_lowercase();
    // Lengths and buckets count characters, so that no character is split.
    let characters: Vec<char> = name.chars().collect();
    match characters.as_slice() {
        [] => name,
        [_] => format!("1/{name}"),
        [_, _] => format!("2/{name}"),
        [first, _, _] => format!("3/{first}/{name}"),
        [first, second, third, fourth, ..] => format!("{first}{second}/{third}{fourth}/{name}"),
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

    #[test]
    fn buckets_a_name_outside_ascii_between_its_characters() {
        // The second byte of this name is inside its second character.
        assert_eq!(index_path("aébc"), "aé/bc/aébc");
        assert_eq!(
            index_path("日本語のパッケージ"),
            "日本/語の/日本語のパッケージ"
        );
        assert_eq!(index_path("é"), "1/é");
        assert_eq!(index_path("éé"), "2/éé");
        assert_eq!(index_path("abé"), "3/a/abé");
    }
}
