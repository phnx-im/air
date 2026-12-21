// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{num::TryFromIntError, time::Duration};

use airapiclient::{
    ApiClientInitError, ClassifyRequestError, RequestErrorKind,
    ds_api::{DsAttachmentTarget, DsRequestError},
};
use aircommon::{
    DEFAULT_MAX_ATTACHMENT_SIZE,
    crypto::{
        aead::{AeadCiphertext, AeadDecryptable, keys::AttachmentEarKey},
        errors::DecryptionError,
    },
    identifiers::RemoteAttachmentId,
    utils::FibonacciBackoff,
};
use airprotos::delivery_service::v1::StorageObjectType;
use mimi_content::content_container::{EncryptionAlgorithm, HashAlgorithm};
use reqwest::StatusCode;
use sha2::{Digest, Sha256};
use tokio::time::sleep;
use tokio_stream::StreamExt;
use tracing::{debug, error, info, warn};
use url::Url;

use crate::{
    AttachmentId, AttachmentProgress,
    clients::{
        CoreUser,
        attachment::{
            AttachmentBytes, AttachmentRecord,
            aead::{AIR_ATTACHMENT_ENCRYPTION_ALG, AIR_ATTACHMENT_HASH_ALG, EncryptedAttachment},
            persistence::{AttachmentStatus, RemoteAttachmentRecord},
            progress::AttachmentProgressSender,
        },
    },
    groups::Group,
    groups::persistence::GroupRef,
    image_is_animated,
};

/// Upper bound of the ciphertext size over the declared plaintext size.
///
/// Covers the TLS length prefix of the plaintext and the AEAD tag.
const MAX_CIPHERTEXT_OVERHEAD: usize = 64;

/// Retries of a fetch that failed for a reason that may go away (e.g., network
/// issues).
const MAX_FETCH_RETRIES: usize = 3;

/// Longest wait before a retry that a server may ask for.
const MAX_RETRY_AFTER: Duration = Duration::from_secs(30);

