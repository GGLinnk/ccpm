//! In-memory TLS handshakes against the certificates of `tests/fixtures`.
//!
//! The certificates were made with `openssl`, valid for a hundred years, for `localhost`.
//! `root` is RSA-2048 and signs the leaves named after their key.
//! `weak-root` is RSA-1024 and signs `under-weak-root`, an RSA-2048 leaf.

use std::sync::Arc;

use rustls::crypto::CryptoProvider;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use rustls::sign::{CertifiedKey, Signer, SigningKey, SingleCertAndKey};
use rustls::{
    ClientConfig, ClientConnection, Error, RootCertStore, ServerConfig, ServerConnection,
    SignatureAlgorithm, SignatureScheme, SupportedProtocolVersion,
};

/// A server identity and the authority that signed it.
pub struct Identity {
    root: &'static [u8],
    certificate: &'static [u8],
    key: &'static [u8],
}

macro_rules! identity {
    ($name:ident, $root:literal, $leaf:literal) => {
        pub const $name: Identity = Identity {
            root: include_bytes!(concat!("../fixtures/", $root, ".pem")),
            certificate: include_bytes!(concat!("../fixtures/", $leaf, ".pem")),
            key: include_bytes!(concat!("../fixtures/", $leaf, ".key")),
        };
    };
}

identity!(RSA_1024, "root", "rsa1024");
identity!(RSA_2048, "root", "rsa2048");
identity!(RSA_4096, "root", "rsa4096");
identity!(ECDSA_P256, "root", "ecdsa-p256");
identity!(UNDER_WEAK_ROOT, "weak-root", "under-weak-root");

/// A server key that never signs with more than SHA-256.
///
/// An RSA-PSS signature with SHA-512 does not fit in the 1024-bit key a client must refuse.
#[derive(Debug)]
struct Sha256Signing(Arc<dyn SigningKey>);

impl SigningKey for Sha256Signing {
    fn choose_scheme(&self, offered: &[SignatureScheme]) -> Option<Box<dyn Signer>> {
        let fitting: Vec<SignatureScheme> = offered
            .iter()
            .copied()
            .filter(|scheme| {
                !matches!(
                    scheme,
                    SignatureScheme::RSA_PKCS1_SHA384
                        | SignatureScheme::RSA_PKCS1_SHA512
                        | SignatureScheme::RSA_PSS_SHA384
                        | SignatureScheme::RSA_PSS_SHA512,
                )
            })
            .collect();
        self.0.choose_scheme(&fitting)
    }

    fn algorithm(&self) -> SignatureAlgorithm {
        self.0.algorithm()
    }
}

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
