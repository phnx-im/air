// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use airapiclient::{ApiClient, as_api::AsConnectionOfferResponder};
use aircommon::{
    credentials::keys::{LeafSigningKeyRef, UserSigningKey},
    crypto::{
        aead::keys::{FriendshipPackageEarKey, GroupStateEarKey, IdentityLinkWrapperKey},
        hash::Hashable as _,
        hpke::HpkeEncryptable,
        indexed_aead::keys::UserProfileKey,
    },
    identifiers::{QsReference, UserId, Username, UsernameHash},
    messages::{
        client_as::{ConnectionOfferHash, ConnectionOfferMessage, EncryptedConnectionOffer},
        client_ds_out::{CreateGroupParamsOut, TargetedMessageParamsOut},
    },
    time::TimeStamp,
};
use airprotos::{
    auth_service::v1::OperationType,
    client::{
        group::GroupData,
        group_bootstrap::{
            ConnectionContext, GroupBootstrapCarrier, HandleInitiatorContext,
            TargetedInitiatorContext,
        },
        signed_connection_package::AnyConnectionPackage,
    },
};
use anyhow::{Context, bail};
use openmls::group::GroupId;
use tracing::{error, info, warn};

use crate::{
    Chat, ChatId,
    chats::{PendingConnectionRequest, outgoing_requests::OutgoingRequest},
    clients::{
        connection_offer::{FriendshipPackage, payload::ConnectionInfo},
        targeted_message::TargetedMessageContent,
    },
    contacts::{PartialContact, PartialContactType, TargetedMessageContact, UsernameContact},
    db::access::WriteDbTransaction,
    groups::{
        Group, NewGroupContext, PartialCreateGroupParams,
        ds_creation::{GroupCreator, ReservedGroup, reserve_group},
        openmls_provider::AirOpenMlsProvider,
        self_group::SelfGroup,
    },
    key_stores::{MemoryUserKeyStore, indexed_keys::StorableIndexedKey},
    privacy_pass::{self, TokenShortage},
};

use super::{CoreUser, connection_offer::payload::ConnectionOfferPayload};

#[derive(Debug)]
pub enum AddUsernameContactError {
    /// The contact could not be added because the username does not exist
    UsernameNotFound,
    /// There is already a pending contact request for this username
    DuplicateRequest,
    /// The given username is our own
    OwnUsername,
    /// Today's allowance of connection requests is spent
    RateLimited,
}

impl CoreUser {
    /// Whether a contact request to `username` is pending.
    pub async fn has_pending_username_request(&self, username: &Username) -> anyhow::Result<bool> {
        let contact = UsernameContact::load(self.db().read().await?, username).await?;
        Ok(contact.is_some())
    }

