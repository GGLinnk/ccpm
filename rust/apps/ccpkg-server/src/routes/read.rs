//! The routes anyone may read.

use ccpm_ccpkg::check_package_name;
use hyper::StatusCode;

use crate::error::Result;
use crate::routes::blocking::blocking;
use crate::routes::registry::Registry;
use crate::routes::reply::{self, Reply};
use crate::validate::{InputError, check_release};

/// Serve a package's sparse-index file; the package name is the last segment.
pub(super) async fn index(registry: &Registry, segments: &[&str]) -> Result<Reply> {
    let Some(name) = segments.last() else {
        return Ok(reply::not_found());
    };
    if let Err(refused) = check_package_name("package name", name) {
        return Ok(reply::bad_request(&InputError::from(refused)));
    }
    let storage = registry.storage.clone();
    let name = (*name).to_owned();
    let text = blocking(move || storage.read_index_raw(&name)).await?;
    Ok(text.map_or_else(reply::not_found, |text| reply::data(StatusCode::OK, text)))
}

/// Serve a package version's archive.
pub(super) async fn archive(registry: &Registry, name: &str, file: &str) -> Result<Reply> {
    let version = file
        .strip_prefix(&format!("{name}-"))
        .and_then(|rest| rest.strip_suffix(".tar.zst"));
    let Some(version) = version else {
        return Ok(reply::not_found());
    };
    if let Err(refused) = check_release(name, version) {
        return Ok(reply::bad_request(&refused));
    }
    let storage = registry.storage.clone();
    let (name, version) = (name.to_owned(), version.to_owned());
    let archive = blocking(move || storage.open_archive(&name, &version)).await?;
    Ok(archive.map_or_else(reply::not_found, |(file, length)| {
        reply::file(tokio::fs::File::from_std(file), length)
    }))
}

/// Serve the sorted list of every package name in the index.
pub(super) async fn packages(registry: &Registry) -> Result<Reply> {
    let storage = registry.storage.clone();
    let names = blocking(move || storage.list_packages()).await?;
    reply::json(&names)
}

/// Serve a package's published version records as a JSON array.
pub(super) async fn records(registry: &Registry, name: &str) -> Result<Reply> {
    if let Err(refused) = check_package_name("package name", name) {
        return Ok(reply::bad_request(&InputError::from(refused)));
    }
    let storage = registry.storage.clone();
    let name = name.to_owned();
    let records = blocking(move || storage.read_index(&name)).await?;
    reply::json(&records)
}
