//! An in-memory TLS handshake.

use std::sync::Arc;

use rustls::crypto::CryptoProvider;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use rustls::sign::{CertifiedKey, SingleCertAndKey};
use rustls::{
    ClientConfig, ClientConnection, Error, RootCertStore, ServerConfig, ServerConnection,
    SupportedProtocolVersion,
};

use super::identity::Identity;
use super::sha256_signing::Sha256Signing;

/// Run a handshake and return the client's verdict.
pub fn handshake(
    client: CryptoProvider,
    server: CryptoProvider,
    version: &'static SupportedProtocolVersion,
    identity: &Identity,
) -> Result<(), Error> {
    let mut roots = RootCertStore::empty();
    roots.add(CertificateDer::from_pem_slice(identity.root).unwrap())?;
    let client_config = ClientConfig::builder_with_provider(Arc::new(client))
        .with_protocol_versions(&[version])?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let key = server
        .key_provider
        .load_private_key(PrivateKeyDer::from_pem_slice(identity.key).unwrap())?;
    let certified = CertifiedKey::new(
        vec![CertificateDer::from_pem_slice(identity.certificate).unwrap()],
        Arc::new(Sha256Signing(key)),
    );
    let server_config = ServerConfig::builder_with_provider(Arc::new(server))
        .with_protocol_versions(&[version])?
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(SingleCertAndKey::from(certified)));

    let name = ServerName::try_from("localhost").unwrap();
    let mut client = ClientConnection::new(Arc::new(client_config), name)?;
    let mut server = ServerConnection::new(Arc::new(server_config))?;
    while client.is_handshaking() || server.is_handshaking() {
        let mut to_server = Vec::new();
        while client.wants_write() {
            client.write_tls(&mut to_server).unwrap();
        }
        let mut pending = to_server.as_slice();
        while !pending.is_empty() {
            server.read_tls(&mut pending).unwrap();
            server.process_new_packets()?;
        }

        let mut to_client = Vec::new();
        while server.wants_write() {
            server.write_tls(&mut to_client).unwrap();
        }
        let mut pending = to_client.as_slice();
        while !pending.is_empty() {
            client.read_tls(&mut pending).unwrap();
            client.process_new_packets()?;
        }
        assert!(
            !to_server.is_empty() || !to_client.is_empty(),
            "the handshake stalled",
        );
    }
    Ok(())
}