    /// Create a connection with a new user via their username.
    ///
    /// Returns the [`ChatId`] of the newly created connection chat, or `None` if the username does
    /// not exist.
    ///
    /// The hash must be pre-computed before calling this function.
    pub async fn add_contact(
        &self,
        username: Username,
        hash: UsernameHash,
        prefer_apq: bool,
    ) -> anyhow::Result<Result<ChatId, AddUsernameContactError>> {
        let client = self.api_client()?;

        // Phase 0: Perform sanity checks
        if self.has_pending_username_request(&username).await? {
            return Ok(Err(AddUsernameContactError::DuplicateRequest));
        }
        // Check if the target username is one of our own usernames
        if self.usernames().await?.contains(&username) {
            return Ok(Err(AddUsernameContactError::OwnUsername));
        }

        // Pay for the request with a token. It is consumed after the checks
        // above, a request that goes nowhere costs nothing.
        let consumed = match self
            .consume_or_replenish_token(&client, OperationType::ConnectUsername)
            .await?
        {
            Ok(consumed) => consumed,
            Err(TokenShortage::Exhausted) => {
                return Ok(Err(AddUsernameContactError::RateLimited));
            }
            Err(shortage @ TokenShortage::Replenishing) => {
                warn!(%shortage, "no privacy pass token available for a connection request");
                return Err(shortage.into());
            }
        };

        // Fetch a connection package from the AS. The AS redeems the token in
        // the transaction that returns the package, NOT_FOUND and a rate limit,
        // which rejects before the AS, leave the token valid. Other errors
        // leave the redemption unknown, so the token is given up.
        let (connection_package, connection_offer_responder) = match client
            .as_connect_username(hash, consumed.token.clone())
            .await
        {
            Ok(res) => res,
            Err(error) if error.is_not_found() => {
                privacy_pass::restore_unredeemed_token(
                    self.db(),
                    OperationType::ConnectUsername,
                    consumed,
                )
                .await;
                return Ok(Err(AddUsernameContactError::UsernameNotFound));
            }
            Err(error) if error.is_resource_exhausted() => {
                privacy_pass::restore_unredeemed_token(
                    self.db(),
                    OperationType::ConnectUsername,
                    consumed,
                )
                .await;
                return Err(error.into());
            }
            Err(error) if error.is_unknown_token_key_id() => {
                // Not retried right away: the re-fetched batch should not
                // be redeemed right after its issuance.
                warn!("unknown token key ID, purging stale tokens");
                self.purge_and_replenish_tokens(&client, OperationType::ConnectUsername)
                    .await?;
                bail!("token key rotated and tokens replenished, retry later");
            }
            Err(error) => return Err(error.into()),
        };

        // The AS redeemed the token when it returned the package.
        if let Some(position) = consumed.position
            && let Err(error) =
                privacy_pass::mark_redeemed(self.db().write().await?, &position).await
        {
            warn!(%error, "failed to record a redeemed privacy pass token");
        }

        // Verify the connection package
        let verified_connection_package = connection_package.verify(&hash)?;
        let is_apq = prefer_apq
            && verified_connection_package
                .air_features()
                .is_some_and(|features| features.apq_connection_groups);

        // Prepare the connection locally
        // No need to provision a group profile here, because we only have the group title and no
        // any additional data to upload.
        let provision_group_profile = None;
        let (reserved, creator) =
            reserve_group(&client, self.signing_key(), provision_group_profile, is_apq).await?;
        let ReservedGroup {
            group_id,
            pq_group_id,
            ..
        } = reserved;
        let connection_package = VerifiedConnectionPackagesWithGroupId {
            payload: verified_connection_package,
            group_id,
            pq_group_id,
        };

        let client_reference = self.create_own_client_reference()?;

        // Create the connection group locally and commit it.
        let local_partial_contact = Box::pin(self.db().with_write_transaction(async |txn| {
            let local_group = Box::pin(
                connection_package
                    .create_local_connection_group(&mut *txn, &self.inner.key_store.signing_key),
            )
            .await?;

            Box::pin(local_group.create_username_contact(
                txn,
                &self.inner.key_store,
                client_reference,
                self.user_id(),
                username,
            ))
            .await
        }))
        .await?;

        // Create the connection group on the DS and send off the connection offer
        let cleanup = local_partial_contact.cleanup();
        let result = Box::pin(local_partial_contact.create_connection_group_via_username(
            &client,
            creator,
            self.signing_key(),
            connection_offer_responder,
        ))
        .await;
        match result {
            Ok(chat_id) => Ok(Ok(chat_id)),
            Err(error) => Err(self.handle_connection_group_error(cleanup, error).await),
        }
    }

