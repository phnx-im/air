// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::fmt::{self, Write};

use aircommon::{
    crypto::{
        self,
        aead::{self, AeadCiphertext},
        hpke::HPKE_PUBLIC_KEY_SIZE,
        indexed_aead,
        kdf::KDF_KEY_SIZE,
        secrets::Secret,
        signatures::signable,
    },
    identifiers, time,
};
use chrono::DateTime;
use semver::BuildMetadata;

use crate::{
    client::component,
    common::v1::{ExpirationData, Version},
    convert::{ConvertError, Required, bytes_proto},
    validation::{InvalidFieldLength, MissingFieldExt},
};

use super::v1::{
    AirFeatures, Ciphertext, Fqdn, GroupId, HpkeCiphertext, IndexedCiphertext, QualifiedGroupId,
    RatchetEncryptionKey, RatchetSecret, Signature, Timestamp, Uuid,
};

bytes_proto!(
    RatchetEncryptionKey =
        crypto::RatchetEncryptionKey("ratchet encryption key", HPKE_PUBLIC_KEY_SIZE),
);

impl From<uuid::Uuid> for Uuid {
    fn from(value: uuid::Uuid) -> Self {
        let (hi, lo) = value.as_u64_pair();
        Self {
            hi: hi.to_le(),
            lo: lo.to_le(),
        }
    }
}

impl From<Uuid> for uuid::Uuid {
    fn from(value: Uuid) -> Self {
        let (hi, lo) = (u64::from_le(value.hi), u64::from_le(value.lo));
        uuid::Uuid::from_u64_pair(hi, lo)
    }
}

impl TryFrom<&Fqdn> for identifiers::Fqdn {
    type Error = identifiers::FqdnError;

    fn try_from(proto: &Fqdn) -> Result<Self, Self::Error> {
        proto.value.parse()
    }
}

impl From<identifiers::Fqdn> for Fqdn {
    fn from(value: identifiers::Fqdn) -> Self {
        Fqdn {
            value: value.into(),
        }
    }
}

impl TryFrom<&QualifiedGroupId> for identifiers::QualifiedGroupId {
    type Error = ConvertError;

    fn try_from(proto: &QualifiedGroupId) -> Result<Self, Self::Error> {
        Ok(Self::new(
            proto.group_uuid.required("group_uuid")?,
            proto.domain.as_ref().required("domain")?,
        ))
    }
}

impl From<&identifiers::QualifiedGroupId> for QualifiedGroupId {
    fn from(value: &identifiers::QualifiedGroupId) -> Self {
        Self {
            group_uuid: Some(value.group_uuid().into()),
            domain: Some(value.owning_domain().clone().into()),
        }
    }
}

impl From<&GroupId> for openmls::group::GroupId {
    fn from(proto: &GroupId) -> Self {
        Self::from_slice(&proto.value)
    }
}

impl From<&openmls::group::GroupId> for GroupId {
    fn from(value: &openmls::group::GroupId) -> Self {
        Self {
            value: value.to_vec(),
        }
    }
}

impl<CT> From<aead::Ciphertext<CT>> for Ciphertext {
    fn from(value: aead::Ciphertext<CT>) -> Self {
        AeadCiphertext::from(value).into()
    }
}

impl<CT> TryFrom<Ciphertext> for aead::Ciphertext<CT> {
    type Error = ConvertError;

    fn try_from(proto: Ciphertext) -> Result<Self, Self::Error> {
        Ok(aead::AeadCiphertext::try_from(proto)?.into())
    }
}

impl TryFrom<Ciphertext> for aead::AeadCiphertext {
    type Error = ConvertError;

    fn try_from(proto: Ciphertext) -> Result<Self, Self::Error> {
        let nonce = InvalidFieldLength::array("ciphertext nonce", &proto.nonce)?;
        Ok(aead::AeadCiphertext::new(proto.ciphertext, nonce))
    }
}

impl From<aead::AeadCiphertext> for Ciphertext {
    fn from(value: aead::AeadCiphertext) -> Self {
        let (ciphertext, nonce) = value.into_parts();
        Self {
            ciphertext,
            nonce: nonce.to_vec(),
        }
    }
}

impl<KT: indexed_aead::keys::RawIndex, CT> TryFrom<IndexedCiphertext>
    for indexed_aead::ciphertexts::IndexedCiphertext<KT, CT>
{
    type Error = ConvertError;

    fn try_from(proto: IndexedCiphertext) -> Result<Self, Self::Error> {
        let ciphertext = proto
            .ciphertext
            .ok_or_missing_field("ciphertext")?
            .try_into()?;
        let secret = InvalidFieldLength::array("key index", &proto.key_index)?;
        let key_index = indexed_aead::keys::Index::<KT>::from_bytes(secret);
        Ok(Self::from_parts(key_index, ciphertext))
    }
}

