// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Common data model used in the server and client.

#![warn(clippy::large_futures)]

use std::fmt::Display;

pub use mls_assist::openmls_rust_crypto::RustCrypto;
pub use mls_assist::openmls_traits::crypto::OpenMlsCrypto;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tls_codec::{
    DeserializeBytes as TlsDeserializeBytesTrait, Serialize as TlsSerializeTrait, Size,
    TlsDeserializeBytes, TlsSerialize, TlsSize,
};

pub mod codec;
pub mod credentials;
pub mod crypto;
pub mod endpoint_paths;
pub mod identifiers;
pub mod limits;
pub mod messages;
pub mod mls_group_config;
pub mod padme;
pub mod pow;
pub mod registration;
pub mod time;
pub mod tls;
pub mod utils;
pub mod virtual_client;

pub const ACCEPTED_API_VERSIONS_HEADER: &str = "x-accepted-api-versions";

/// Maximum size of an attachment in bytes, before it is encrypted.
pub const MAX_ATTACHMENT_SIZE: u64 = 20_000_000;

/// Most bytes encryption adds to an attachment.
///
/// A TLS length prefix of up to 4 bytes and an AEAD tag of 16 bytes.
pub const MAX_ATTACHMENT_ENCRYPTION_OVERHEAD: u64 = 4 + 16;

/// Maximum size of an encrypted attachment in bytes.
///
/// The server takes this as the default for its configurable
/// `storage.max_attachment_size` and remains the authority. It fits an
/// attachment of [`MAX_ATTACHMENT_SIZE`] once encrypted.
pub const DEFAULT_MAX_ATTACHMENT_SIZE: u64 =
    MAX_ATTACHMENT_SIZE + MAX_ATTACHMENT_ENCRYPTION_OVERHEAD;

/// Unrecoverable error in this implementation.
#[derive(Debug, Clone, Error, Serialize, Deserialize)]
pub struct LibraryError;

impl LibraryError {
    pub fn missing_bound_check(_error: tls_codec::Error) -> Self {
        LibraryError {}
    }

    pub fn unexpected_crypto_error(_error: &str) -> Self {
        LibraryError {}
    }
}

impl Display for LibraryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
