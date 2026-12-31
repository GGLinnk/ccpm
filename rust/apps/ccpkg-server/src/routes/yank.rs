//! The yank and unyank routes.

use hyper::StatusCode;

use crate::error::Result;
use crate::routes::blocking::blocking;
use crate::routes::registry::Registry;
use crate::routes::reply::{self, Reply};
use crate::storage::YankOutcome;
use crate::validate::check_release;

/// Apply a yank or unyank.
pub(super) async fn set(
    registry: &Registry,
    name: &str,
    version: &str,
    yanked: bool,
) -> Result<Reply> {
    if let Err(refused) = check_release(name, version) {
        return Ok(reply::bad_request(&refused));
    }
    let storage = registry.storage.clone();
    let (name, version) = (name.to_owned(), version.to_owned());
    let outcome = blocking(move || storage.set_yank(&name, &version, yanked)).await?;
    Ok(match outcome {
        YankOutcome::Done => {
            reply::text(StatusCode::OK, if yanked { "yanked" } else { "unyanked" })
        }
        YankOutcome::NotFound => reply::text(StatusCode::NOT_FOUND, "no such published version"),
    })
}