impl<KT: indexed_aead::keys::RawIndex, CT>
    From<indexed_aead::ciphertexts::IndexedCiphertext<KT, CT>> for IndexedCiphertext
{
    fn from(value: indexed_aead::ciphertexts::IndexedCiphertext<KT, CT>) -> Self {
        let (key_index, ciphertext) = value.into_parts();
        Self {
            key_index: key_index.into_bytes().to_vec(),
            ciphertext: Some(ciphertext.into()),
        }
    }
}

impl From<time::TimeStamp> for Timestamp {
    fn from(value: time::TimeStamp) -> Self {
        let seconds = value.as_ref().timestamp();
        let nanos = value
            .as_ref()
            .timestamp_subsec_nanos()
            .try_into()
            .unwrap_or_default();
        Self { seconds, nanos }
    }
}

impl From<Timestamp> for time::TimeStamp {
    fn from(value: Timestamp) -> Self {
        DateTime::from_timestamp(value.seconds, value.nanos.try_into().unwrap_or_default())
            .unwrap_or_default()
            .into()
    }
}

impl<KT> From<signable::Signature<KT>> for Signature {
    fn from(value: signable::Signature<KT>) -> Self {
        Self {
            value: value.into_bytes(),
        }
    }
}

impl<KT> From<Signature> for signable::Signature<KT> {
    fn from(proto: Signature) -> Self {
        Self::from_bytes(proto.value)
    }
}

impl TryFrom<RatchetSecret> for crypto::kdf::keys::RatchetSecret {
    type Error = InvalidFieldLength;

    fn try_from(proto: RatchetSecret) -> Result<Self, Self::Error> {
        let secret: [u8; KDF_KEY_SIZE] = InvalidFieldLength::array("ratchet secret", &proto.bytes)?;
        Ok(Self::from(Secret::from(secret)))
    }
}

impl From<crypto::kdf::keys::RatchetSecret> for RatchetSecret {
    fn from(value: crypto::kdf::keys::RatchetSecret) -> Self {
        Self {
            bytes: value.as_ref().secret().to_vec(),
        }
    }
}

impl From<openmls::prelude::HpkeCiphertext> for HpkeCiphertext {
    fn from(value: openmls::prelude::HpkeCiphertext) -> Self {
        Self {
            kem_output: value.kem_output.into(),
            ciphertext: value.ciphertext.into(),
        }
    }
}

impl From<HpkeCiphertext> for openmls::prelude::HpkeCiphertext {
    fn from(proto: HpkeCiphertext) -> Self {
        Self {
            kem_output: proto.kem_output.into(),
            ciphertext: proto.ciphertext.into(),
        }
    }
}

impl TryFrom<ExpirationData> for time::ExpirationData {
    type Error = ConvertError;

    fn try_from(value: ExpirationData) -> Result<Self, Self::Error> {
        Ok(Self::from_parts(
            value.not_before.required("not_before")?,
            value.not_after.required("not_after")?,
        ))
    }
}

impl From<time::ExpirationData> for ExpirationData {
    fn from(value: time::ExpirationData) -> Self {
        Self {
            not_before: Some(value.not_before().into()),
            not_after: Some(value.not_after().into()),
        }
    }
}

/// Formats as semver: `{major}.{minor}.{patch}[-{pre}][+[{build_number}.]{commit_hash}]`.
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if !self.pre.is_empty() {
            write!(f, "-{}", self.pre)?;
        }
        let mut build = String::new();
        write_build(self, &mut build)?;
        if !build.is_empty() {
            write!(f, "+{build}")?;
        }
        Ok(())
    }
}

/// Note: Conversion is lossy, i.e. the build metadata is omitted.
impl From<semver::Version> for Version {
    fn from(value: semver::Version) -> Self {
        Self {
            major: value.major,
            minor: value.minor,
            patch: value.patch,
            pre: value.pre.as_str().to_owned(),
            build_number: Default::default(),
            commit_hash: Default::default(),
        }
    }
}

impl TryFrom<Version> for semver::Version {
    type Error = semver::Error;

    fn try_from(value: Version) -> Result<Self, Self::Error> {
        let mut version = semver::Version::new(value.major, value.minor, value.patch);
        if !value.pre.is_empty() {
            version.pre = semver::Prerelease::new(&value.pre)?;
        }

        let mut build = String::new();
        if write_build(&value, &mut build).is_ok() {
            version.build = BuildMetadata::new(&build)?;
        }

        Ok(version)
    }
}

