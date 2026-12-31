//! The token file `~/.ccpm/ccpkg-token`, which ccpm does not read.

use std::path::Path;

use crate::registry::defaults::UNREAD_TOKEN_FILE;

/// Say that the token file of `home` is not read, when there is one.
///
/// It is left in place: deleting a file of the user is theirs to do.
pub fn warn_of_unread_token(home: &Path) {
    let path = home.join(".ccpm").join(UNREAD_TOKEN_FILE);
    if path.exists() {
        eprintln!(
            "warning: {} is no longer read and may be deleted; \
             `ccpm login` stores a token for each registry",
            path.display(),
        );
    }
}
