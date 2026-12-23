// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::convert::Infallible;

use aircommon::identifiers;
use tls_codec::{DeserializeBytes, Serialize};
use tonic::Status;

use crate::validation::{InvalidFieldLength, MissingFieldError, MissingFieldExt};

/// A protobuf message whose content is a single TLS-encoded value.
///
/// The domain types differ when received data must be verified before use.
pub trait TlsProto: Sized {
    /// The domain type that is sent.
    type DomainOut: Serialize;
    /// The domain type that is received.
    type DomainIn: DeserializeBytes;

    fn from_tls(tls: Vec<u8>) -> Self;

    fn tls(&self) -> &[u8];

    fn encode_tls(value: &Self::DomainOut) -> Result<Self, tls_codec::Error> {
        Ok(Self::from_tls(value.tls_serialize_detached()?))
    }

    fn decode_tls(&self) -> Result<Self::DomainIn, tls_codec::Error> {
        Self::DomainIn::tls_deserialize_exact_bytes(self.tls())
    }
}

/// Implements [`TlsProto`] for messages with a single `tls` field.
///
/// Each entry has the form `Message = (DomainOut, DomainIn)`.
macro_rules! tls_proto {
    ($($proto:ident = ($out:ty, $in:ty)),* $(,)?) => {$(
        impl $crate::convert::TlsProto for $proto {
            type DomainOut = $out;
            type DomainIn = $in;

            fn from_tls(tls: Vec<u8>) -> Self {
                Self { tls }
            }

            fn tls(&self) -> &[u8] {
                &self.tls
            }
        }
    )*};
}
pub(crate) use tls_proto;

/// Implements the conversions for messages with a single `bytes` field.
///
/// Each entry has the form `Message = DomainType("field name", LENGTH)`. Received
/// bytes of any other length are rejected.
macro_rules! bytes_proto {
    ($($proto:ident = $($domain:ident)::+($field:literal, $len:expr)),* $(,)?) => {$(
        impl From<$($domain)::+> for $proto {
            fn from(value: $($domain)::+) -> Self {
                Self {
                    bytes: value.into_bytes(),
                }
            }
        }

        impl TryFrom<$proto> for $($domain)::+ {
            type Error = $crate::validation::InvalidFieldLength;

            fn try_from(proto: $proto) -> Result<Self, Self::Error> {
                $crate::validation::InvalidFieldLength::check($field, &proto.bytes, $len)?;
                Ok(Self::from_bytes(proto.bytes))
            }
        }
    )*};
}
pub(crate) use bytes_proto;

/// Converts a required message field into its domain type.
pub trait Required<P> {
    fn required<T>(self, field: &'static str) -> Result<T, ConvertError>
    where
        T: TryFrom<P>,
        ConvertError: From<T::Error>;
}

impl<P> Required<P> for Option<P> {
    fn required<T>(self, field: &'static str) -> Result<T, ConvertError>
    where
        T: TryFrom<P>,
        ConvertError: From<T::Error>,
    {
        Ok(T::try_from(self.ok_or_missing_field(field)?)?)
    }
}

/// A received message could not be converted.
#[derive(Debug, thiserror::Error)]
pub enum ConvertError {
    #[error(transparent)]
    MissingField(#[from] MissingFieldError),
    #[error(transparent)]
    InvalidLength(#[from] InvalidFieldLength),
    #[error("{field} too long: at most {max} bytes, got {actual}")]
    TooLong {
        field: &'static str,
        max: usize,
        actual: usize,
    },
    #[error(transparent)]
    Fqdn(#[from] identifiers::FqdnError),
    #[error("unsupported protocol version: {0}")]
    UnsupportedVersion(u32),
    #[error("unsupported signature scheme")]
    UnsupportedSignatureScheme,
    #[error("invalid welcome message")]
    InvalidWelcome,
    // Not `#[from]`, because failing to serialize is not the sender's fault.
    #[error("invalid TLS encoding: {0}")]
    InvalidTls(tls_codec::Error),
    #[error(transparent)]
    InvalidProtobuf(#[from] prost::DecodeError),
}

/// Lets [`Required`] accept infallible conversions.
impl From<Infallible> for ConvertError {
    fn from(error: Infallible) -> Self {
        match error {}
    }
}

impl From<ConvertError> for Status {
    fn from(error: ConvertError) -> Self {
        Status::invalid_argument(error.to_string())
    }
}
