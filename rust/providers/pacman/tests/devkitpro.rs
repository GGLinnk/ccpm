//! The provider against the real devkitPro repositories.
//!
//! These need the network, so they run only when asked, with `-- --ignored`.

use ccpm_http::TlsSelection;
use ccpm_pacman::{InstallPrefix, InstallResult, PacmanClient, Repository, ResolveRequest};

/// Two small packages without dependencies, one compressed with xz and one with zstd.
const PACKAGES: [&str; 2] = ["gba-pkg-config", "dkp-meson-scripts"];

#[test]
#[ignore = "needs the network"]
fn refreshes_the_index_and_installs_a_package_of_each_compression() {
    println!("TLS provider: {:?}", TlsSelection::detect());
    let temp = tempfile::TempDir::new().unwrap();
    let repository = Repository::new("https://pkg.devkitpro.org/packages", "dkp-libs").unwrap();
    let prefix = InstallPrefix::new(temp.path()).unwrap();
    let mut client = PacmanClient::new(vec![repository], prefix);

    client.refresh().unwrap();
    let request = ResolveRequest::from_names(PACKAGES.map(String::from));
    let results = client.ensure_installed(&request).unwrap();

    println!("{results:?}");
    assert_eq!(results.len(), PACKAGES.len());
    assert!(
        results
            .iter()
            .all(|result| matches!(result, InstallResult::Installed(_))),
    );
}