fn write_build(value: &Version, buf: &mut String) -> fmt::Result {
    if value.build_number > 0 {
        write!(buf, "{}", value.build_number)?;
    }
    if !value.commit_hash.is_empty() {
        if !buf.is_empty() {
            buf.push('.');
        }
        for byte in value.commit_hash.iter() {
            write!(buf, "{:02x}", byte)?;
        }
    }
    Ok(())
}

impl From<component::AirFeatures> for AirFeatures {
    fn from(
        component::AirFeatures {
            encrypted_group_profiles,
            empty_connection_group_attributes,
            pq_groups,
            apq_connection_groups,
        }: component::AirFeatures,
    ) -> Self {
        Self {
            encrypted_group_profiles,
            empty_connection_group_attributes,
            pq_groups,
            apq_connection_groups,
        }
    }
}

impl From<AirFeatures> for component::AirFeatures {
    fn from(
        AirFeatures {
            encrypted_group_profiles,
            empty_connection_group_attributes,
            pq_groups,
            apq_connection_groups,
        }: AirFeatures,
    ) -> Self {
        Self {
            encrypted_group_profiles,
            empty_connection_group_attributes,
            pq_groups,
            apq_connection_groups,
        }
    }
}

#[cfg(test)]
mod test {
    use uuid::uuid;

    use super::*;

    #[test]
    fn ratchet_encryption_key_requires_exact_size() {
        let convert =
            |bytes| crypto::RatchetEncryptionKey::try_from(RatchetEncryptionKey { bytes });
        assert!(convert(vec![1; HPKE_PUBLIC_KEY_SIZE]).is_ok());
        assert!(convert(vec![1; HPKE_PUBLIC_KEY_SIZE - 1]).is_err());
        assert!(convert(vec![1; HPKE_PUBLIC_KEY_SIZE + 1]).is_err());
        assert!(convert(Vec::new()).is_err());

        let generated = crypto::RatchetDecryptionKey::generate()
            .unwrap()
            .encryption_key()
            .clone();
        assert!(convert(generated.into_bytes()).is_ok());
    }

    #[test]
    fn uuid_conversion() {
        let uuid = uuid!("a1a2a3a4-b1b2-c1c2-d1d2-d3d4d5d6d7d8");
        let proto_uuid = Uuid::from(uuid);
        assert_eq!(uuid, uuid::Uuid::from(proto_uuid));
        assert_eq!(proto_uuid, Uuid::from(uuid));
    }

    #[test]
    fn version_conversion() {
        let version: semver::Version = "1.2.3-alpha.1+12345678".parse().unwrap();
        let mut proto_version = Version::from(version.clone());
        assert_eq!(proto_version.major, version.major);
        assert_eq!(proto_version.minor, version.minor);
        assert_eq!(proto_version.patch, version.patch);
        assert_eq!(proto_version.pre, version.pre.as_str());
        assert_eq!(proto_version.build_number, 0);
        assert!(proto_version.commit_hash.is_empty());

        proto_version.build_number = 100;
        proto_version.commit_hash = vec![0xa1, 0xb1, 0xc1, 0xd1];
        let version = semver::Version::try_from(proto_version)
            .unwrap()
            .to_string();
        assert_eq!(version, "1.2.3-alpha.1+100.a1b1c1d1");
    }

    #[test]
    fn convert_version_empty_build() {
        let version = Version {
            major: 1,
            minor: 2,
            patch: 3,
            pre: Default::default(),
            build_number: 0,
            commit_hash: Default::default(),
        };
        let version = semver::Version::try_from(version).unwrap().to_string();
        assert_eq!(version, "1.2.3");
    }

    #[test]
    fn version_display() {
        let version = Version {
            major: 0,
            minor: 21,
            patch: 0,
            pre: Default::default(),
            build_number: 1355,
            commit_hash: vec![0x35, 0xb8, 0x7b, 0xee],
        };
        assert_eq!(version.to_string(), "0.21.0+1355.35b87bee");

        let version = Version {
            build_number: 0,
            ..version
        };
        assert_eq!(version.to_string(), "0.21.0+35b87bee");

        let version = Version {
            pre: "dev".to_owned(),
            ..version
        };
        assert_eq!(version.to_string(), "0.21.0-dev+35b87bee");

        let version = Version {
            commit_hash: Default::default(),
            ..version
        };
        assert_eq!(version.to_string(), "0.21.0-dev");

        // Display output is valid semver
        let version = Version {
            pre: "dev".to_owned(),
            build_number: 1355,
            commit_hash: vec![0x35, 0xb8, 0x7b, 0xee],
            ..version
        };
        semver::Version::parse(&version.to_string()).unwrap();
    }
}