#[derive(Debug, thiserror::Error)]
enum AttachmentDownloadError {
    #[error("failed to initialize API client: {0}")]
    ApiClientInit(#[from] ApiClientInitError),
    #[error("failed to get attachment download URL: {0}")]
    DsRequest(#[from] DsRequestError),
    #[error("failed to load attachment signing key: {0}")]
    Signer(#[source] anyhow::Error),
    #[error("failed to download attachment: {0}")]
    Http(#[source] reqwest::Error),
    #[error("attachment size overflow: {0}")]
    SizeOverflow(#[from] TryFromIntError),
    #[error("unsupported encryption algorithm: {0:?}")]
    UnsupportedEncryptionAlgorithm(EncryptionAlgorithm),
    #[error("invalid nonce length")]
    InvalidNonceLength,
    #[error("invalid key length")]
    InvalidKeyLength,
    #[error("unsupported hash algorithm: {0:?}")]
    UnsupportedHashAlgorithm(HashAlgorithm),
    #[error("failed to decrypt attachment: {0}")]
    Decryption(#[from] DecryptionError),
    #[error("attachment larger than declared")]
    LargerThanDeclared,
    #[error("hash mismatch")]
    HashMismatch,
    #[error("attachment not found")]
    NotFound,
}

impl From<reqwest::Error> for AttachmentDownloadError {
    fn from(error: reqwest::Error) -> Self {
        // The presigned URL grants access to the attachment and must stay out
        // of the logs
        Self::Http(error.without_url())
    }
}

impl AttachmentDownloadError {
    /// The least time to wait before a retry, `None` if a retry cannot help.
    fn retry_after(&self) -> Option<Duration> {
        match self {
            Self::DsRequest(error) => match error.kind() {
                RequestErrorKind::RateLimited { retry_after } => {
                    Some(retry_after.unwrap_or_default())
                }
                RequestErrorKind::Network | RequestErrorKind::ServerError => Some(Duration::ZERO),
                RequestErrorKind::NotFound
                | RequestErrorKind::GroupClosed
                | RequestErrorKind::Rejected => None,
            },
            Self::Http(error) => match error.status() {
                Some(status) => (status.is_server_error()
                    || status == StatusCode::REQUEST_TIMEOUT
                    || status == StatusCode::TOO_MANY_REQUESTS)
                    .then_some(Duration::ZERO),
                None if error.is_builder() || error.is_redirect() => None,
                // Connecting, sending or reading the body failed
                None => Some(Duration::ZERO),
            },
            Self::ApiClientInit(_)
            | Self::Signer(_)
            | Self::SizeOverflow(_)
            | Self::UnsupportedEncryptionAlgorithm(_)
            | Self::InvalidNonceLength
            | Self::InvalidKeyLength
            | Self::UnsupportedHashAlgorithm(_)
            | Self::Decryption(_)
            | Self::LargerThanDeclared
            | Self::HashMismatch
            | Self::NotFound => None,
        }
    }
}

/// Runs `fetch` until it succeeds, fails for good or runs out of retries.
async fn retry_fetch<T, F>(
    remote_attachment_id: RemoteAttachmentId,
    mut fetch: impl FnMut() -> F,
) -> Result<T, AttachmentDownloadError>
where
    F: Future<Output = Result<T, AttachmentDownloadError>>,
{
    let mut backoff = FibonacciBackoff::new();
    for retry in 1..=MAX_FETCH_RETRIES {
        let error = match fetch().await {
            Ok(value) => return Ok(value),
            Err(error) => error,
        };
        let Some(retry_after) = error
            .retry_after()
            .filter(|retry_after| *retry_after <= MAX_RETRY_AFTER)
        else {
            return Err(error);
        };
        let delay = backoff.next_backoff().max(retry_after);
        warn!(
            ?remote_attachment_id,
            %error,
            ?delay,
            retry,
            "attachment fetch failed, retrying"
        );
        sleep(delay).await;
    }
    fetch().await
}

impl CoreUser {
    pub fn download_attachment(
        &self,
        attachment_id: AttachmentId,
    ) -> (
        AttachmentProgress,
        impl Future<Output = anyhow::Result<()>> + use<>,
    ) {
        let (progress_tx, progress) = AttachmentProgress::new();
        let fut = self
            .clone()
            .download_attachment_impl(attachment_id, progress_tx);
        (progress, fut)
    }

    async fn download_attachment_impl(
        self,
        attachment_id: AttachmentId,
        mut progress_tx: AttachmentProgressSender,
    ) -> anyhow::Result<()> {
        info!(?attachment_id, "downloading attachment");

        // Load the remote attachment record and update the status to `Downloading`.
        let Some((remote_record, group)) = self
            .db()
            .with_write_transaction(async |txn| -> anyhow::Result<_> {
                let Some((remote_record, chat_id)) =
                    RemoteAttachmentRecord::load_for_download(&mut *txn, attachment_id).await?
                else {
                    debug!(
                        ?attachment_id,
                        "Skipping downloading non-pending attachment"
                    );
                    return Ok(None);
                };
                let bytes_total = remote_record.size.try_into()?;
                progress_tx.report(bytes_total, 0);

                let Some(group) = Group::load_ref_with_chat_id(&mut *txn, chat_id).await? else {
                    error!(?chat_id, "Group not found");
                    return Ok(None);
                };

                AttachmentRecord::update_status(txn, attachment_id, AttachmentStatus::Downloading)
                    .await?;

                Ok(Some((remote_record, group)))
            })
            .await?
        else {
            return Ok(());
        };

        match self
            .download_and_decrypt_attachment(remote_record, &group, &progress_tx)
            .await
        {
            Ok(content) => {
                // Store the attachment and mark it as downloaded
                let bytes = content.bytes.as_slice();
                let is_animated = image_is_animated(bytes);
                self.db()
                    .with_write_transaction(async |txn| -> anyhow::Result<()> {
                        AttachmentRecord::set_content(txn, attachment_id, bytes, is_animated)
                            .await?;
                        Ok(())
                    })
                    .await?;

                progress_tx.completed();

                Ok(())
            }
            Err(error @ AttachmentDownloadError::NotFound) => {
                error!(?attachment_id, "attachment not found (expired?)");

                AttachmentRecord::update_status(
                    self.db().write().await?,
                    attachment_id,
                    AttachmentStatus::NotFound,
                )
                .await
                .inspect_err(|e| error!(?attachment_id, %e, "failed to mark download as failed"))
                .ok();

                progress_tx.not_found();

                Err(error.into())
            }
            Err(error) => {
                error!(
                    ?attachment_id,
                    %error,
                    "attachment download error, marking as failed"
                );

                // If this fails, the status stays in Downloading, so we can retry
                AttachmentRecord::update_status(
                    self.db().write().await?,
                    attachment_id,
                    AttachmentStatus::DownloadFailed,
                )
                .await
                .inspect_err(|e| error!(?attachment_id, %e, "failed to mark download as failed"))
                .ok();

                Err(error.into())
            }
        }
    }

    pub(crate) async fn get_attachment_url(
        &self,
        object_type: StorageObjectType,
        target: DsAttachmentTarget<'_>,
        remote_attachment_id: RemoteAttachmentId,
    ) -> anyhow::Result<Url> {
        let api_client = self.api_clients().default_client()?;
        let signer = self.attachment_signer(&target).await?;
        let signer = signer.as_ref();
        let download_url = api_client
            .ds_get_attachment_url(object_type, &signer, target, remote_attachment_id)
            .await?
            .parse()?;
        Ok(download_url)
    }

    async fn download_and_decrypt_attachment(
        &self,
        RemoteAttachmentRecord {
            aad: _,
            remote_attachment_id,
            enc_alg,
            enc_key,
            hash,
            hash_alg,
            nonce,
            size,
        }: RemoteAttachmentRecord,
        group: &GroupRef,
        progress_tx: &AttachmentProgressSender,
    ) -> Result<AttachmentBytes, AttachmentDownloadError> {
        // Check encryption parameters
        debug!(?remote_attachment_id, "Checking encryption parameters");
        if enc_alg != AIR_ATTACHMENT_ENCRYPTION_ALG
            // Older clients (<= v0.9.0) specified Aes256Gcm12 as encryption algorithm, however
            // they were actually using Aes256Gcm. To be forward compatible, we also accept the the
            // correctly specified algorithm.
            && enc_alg != EncryptionAlgorithm::Aes256Gcm
        {
            return Err(AttachmentDownloadError::UnsupportedEncryptionAlgorithm(
                enc_alg,
            ));
        }

        let nonce: [u8; 12] = nonce
            .try_into()
            .map_err(|_| AttachmentDownloadError::InvalidNonceLength)?;

        let key = AttachmentEarKey::from_bytes(
            enc_key
                .try_into()
                .map_err(|_| AttachmentDownloadError::InvalidKeyLength)?,
        );
        if hash_alg != AIR_ATTACHMENT_HASH_ALG {
            return Err(AttachmentDownloadError::UnsupportedHashAlgorithm(hash_alg));
        }

        let bytes = retry_fetch(remote_attachment_id, move || {
            self.fetch_ciphertext(remote_attachment_id, size, group, progress_tx)
        })
        .await?;

        // Decrypt the attachment
        debug!(?remote_attachment_id, "Decrypting attachment");

        let ciphertext = EncryptedAttachment::from(AeadCiphertext::new(bytes, nonce));
        let content: AttachmentBytes = AttachmentBytes::decrypt(&key, &ciphertext)?;

        // Verify hash
        debug!(?remote_attachment_id, "Verifying hash");
        let recalculated_content_hash = Sha256::digest(&content.bytes);
        if recalculated_content_hash.as_slice() != hash {
            return Err(AttachmentDownloadError::HashMismatch);
        }

        Ok(content)
    }

    /// Fetches the encrypted content of an attachment of `size` bytes.
    async fn fetch_ciphertext(
        &self,
        remote_attachment_id: RemoteAttachmentId,
        size: u64,
        group: &GroupRef,
        progress_tx: &AttachmentProgressSender,
    ) -> Result<Vec<u8>, AttachmentDownloadError> {
        let bytes_total: usize = size.try_into()?;
        // A retry starts over
        progress_tx.report(bytes_total, 0);

        // Get the download URL from DS
        let api_client = self.api_clients().default_client()?;
        let target = group.attachment_target();
        let signer = self
            .attachment_signer(&target)
            .await
            .map_err(AttachmentDownloadError::Signer)?;
        let signer = signer.as_ref();
        let download_url = api_client
            .ds_get_attachment_url(
                StorageObjectType::Attachment,
                &signer,
                target,
                remote_attachment_id,
            )
            .await?;
        debug!(?remote_attachment_id, "Got download URL from DS");

        // Download the attachment
        debug!(?remote_attachment_id, "Downloading attachment");
        let http_response = self
            .http_client()
            .get(download_url)
            .send()
            .await?
            .error_for_status();

        let mut bytes_stream = match http_response {
            Ok(response) => response.bytes_stream(),
            Err(error) => match error.status() {
                Some(status) if status == StatusCode::NOT_FOUND => {
                    return Err(AttachmentDownloadError::NotFound);
                }
                _ => return Err(error.into()),
            },
        };

        // We read ciphertext, `size` is the declared plaintext size
        let max_len = bytes_total.saturating_add(MAX_CIPHERTEXT_OVERHEAD);
        // `size` is declared by the sender, so don't trust it for preallocation.
        let capacity = size.min(DEFAULT_MAX_ATTACHMENT_SIZE).try_into()?;
        let mut bytes = Vec::with_capacity(capacity);
        while let Some(chunk) = bytes_stream.next().await.transpose()? {
            if max_len < bytes.len() + chunk.len() {
                return Err(AttachmentDownloadError::LargerThanDeclared);
            }
            bytes.extend_from_slice(&chunk);
            progress_tx.report(bytes_total, bytes.len());
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use std::{assert_matches, io};

    use reqwest::ResponseBuilderExt;
    use tokio::{net::TcpListener, time::Instant};
    use tonic::{Status, metadata::MetadataValue};

    use super::*;

    /// The query of a presigned storage URL that grants access.
    const SIGNATURE: &str = "X-Amz-Signature=secret";

    /// The error of a DS request whose connection was reset.
    fn connection_reset() -> AttachmentDownloadError {
        #[derive(Debug, thiserror::Error)]
        #[error("transport error")]
        struct Transport(#[source] io::Error);

        let transport = Transport(io::Error::from(io::ErrorKind::ConnectionReset));
        DsRequestError::Tonic(Status::from_error(Box::new(transport))).into()
    }

    fn rejected() -> AttachmentDownloadError {
        DsRequestError::Tonic(Status::permission_denied("not a member")).into()
    }

    fn rate_limited(retry_after: &'static str) -> AttachmentDownloadError {
        let mut status = Status::resource_exhausted("slow down");
        status
            .metadata_mut()
            .insert("retry-after", MetadataValue::from_static(retry_after));
        DsRequestError::Tonic(status).into()
    }

    fn http_status(status: u16) -> AttachmentDownloadError {
        let url = format!("https://storage.test/attachment?{SIGNATURE}");
        let response = http::Response::builder()
            .status(status)
            .url(url.parse().unwrap())
            .body("")
            .unwrap();
        reqwest::Response::from(response)
            .error_for_status()
            .unwrap_err()
            .into()
    }

    /// The error of a storage server that drops the connection.
    async fn dropped_storage_connection() -> AttachmentDownloadError {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            drop(socket);
        });

        aircommon::tls::install_crypto_provider();
        reqwest::get(format!("http://{address}/attachment?{SIGNATURE}"))
            .await
            .expect_err("no response")
            .into()
    }

    fn remote_attachment_id() -> RemoteAttachmentId {
        RemoteAttachmentId::new(uuid::Uuid::new_v4())
    }

    #[tokio::test(start_paused = true)]
    async fn reset_connection_is_retried() {
        let mut attempts = 0;
        let fetched = retry_fetch(remote_attachment_id(), || {
            attempts += 1;
            let result = if attempts < 3 {
                Err(connection_reset())
            } else {
                Ok(attempts)
            };
            async { result }
        })
        .await
        .unwrap();
        assert_eq!(fetched, 3);
    }

    #[tokio::test(start_paused = true)]
    async fn refused_request_is_not_retried() {
        let mut attempts = 0;
        let error = retry_fetch(remote_attachment_id(), || {
            attempts += 1;
            async { Err::<(), _>(rejected()) }
        })
        .await
        .unwrap_err();
        assert_eq!(attempts, 1);
        assert_matches!(error, AttachmentDownloadError::DsRequest(_));
    }

    #[tokio::test(start_paused = true)]
    async fn retries_run_out() {
        let start = Instant::now();
        let mut attempts = 0;
        retry_fetch(remote_attachment_id(), || {
            attempts += 1;
            async { Err::<(), _>(connection_reset()) }
        })
        .await
        .unwrap_err();
        assert_eq!(attempts, MAX_FETCH_RETRIES + 1);
        // Fibonacci backoff of 1, 2 and 3 seconds
        assert_eq!(start.elapsed(), Duration::from_secs(6));
    }

    #[tokio::test(start_paused = true)]
    async fn rate_limit_waits_as_long_as_asked() {
        let mut error = Some(rate_limited("10"));

        let start = Instant::now();
        retry_fetch(remote_attachment_id(), || {
            let result = match error.take() {
                Some(error) => Err(error),
                None => Ok(()),
            };
            async { result }
        })
        .await
        .unwrap();
        assert_eq!(start.elapsed(), Duration::from_secs(10));
    }

    #[tokio::test(start_paused = true)]
    async fn long_rate_limit_fails_at_once() {
        let start = Instant::now();
        let mut attempts = 0;
        let error = retry_fetch(remote_attachment_id(), || {
            attempts += 1;
            async { Err::<(), _>(rate_limited("3600")) }
        })
        .await
        .unwrap_err();
        assert_eq!(attempts, 1);
        assert_eq!(start.elapsed(), Duration::ZERO);
        assert_matches!(error, AttachmentDownloadError::DsRequest(_));
    }

    #[test]
    fn storage_errors_are_retried_when_they_may_pass() {
        assert_eq!(http_status(503).retry_after(), Some(Duration::ZERO));
        assert_eq!(http_status(429).retry_after(), Some(Duration::ZERO));
        assert_eq!(http_status(403).retry_after(), None);
    }

    #[tokio::test]
    async fn dropped_storage_connection_is_retried() {
        let error = dropped_storage_connection().await;
        assert_eq!(error.retry_after(), Some(Duration::ZERO));
    }

    #[tokio::test]
    async fn storage_errors_hide_the_presigned_url() {
        for error in [dropped_storage_connection().await, http_status(503)] {
            assert!(!error.to_string().contains(SIGNATURE), "{error}");
            assert!(!format!("{error:?}").contains(SIGNATURE), "{error:?}");
        }
    }

    #[tokio::test]
    async fn invalid_storage_url_is_not_retried() {
        aircommon::tls::install_crypto_provider();
        let error: AttachmentDownloadError = reqwest::get("http://")
            .await
            .expect_err("no request")
            .into();
        assert_eq!(error.retry_after(), None);
    }
}