    /// Create a connection with a new user via an existing group chat.
    ///
    /// The group chat must contain the user to connect to. Returns the [`ChatId`] of the newly
    /// created connection chat. If the user already sent us a request that is pending, no
    /// request is sent and the chat of theirs is returned.
    pub async fn add_contact_from_group(
        &self,
        chat_id: ChatId,
        user_id: UserId,
        prefer_apq: bool,
    ) -> anyhow::Result<ChatId> {
        let client = self.api_client()?;

        // Phase 0: Sanity checks
        // Check whether we already have this user as a contact
        if self.contact(&user_id).await.is_some() {
            bail!("User is already a contact");
        }

        // Their request is answered rather than crossed with a new one.
        if let Some(pending_chat_id) =
            PendingConnectionRequest::chat_of_sender(self.db().read().await?, &user_id).await?
        {
            return Ok(pending_chat_id);
        }

        // Check whether we already have a pending connection request to this user
        if TargetedMessageContact::load(self.db().read().await?, &user_id)
            .await?
            .is_some()
        {
            bail!("Connection request is already pending");
        }

        // Check if the member of the group supports APQ connection groups (in case one should be
        // created)
        let is_apq = if prefer_apq {
            let origin_group = Group::load_with_chat_id(self.db().read().await?, chat_id)
                .await?
                .context("Can't find group to send targeted message in")?;
            origin_group
                .member_app_data(&user_id)
                .is_some_and(|data| data.features.apq_connection_groups)
        } else {
            false
        };

        // Phase 1: Prepare the connection locally
        // No need to provision a group profile here, because we only have the group title and no
        // any additional data to upload.
        let provision_group_profile = None;
        let (reserved, creator) =
            reserve_group(&client, self.signing_key(), provision_group_profile, is_apq).await?;
        let ReservedGroup {
            group_id,
            pq_group_id,
            ..
        } = reserved;
        let connection_package = VerifiedConnectionPackagesWithGroupId {
            payload: user_id,
            group_id,
            pq_group_id,
        };

        let client_reference = self.create_own_client_reference()?;

        // Phase 4: Create the connection group and the targeted message
        // locally.
        let local_partial_contact = Box::pin(self.db().with_write_transaction(async |txn| {
            let local_group = Box::pin(
                connection_package
                    .create_local_connection_group(&mut *txn, &self.inner.key_store.signing_key),
            )
            .await?;

            Box::pin(local_group.create_targeted_message_contact(
                txn,
                &self.inner.key_store,
                client_reference,
                self.user_id(),
                chat_id,
            ))
            .await
        }))
        .await?;

        // Phase 5: Create the connection group on the DS and send off the connection offer
        let cleanup = local_partial_contact.cleanup();
        let result = Box::pin(
            local_partial_contact.create_connection_group_via_targeted_message(
                &client,
                creator,
                self.signing_key(),
            ),
        )
        .await;
        match result {
            Ok(chat_id) => Ok(chat_id),
            Err(error) => Err(self.handle_connection_group_error(cleanup, error).await),
        }
    }

    /// Cleans up after a failed connection group setup and returns the error
    /// to propagate.
    async fn handle_connection_group_error(
        &self,
        group: DiscardedConnectionGroup,
        error: ConnectionGroupError,
    ) -> anyhow::Error {
        match error {
            ConnectionGroupError::NotCreated(error) => {
                self.discard_local_connection_group(group).await;
                error
            }
            ConnectionGroupError::CreatedThenFailed(error) => {
                error!(
                    %error,
                    chat_id = %group.chat_id,
                    "Connection group exists on the DS and on the sibling devices, keeping it locally"
                );
                error
            }
        }
    }

    /// Removes the local state of a connection group the DS did not accept.
    async fn discard_local_connection_group(&self, group: DiscardedConnectionGroup) {
        let DiscardedConnectionGroup {
            group_id,
            chat_id,
            contact,
            connection_offer_hash,
        } = group;
        let result = self
            .db()
            .with_write_transaction(async |txn| -> anyhow::Result<()> {
                Group::delete_from_db(&mut *txn, &group_id).await?;
                Chat::delete(&mut *txn, chat_id).await?;
                if let Some(contact) = PartialContact::load(&mut *txn, &contact).await? {
                    contact.delete(&mut *txn).await?;
                }
                if let Some(hash) = connection_offer_hash {
                    Group::delete_connection_offer_psk(txn, hash)?;
                }
                Ok(())
            })
            .await;
        if let Err(error) = result {
            error!(%error, "Failed to clean up the rejected connection group");
        }
    }
}

