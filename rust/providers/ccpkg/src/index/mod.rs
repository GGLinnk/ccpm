//! The ccpkg sparse package index.
//!
//! The index is a tree of static files, one per package, fetched over plain
//! HTTP. Each file is newline-delimited JSON: one [`IndexRecord`] per
//! published version, in publication order.

mod dependency;
mod path;
mod record;

pub use dependency::IndexDependency;
pub use path::index_path;
pub use record::IndexRecord;

use crate::error::{Error, Result};

/// Parse a sparse-index file into its records, one per non-empty line.
pub fn parse_index_file(text: &str) -> Result<Vec<IndexRecord>> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).map_err(|source| Error::MalformedIndex { source }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_multi_version_index_file() {
        let file = "\
{\"name\":\"switch-glm\",\"vers\":\"1.0.0\",\"deps\":[],\"cksum\":\"aa\"}
{\"name\":\"switch-glm\",\"vers\":\"1.0.1\",\"deps\":[{\"name\":\"switch-libnx\",\"req\":\">=4.0.0\"}],\"cksum\":\"bb\",\"yanked\":true}
";
        let records = parse_index_file(file).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].vers, "1.0.0");
        assert!(!records[0].yanked);
        assert_eq!(records[1].deps[0].name, "switch-libnx");
        assert!(records[1].yanked);
    }

    #[test]
    fn an_empty_index_file_holds_no_records() {
        assert!(parse_index_file("\n  \n").unwrap().is_empty());
    }

    #[test]
    fn rejects_a_malformed_record() {
        assert!(matches!(
            parse_index_file("not json"),
            Err(Error::MalformedIndex { .. }),
        ));
    }
}
