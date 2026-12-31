//! Key exchange that refuses a secret the peer alone decided.

use rustls::crypto::{ActiveKeyExchange, SharedSecret, SupportedKxGroup};
use rustls::ffdhe_groups::FfdheGroup;
use rustls::{Error, NamedGroup, PeerMisbehaved, ProtocolVersion};

/// Wrap every group so that an all-zero shared secret ends the handshake.
///
/// TLS 1.3 requires the check for X25519 (RFC 8446, section 7.4.2).
pub(super) fn require_contributory(
    groups: &[&'static dyn SupportedKxGroup],
) -> Vec<&'static dyn SupportedKxGroup> {
    groups
        .iter()
        .map(|&group| {
            let wrapped: &'static dyn SupportedKxGroup =
                Box::leak(Box::new(ContributoryGroup(group)));
            wrapped
        })
        .collect()
}

/// A key exchange group whose exchanges check their secret.
#[derive(Debug)]
struct ContributoryGroup(&'static dyn SupportedKxGroup);

/// One exchange of a [`ContributoryGroup`].
struct ContributoryExchange(Box<dyn ActiveKeyExchange>);

impl SupportedKxGroup for ContributoryGroup {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        Ok(Box::new(ContributoryExchange(self.0.start()?)))
    }

    fn ffdhe_group(&self) -> Option<FfdheGroup<'static>> {
        self.0.ffdhe_group()
    }

    fn name(&self) -> NamedGroup {
        self.0.name()
    }

    fn fips(&self) -> bool {
        self.0.fips()
    }

    fn usable_for_version(&self, version: ProtocolVersion) -> bool {
        self.0.usable_for_version(version)
    }
}

impl ActiveKeyExchange for ContributoryExchange {
    fn complete(self: Box<Self>, peer_pub_key: &[u8]) -> Result<SharedSecret, Error> {
        let secret = self.0.complete(peer_pub_key)?;
        // Folded over every byte so that the time taken does not depend on the secret.
        let any_bit = secret
            .secret_bytes()
            .iter()
            .fold(0, |bits, byte| bits | byte);
        if any_bit == 0 {
            return Err(PeerMisbehaved::InvalidKeyShare.into());
        }
        Ok(secret)
    }

    fn ffdhe_group(&self) -> Option<FfdheGroup<'static>> {
        self.0.ffdhe_group()
    }

    fn pub_key(&self) -> &[u8] {
        self.0.pub_key()
    }

    fn group(&self) -> NamedGroup {
        self.0.group()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The X25519 group of the wrapped fallback.
    fn x25519() -> &'static dyn SupportedKxGroup {
        require_contributory(&rustls_rustcrypto::provider().kx_groups)
            .into_iter()
            .find(|group| group.name() == NamedGroup::X25519)
            .unwrap()
    }

    /// The points 0, 1 and p - 1 of Curve25519, little-endian.
    fn low_order_points() -> [[u8; 32]; 3] {
        let mut one = [0; 32];
        one[0] = 1;
        let mut minus_one = [0xff; 32];
        minus_one[0] = 0xec;
        minus_one[31] = 0x7f;
        [[0; 32], one, minus_one]
    }

    #[test]
    fn refuses_every_low_order_point() {
        for point in low_order_points() {
            let outcome = x25519().start().unwrap().complete(&point);
            assert!(
                matches!(
                    outcome,
                    Err(Error::PeerMisbehaved(PeerMisbehaved::InvalidKeyShare)),
                ),
                "{point:?} was accepted",
            );
        }
    }

    #[test]
    fn agrees_on_a_secret_with_an_honest_peer() {
        let ours = x25519().start().unwrap();
        let theirs = x25519().start().unwrap();
        let our_key = ours.pub_key().to_vec();
        let secret = ours.complete(theirs.pub_key()).unwrap();
        let answered = theirs.complete(&our_key).unwrap();
        assert_eq!(secret.secret_bytes(), answered.secret_bytes());
    }
}