/// The local rows of a connection group the DS did not accept.
struct DiscardedConnectionGroup {
    group_id: GroupId,
    chat_id: ChatId,
    contact: PartialContactType,
    connection_offer_hash: Option<ConnectionOfferHash>,
}

/// A failure while establishing a connection group on the DS.
enum ConnectionGroupError {
    /// The DS did not accept the create-group request, so nothing outside this
    /// device knows about the group and the local rows can go.
    NotCreated(anyhow::Error),
    /// The DS accepted the group and a later send failed. The DS echoed the
    /// creation to the sibling queues when it accepted it, so the siblings
    /// install the group.
    CreatedThenFailed(anyhow::Error),
}

struct VerifiedConnectionPackagesWithGroupId<Payload = AnyConnectionPackage> {
    payload: Payload,
    group_id: GroupId,
    pq_group_id: Option<GroupId>,
}

impl<Payload> VerifiedConnectionPackagesWithGroupId<Payload> {
    async fn create_local_connection_group(
        self,
        txn: &mut WriteDbTransaction<'_>,
        signing_key: &UserSigningKey,
    ) -> anyhow::Result<LocalGroup<Payload>> {
        info!("Creating local connection group");
        let Self {
            payload,
            group_id,
            pq_group_id,
        } = self;
        let identity_link_wrapper_key = IdentityLinkWrapperKey::random()?;

        let self_group = SelfGroup::load(&mut *txn)
            .await?
            .filter(SelfGroup::has_linked_devices);
        let vc_group_id = self_group.as_ref().map(|group| group.group_id());

        let (group, partial_params) = if let Some(pq_group_id) = pq_group_id {
            Group::create_apq_group(
                &mut *txn,
                LeafSigningKeyRef::User(signing_key),
                signing_key.credential().user_id().clone(),
                identity_link_wrapper_key,
                group_id,
                pq_group_id,
                NewGroupContext::Chat(GroupData::empty()),
                vc_group_id,
                None,
            )?
        } else {
            Group::create_group(
                &mut *txn,
                signing_key,
                identity_link_wrapper_key,
                group_id,
                NewGroupContext::Chat(GroupData::empty()),
                vc_group_id,
            )?
        };

        group.store(txn).await?;

        Ok(LocalGroup {
            group,
            partial_params,
            self_group,
            payload,
        })
    }
}

struct LocalGroup<Payload = AnyConnectionPackage> {
    group: Group,
    partial_params: PartialCreateGroupParams,
    self_group: Option<SelfGroup>,
    payload: Payload,
}

impl LocalGroup<AnyConnectionPackage> {
    async fn create_username_contact(
        self,
        txn: &mut WriteDbTransaction<'_>,
        key_store: &MemoryUserKeyStore,
        own_client_reference: QsReference,
        own_user_id: &UserId,
        username: Username,
    ) -> anyhow::Result<LocalUsernameContact<UsernamePayload>> {
        let Self {
            group,
            partial_params,
            self_group,
            payload: verified_connection_package,
        } = self;

        let own_user_profile_key = UserProfileKey::load_own(&mut *txn).await?;

        let friendship_package = FriendshipPackage {
            friendship_token: key_store.friendship_token.clone(),
            wai_ear_key: key_store.wai_ear_key.clone(),
            user_profile_base_secret: own_user_profile_key.base_secret().clone(),
        };

        let friendship_package_ear_key = FriendshipPackageEarKey::random()?;

        // Create a connection offer
        let connection_package_hash = verified_connection_package.hash();
        let connection_offer_payload = ConnectionOfferPayload {
            sender_user_credential: key_store.signing_key.credential().clone(),
            connection_info: ConnectionInfo::new(
                &group,
                friendship_package,
                friendship_package_ear_key.clone(),
            ),
            connection_package_hash,
        };
        let connection_offer = connection_offer_payload
            .sign(
                &key_store.signing_key,
                username.clone(),
                verified_connection_package.hash(),
            )?
            .encrypt(verified_connection_package.encryption_key(), &[], &[])?;

        let connection_offer_hash = connection_offer.hash();

        let sent_at = TimeStamp::now_millis();
        let request = OutgoingRequest::Username {
            username: username.clone(),
            friendship_package_ear_key: friendship_package_ear_key.clone(),
            connection_offer_hash,
            sent_at: Some(sent_at),
        };
        let chat_id = request.store(txn, &group, sent_at).await?.id();

        let encrypted_user_profile_key =
            own_user_profile_key.encrypt(group.identity_link_wrapper_key(), own_user_id)?;
        let mut params =
            partial_params.into_params(own_client_reference, encrypted_user_profile_key);

        if let Some(self_group) = &self_group {
            let connection = ConnectionContext::HandleInitiator(HandleInitiatorContext {
                username: Some(username.plaintext().to_owned()),
                friendship_package_ear_key: Some(friendship_package_ear_key.clone()),
                connection_offer_hash: Some(connection_offer_hash),
                sent_at: Some(*sent_at),
            });
            params.group_bootstrap = Some(self_group.seal_group_bootstrap_param(
                txn,
                &group,
                GroupBootstrapCarrier::CreationEcho,
                Some(connection),
            )?);
        }

        Ok(LocalUsernameContact::<UsernamePayload> {
            group,
            params,
            chat_id,
            contact: PartialContactType::Handle(username),
            connection_offer_hash: Some(connection_offer_hash),
            payload: UsernamePayload {
                connection_offer,
                verified_connection_package,
            },
        })
    }
}

