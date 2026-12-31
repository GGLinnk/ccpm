//! The server identities of `tests/fixtures`.

/// A server identity and the authority that signed it.
pub struct Identity {
    pub(super) root: &'static [u8],
    pub(super) certificate: &'static [u8],
    pub(super) key: &'static [u8],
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
