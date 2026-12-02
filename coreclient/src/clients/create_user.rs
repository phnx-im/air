// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::time::Duration;

use crate::{
    DisplayName,
    clients::registration::RegistrationError,
    groups::client_auth_info::StorableUserCredential,
    key_stores::{
        MemoryUserKeyStoreBase, as_credentials::AsCredentials, indexed_keys::StorableIndexedKey,
        queue_ratchets::StorableQsQueueRatchet,
    },
    user_profiles::generate::NewUserProfile,
    utils::global_lock::GlobalLock,
};
use airapiclient::as_api::RegistrationOutcome;
use aircommon::{
    credentials::{
        AsIntermediateCredential, VerifiableUserCredential, keys::PreliminaryUserSigningKey,
    },
    crypto::{
        aead::{AeadEncryptable, keys::PushTokenEarKey},
        indexed_aead::{ciphertexts::IndexEncryptable, keys::UserProfileKey},
        kdf::keys::SiblingSecret,
        signatures::{DEFAULT_SIGNATURE_SCHEME, signable::Verifiable},
    },
    messages::{
        client_as_out::EncryptedUserProfile,
        client_qs::CreateUserRecordResponse,
        connection_package_v1::ConnectionPackageV1,
        push_token::{EncryptedPushToken, PushToken},
    },
    registration::RegistrationChallenge,
};
use tracing::debug;

use super::*;

const HTTP_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const HTTP_TCP_KEEPALIVE: Duration = Duration::from_secs(30);

/// Builds the HTTP client used for object storage transfers.
///
/// No read timeout: reqwest applies it as a deadline for the response head
/// counted from the start of the request, which would cut off large uploads.
fn build_http_client() -> reqwest::Client {
    aircommon::tls::install_crypto_provider();
    reqwest::Client::builder()
        .connect_timeout(HTTP_CONNECT_TIMEOUT)
        .tcp_keepalive(HTTP_TCP_KEEPALIVE)
        .no_gzip()
        .no_brotli()
        .build()
        .expect("failed to build HTTP client")
}

/// State before any network queries
///
// WARNING: This type is stored in sqlite as a blob. Change it only as the
// comment on `StorableUserCreationState` allows.
#[derive(Serialize, Deserialize)]
pub(crate) struct BasicUserData {
    pub(super) user_id: UserId,
    pub(super) push_token: Option<PushToken>,
}

impl BasicUserData {
    pub(super) fn user_id(&self) -> &UserId {
        &self.user_id
    }