impl LocalGroup<UserId> {
    async fn create_targeted_message_contact(
        self,
        txn: &mut WriteDbTransaction<'_>,
        key_store: &MemoryUserKeyStore,
        own_client_reference: QsReference,
        own_user_id: &UserId,
        targeted_message_chat_id: ChatId,
    ) -> anyhow::Result<LocalUsernameContact<TargetedMessagePayload>> {
        let Self {
            group,
            partial_params,
            self_group,
            payload: user_id,
        } = self;

        let own_user_profile_key = UserProfileKey::load_own(&mut *txn).await?;

        let friendship_package = FriendshipPackage {
            friendship_token: key_store.friendship_token.clone(),
            wai_ear_key: key_store.wai_ear_key.clone(),
            user_profile_base_secret: own_user_profile_key.base_secret().clone(),
        };

        let friendship_package_ear_key = FriendshipPackageEarKey::random()?;

        let mut targeted_message_group =
            Group::load_with_chat_id(&mut *txn, targeted_message_chat_id)
                .await?
                .context("Can't find group to send targeted message in")?;
        let origin_group_id = targeted_message_group.group_id().clone();

        let sent_at = TimeStamp::now_millis();
        let request = OutgoingRequest::Targeted {
            user_id: user_id.clone(),
            friendship_package_ear_key: friendship_package_ear_key.clone(),
            origin_group_id: Some(origin_group_id.clone()),
            sent_at: Some(sent_at),
        };
        let chat_id = request.store(txn, &group, sent_at).await?.id();

        let encrypted_user_profile_key =
            own_user_profile_key.encrypt(group.identity_link_wrapper_key(), own_user_id)?;
        let mut params =
            partial_params.into_params(own_client_reference, encrypted_user_profile_key);

        if let Some(self_group) = &self_group {
            let connection = ConnectionContext::TargetedInitiator(TargetedInitiatorContext {
                user_id: Some(user_id.clone().into()),
                friendship_package_ear_key: Some(friendship_package_ear_key.clone()),
                origin_group_id: Some(origin_group_id),
                sent_at: Some(*sent_at),
            });
            params.group_bootstrap = Some(self_group.seal_group_bootstrap_param(
                txn,
                &group,
                GroupBootstrapCarrier::CreationEcho,
                Some(connection),
            )?);
        }

        // Prepare targeted message
        let connection_info =
            ConnectionInfo::new(&group, friendship_package, friendship_package_ear_key);
        let provider = AirOpenMlsProvider::new(txn.as_mut());
        let targeted_message_params = targeted_message_group.create_targeted_application_message(
            &provider,
            &key_store.signing_key,
            user_id.clone(),
            TargetedMessageContent::ConnectionRequest(connection_info),
        )?;

        Ok(LocalUsernameContact::<TargetedMessagePayload> {
            group,
            params,
            chat_id,
            contact: PartialContactType::TargetedMessage(user_id),
            connection_offer_hash: None,
            payload: TargetedMessagePayload {
                targeted_message_params,
                targeted_group_state_ear_key: targeted_message_group.group_state_ear_key().clone(),
            },
        })
    }
}

