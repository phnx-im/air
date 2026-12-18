// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! HPKE base mode with `MLKEM1024-P384` (KEM `0x0051`, draft-ietf-hpke-pq),
//! HKDF-SHA384 and AES-256-GCM through hpke-rs's libcrux backend.

use hpke_rs::{
    Hpke, HpkeError, HpkePrivateKey, HpkePublicKey, Mode,
    hpke_types::{AeadAlgorithm, KdfAlgorithm, KemAlgorithm},
    libcrux::HpkeLibcrux,
};
use mls_assist::openmls_traits::types::HpkeCiphertext;

use crate::crypto::secrets::SecretBytes;

const KEM: KemAlgorithm = KemAlgorithm::MlKem1024P384;
const KDF: KdfAlgorithm = KdfAlgorithm::HkdfSha384;
const AEAD: AeadAlgorithm = AeadAlgorithm::Aes256Gcm;

/// Seals `plaintext` to `public_key`.
///
/// Fails if the system RNG can't seed hpke-rs's PRNG, or if `public_key` isn't
/// a valid `MLKEM1024-P384` public key.
pub(super) fn seal(
    public_key: &[u8],
    info: &[u8],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<HpkeCiphertext, HpkeError> {
    let public_key = HpkePublicKey::new(public_key.to_vec());
    let (kem_output, ciphertext) =
        hpke()?.seal(&public_key, info, aad, plaintext, None, None, None)?;
    Ok(HpkeCiphertext {
        kem_output: kem_output.into(),
        ciphertext: ciphertext.into(),
    })
}

/// Opens `ciphertext` with `private_key`.
///
/// Fails if the system RNG can't seed hpke-rs's PRNG, or if `ciphertext`
/// wasn't sealed to `private_key`'s public key with `info` and `aad`.
pub(super) fn open(
    private_key: &[u8],
    info: &[u8],
    aad: &[u8],
    ciphertext: &HpkeCiphertext,
) -> Result<Vec<u8>, HpkeError> {
    let private_key = HpkePrivateKey::new(private_key.to_vec());
    hpke()?.open(
        ciphertext.kem_output.as_slice(),
        &private_key,
        info,
        aad,
        ciphertext.ciphertext.as_slice(),
        None,
        None,
        None,
    )
}

/// Derives a private and public key from `seed` with HPKE's `DeriveKeyPair`.
///
/// Fails if the system RNG can't seed hpke-rs's PRNG, or if the derivation
/// fails.
pub(super) fn derive_key_pair(seed: &[u8]) -> Result<(SecretBytes, Vec<u8>), HpkeError> {
    let (private_key, public_key) = hpke()?.derive_key_pair(seed)?.into_keys();
    Ok((
        private_key.as_slice().to_vec().into(),
        public_key.as_slice().to_vec(),
    ))
}

/// hpke-rs needs a PRNG for every operation, even those that don't use
/// randomness, and seeds it from the system RNG.
fn hpke() -> Result<Hpke<HpkeLibcrux>, HpkeError> {
    Hpke::try_new(Mode::Base, KEM, KDF, AEAD)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_to_wrong_length_key_fails() {
        let (_, public_key) = derive_key_pair(&[1; 32]).unwrap();

        let result = seal(&public_key[1..], &[], &[], b"plaintext");

        assert!(result.is_err());
    }
}