    pub(super) async fn prepare_as_registration(
        self,
        db: &DbAccess,
        api_clients: &ApiClients,
    ) -> Result<InitialUserState> {
        // Prepare user account creation
        debug!(?self.user_id, "Creating new client");
        // Let's turn TLS off for now.
        let domain = self.user_id.domain();
        // Fetch credentials from AS
        let as_intermediate_credential =
            AsCredentials::get_intermediate_credential(db.read().await?, api_clients, domain)
                .await?;

        // We already fetch the QS encryption key here, so we don't have to do
        // it in a later step, where we otherwise don't have to perform network
        // queries and failing here means we can just start from the beginning
        // next time without incurring any costs.
        let qs_encryption_key = api_clients
            .default_client()?
            .qs_encryption_key()
            .await?
            .encryption_key;

        // Create CSR for AS to sign
        let (user_credential_csr, prelim_signing_key) =
            UserCredentialCsr::new(self.user_id.clone(), DEFAULT_SIGNATURE_SCHEME)?;

        let user_credential_payload = UserCredentialPayload::new(
            user_credential_csr,
            None,
            *as_intermediate_credential.fingerprint(),
        );

        let qs_initial_ratchet_secret = RatchetSecret::random()?;
        StorableQsQueueRatchet::initialize(db.write().await?, qs_initial_ratchet_secret.clone())
            .await?;
        let qs_queue_decryption_key = RatchetDecryptionKey::generate()?;
        let qs_client_signing_key = QsClientSigningKey::generate()?;
        let qs_user_signing_key = QsUserSigningKey::generate()?;
        let sibling_secret = SiblingSecret::random()?;

        // TODO: The following keys should be derived from a single
        // friendship key. Once that's done, remove the random constructors.
        let friendship_token = FriendshipToken::random()?;
        let wai_ear_key: WelcomeAttributionInfoEarKey = WelcomeAttributionInfoEarKey::random()?;
        let push_token_ear_key = PushTokenEarKey::random()?;

        let key_store = MemoryUserKeyStoreBase {
            signing_key: prelim_signing_key,
            qs_client_signing_key,
            qs_user_signing_key,
            qs_queue_decryption_key,
            push_token_ear_key,
            sibling_secret,
            friendship_token,
            wai_ear_key,
            qs_client_id_encryption_key: qs_encryption_key,
        };

        let encrypted_push_token = match self.push_token {
            Some(push_token) => Some(push_token.encrypt(&key_store.push_token_ear_key)?),
            None => None,
        };

        let user_profile_key = UserProfileKey::random(&self.user_id)?;

        let mut connection = db.write().await?;
        user_profile_key.store_own(&mut connection).await?;

        let encrypted_user_profile = NewUserProfile::new(
            &key_store.signing_key,
            self.user_id.clone(),
            user_profile_key.index().clone(),
            DisplayName::from_user_id(&self.user_id),
            None,
        )?
        .store(&mut connection)
        .await?
        .encrypt_with_index(&user_profile_key)?;

        let initial_user_state = InitialUserState {
            user_credential_payload: user_credential_payload.clone(),
            as_intermediate_credential,
            encrypted_push_token,
            encrypted_user_profile,
            key_store,
            qs_initial_ratchet_secret,
        };

        Ok(initial_user_state)
    }
}

// State pre-AS Registration
// WARNING: This type is stored in sqlite as a blob. Change it only as the
// comment on `StorableUserCreationState` allows.
#[derive(Serialize, Deserialize)]
pub(crate) struct InitialUserState {
    // Persisted CBOR field name; predates the rename to user credential.
    #[serde(rename = "client_credential_payload")]
    pub(super) user_credential_payload: UserCredentialPayload,
    pub(super) as_intermediate_credential: AsIntermediateCredential,
    pub(super) encrypted_push_token: Option<EncryptedPushToken>,
    pub(super) encrypted_user_profile: EncryptedUserProfile,
    pub(super) key_store: MemoryUserKeyStoreBase<PreliminaryUserSigningKey>,
    pub(super) qs_initial_ratchet_secret: RatchetSecret,
}

impl InitialUserState {
    #[expect(clippy::wrong_self_convention)]
    pub(super) async fn as_registration(
        self,
        api_clients: &ApiClients,
        challenge: Option<RegistrationChallenge>,
    ) -> Result<PostAsRegistrationState> {
        // Register the user with the backend.
        let outcome = api_clients
            .default_client()?
            .as_register_user(
                self.user_credential_payload.clone(),
                self.encrypted_user_profile.clone(),
                challenge,
            )
            .await?;

        let response = match outcome {
            RegistrationOutcome::Registered(response) => response,
            RegistrationOutcome::ChallengeRequired(accepted) => {
                return Err(RegistrationError::ChallengeRequired(accepted).into());
            }
            RegistrationOutcome::ChallengeRejected => {
                return Err(RegistrationError::ChallengeRejected.into());
            }
        };

        let post_registration_init_state = PostAsRegistrationState {
            initial_user_state: self,
            user_credential: response.user_credential,
        };

        Ok(post_registration_init_state)
    }

    pub(super) fn user_id(&self) -> &UserId {
        self.user_credential_payload.identity()
    }
}