struct TargetedMessagePayload {
    targeted_message_params: TargetedMessageParamsOut,
    targeted_group_state_ear_key: GroupStateEarKey,
}

struct UsernamePayload {
    connection_offer: EncryptedConnectionOffer,
    verified_connection_package: AnyConnectionPackage,
}

struct LocalUsernameContact<Payload = UsernamePayload> {
    group: Group,
    params: CreateGroupParamsOut,
    chat_id: ChatId,
    contact: PartialContactType,
    connection_offer_hash: Option<ConnectionOfferHash>,
    payload: Payload,
}

impl<Payload> LocalUsernameContact<Payload> {
    /// The local rows to remove if the DS does not accept the group.
    fn cleanup(&self) -> DiscardedConnectionGroup {
        DiscardedConnectionGroup {
            group_id: self.group.group_id().clone(),
            chat_id: self.chat_id,
            contact: self.contact.clone(),
            connection_offer_hash: self.connection_offer_hash,
        }
    }
}

impl LocalUsernameContact<UsernamePayload> {
    /// Creates the group on the DS and sends off the connection offer.
    ///
    /// The error tells the caller whether the DS accepted the group before the
    /// failure, which decides whether the local state may be discarded.
    async fn create_connection_group_via_username(
        self,
        client: &ApiClient,
        creator: GroupCreator,
        signer: &UserSigningKey,
        responder: AsConnectionOfferResponder,
    ) -> Result<ChatId, ConnectionGroupError> {
        let Self {
            group,
            params,
            chat_id,
            payload:
                UsernamePayload {
                    connection_offer,
                    verified_connection_package,
                },
            ..
        } = self;

        info!("Creating connection group on DS");
        creator
            .create(client, params, signer, group.group_state_ear_key())
            .await
            .map_err(|error| ConnectionGroupError::NotCreated(error.into()))?;

        // Send off the connection offer. The group exists on the DS from here
        // on, so a failure must not take the local state with it.
        let hash = verified_connection_package.hash();
        let message = ConnectionOfferMessage::new(hash, connection_offer);
        responder
            .send(message)
            .await
            .map_err(|error| ConnectionGroupError::CreatedThenFailed(error.into()))?;

        Ok(chat_id)
    }
}

impl LocalUsernameContact<TargetedMessagePayload> {
    /// Creates the group on the DS and sends off the targeted message carrying
    /// the connection offer.
    ///
    /// The error tells the caller whether the DS accepted the group before the
    /// failure, which decides whether the local state may be discarded.
    async fn create_connection_group_via_targeted_message(
        self,
        client: &ApiClient,
        creator: GroupCreator,
        signer: &UserSigningKey,
    ) -> Result<ChatId, ConnectionGroupError> {
        let Self {
            group,
            params,
            chat_id,
            payload:
                TargetedMessagePayload {
                    targeted_message_params,
                    targeted_group_state_ear_key,
                },
            ..
        } = self;

        info!("Creating connection group on DS");
        creator
            .create(client, params, signer, group.group_state_ear_key())
            .await
            .map_err(|error| ConnectionGroupError::NotCreated(error.into()))?;

        // Send off the targeted message. The group exists on the DS from here
        // on, so a failure must not take the local state with it.
        // TODO: This should be scheduled in the outbound service
        client
            .ds_targeted_message(
                targeted_message_params,
                signer,
                &targeted_group_state_ear_key,
            )
            .await
            .map_err(|error| ConnectionGroupError::CreatedThenFailed(error.into()))?;

        Ok(chat_id)
    }
}