// State after server response to OPAKE initialization
//
// WARNING: This type is stored in sqlite as a blob. Change it only as the
// comment on `StorableUserCreationState` allows.
#[derive(Serialize, Deserialize)]
pub(crate) struct PostAsRegistrationState {
    pub(super) initial_user_state: InitialUserState,
    // Persisted CBOR field name; predates the rename to user credential.
    #[serde(rename = "client_credential")]
    pub(super) user_credential: VerifiableUserCredential,
}

impl PostAsRegistrationState {
    pub(super) async fn process_server_response(
        self,
        db: &DbAccess,
    ) -> Result<UnfinalizedRegistrationState> {
        let InitialUserState {
            user_credential_payload: _,
            as_intermediate_credential,
            encrypted_push_token,
            encrypted_user_profile: _,
            key_store,
            qs_initial_ratchet_secret,
        } = self.initial_user_state;

        let user_credential: UserCredential = self
            .user_credential
            .verify(as_intermediate_credential.verifying_key())?;

        let signing_key =
            UserSigningKey::from_prelim_key(key_store.signing_key, user_credential.clone())?;

        // Store the own user credential in the DB
        StorableUserCredential::new(user_credential.clone())
            .store_checked(db.write().await?)
            .await?;

        // Replace preliminary signing key in the key store
        let key_store = MemoryUserKeyStore {
            signing_key,
            qs_client_signing_key: key_store.qs_client_signing_key,
            qs_user_signing_key: key_store.qs_user_signing_key,
            qs_queue_decryption_key: key_store.qs_queue_decryption_key,
            push_token_ear_key: key_store.push_token_ear_key,
            sibling_secret: key_store.sibling_secret,
            friendship_token: key_store.friendship_token,
            wai_ear_key: key_store.wai_ear_key,
            qs_client_id_encryption_key: key_store.qs_client_id_encryption_key,
        };

        let unfinalized_registration_state = UnfinalizedRegistrationState {
            key_store,
            qs_initial_ratchet_secret,
            connection_packages: Vec::new(),
            encrypted_push_token,
        };

        Ok(unfinalized_registration_state)
    }

    pub(super) fn user_id(&self) -> &UserId {
        self.user_credential.user_id()
    }
}

// State after server response to OPAKE initialization
//
// WARNING: This type is stored in sqlite as a blob. Change it only as the
// comment on `StorableUserCreationState` allows.
#[derive(Serialize, Deserialize)]
pub(crate) struct UnfinalizedRegistrationState {
    key_store: MemoryUserKeyStore,
    qs_initial_ratchet_secret: RatchetSecret,
    connection_packages: Vec<ConnectionPackageV1>,
    encrypted_push_token: Option<EncryptedPushToken>,
}

impl UnfinalizedRegistrationState {
    // Previously, this published connection packages. Now, these are published on user handle
    // creation.
    pub(super) fn noop(self) -> AsRegisteredUserState {
        let UnfinalizedRegistrationState {
            key_store,
            qs_initial_ratchet_secret,
            connection_packages: _,
            encrypted_push_token,
        } = self;
        AsRegisteredUserState {
            key_store,
            qs_initial_ratchet_secret,
            encrypted_push_token,
        }
    }

    pub(super) fn user_id(&self) -> &UserId {
        self.key_store.signing_key.credential().user_id()
    }
}

// State after querying finish user registration
//
// WARNING: This type is stored in sqlite as a blob. Change it only as the
// comment on `StorableUserCreationState` allows.
#[derive(Serialize, Deserialize)]
pub(crate) struct AsRegisteredUserState {
    key_store: MemoryUserKeyStore,
    qs_initial_ratchet_secret: RatchetSecret,
    encrypted_push_token: Option<EncryptedPushToken>,
}

impl AsRegisteredUserState {
    pub(super) async fn register_with_qs(
        self,
        api_clients: &ApiClients,
    ) -> Result<QsRegisteredUserState> {
        let AsRegisteredUserState {
            key_store,
            qs_initial_ratchet_secret,
            encrypted_push_token,
        } = self;

        let CreateUserRecordResponse {
            user_id,
            qs_client_id: client_id,
        } = api_clients
            .default_client()?
            .qs_create_user(
                key_store.friendship_token.clone(),
                key_store.qs_client_signing_key.verifying_key().clone(),
                key_store.qs_queue_decryption_key.encryption_key().clone(),
                encrypted_push_token,
                qs_initial_ratchet_secret,
                &key_store.qs_user_signing_key,
            )
            .await?;

        let qs_registered_user_state = QsRegisteredUserState {
            key_store,
            qs_user_id: user_id,
            qs_client_id: client_id,
        };

        Ok(qs_registered_user_state)
    }

    pub(super) fn user_id(&self) -> &UserId {
        self.key_store.signing_key.credential().user_id()
    }
}

// State after creating QS user
//
// WARNING: This type is stored in sqlite as a blob. Change it only as the
// comment on `StorableUserCreationState` allows.
#[derive(Serialize, Deserialize)]
pub(crate) struct QsRegisteredUserState {
    key_store: MemoryUserKeyStore,
    qs_user_id: QsUserId,
    qs_client_id: QsClientId,
}

impl QsRegisteredUserState {
    /// Builds this state directly from already-registered QS key material.
    /// Used when a device is bootstrapped via multi-device linking.
    pub(super) fn new(
        key_store: MemoryUserKeyStore,
        qs_user_id: QsUserId,
        qs_client_id: QsClientId,
    ) -> Self {
        Self {
            key_store,
            qs_user_id,
            qs_client_id,
        }
    }

    pub(super) async fn persist(self) -> Result<PersistedUserState> {
        Ok(PersistedUserState { state: self })
    }

    pub(super) fn user_id(&self) -> &UserId {
        self.key_store.signing_key.credential().user_id()
    }
}

// State after creating QS user
//
// WARNING: This type is stored in sqlite as a blob. Change it only as the
// comment on `StorableUserCreationState` allows.
#[derive(Serialize, Deserialize)]
pub(crate) struct PersistedUserState {
    state: QsRegisteredUserState,
}

impl PersistedUserState {
    pub(super) fn into_self_user(
        self,
        db: DbAccess,
        client_record_id: Uuid,
        api_clients: ApiClients,
        global_lock: GlobalLock,
    ) -> CoreUser {
        let QsRegisteredUserState {
            key_store,
            qs_user_id,
            qs_client_id,
        } = self.state;

        let http_client = build_http_client();
        let outbound_service = OutboundService::new(
            db.clone(),
            api_clients.clone(),
            http_client.clone(),
            key_store.clone(),
            qs_client_id,
            global_lock,
        );

        let link_preview_fetcher =
            LinkPreviewFetcher::new().expect("failed to build link preview fetcher");

        // listen to handles and queue messages
        let (event_loop, event_loop_sender, event_loop_cancel) = EventLoop::new();

        let inner = Arc::new(CoreUserInner {
            db,
            client_record_id,
            api_clients,
            http_client,
            link_preview_fetcher,
            qs_user_id,
            qs_client_id,
            key_store,
            db_notifications_pending: Arc::new(Notify::new()),
            outbound_service,
            event_loop_sender,
            event_loop_cancel: event_loop_cancel.drop_guard(),
            self_group_creation: Mutex::new(()),
            image_processing: Semaphore::new(MAX_PARALLEL_IMAGE_PROCESSING),
            uploads: Semaphore::new(MAX_PARALLEL_UPLOADS),
        });

        event_loop.spawn(Arc::downgrade(&inner));

        CoreUser { inner }
    }

    pub(super) fn user_id(&self) -> &UserId {
        self.state.key_store.signing_key.credential().user_id()
    }

    pub(super) fn qs_user_id(&self) -> &QsUserId {
        &self.state.qs_user_id
    }

    pub(super) fn qs_client_id(&self) -> &QsClientId {
        &self.state.qs_client_id
    }
}
