// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{cell::RefCell, collections::BTreeSet, future::Future};

use aircommon::{codec::PersistenceCodec, time::TimeStamp};
use openmls::components::vc_derivation_info::EpochId;
use openmls_traits::storage::{
    CURRENT_VERSION, Entity, Key, StorageProvider,
    traits::{
        self, ProposalRef as ProposalRefTrait, SignaturePublicKey as SignaturePublicKeyTrait,
        VcEpochId,
    },
};
use sqlx::{
    Database, Decode, Encode, Row, Sqlite, SqliteConnection, SqliteExecutor, Type, encode::IsNull,
    error::BoxDynError, query, query_scalar, sqlite::SqliteTypeInfo,
};
use tokio_stream::StreamExt;

use crate::groups::openmls_provider::{
    StorableEmulationBindingRef, StorableOperationTreeRef, StorableRetainedKeyPackageMaterialRef,
    StorableVcDerivationEpochLogEntryRef, StorableVcEpochIdRef, StorableVcSecretRef,
    StorableVcSecretType, encryption_key_pairs::StorableEncryptionKeyPairRef,
};

use super::{
    EntityRefWrapper, EntitySliceWrapper, EntityVecWrapper, EntityWrapper, KeyRefWrapper,
    StorableGroupIdRef,
    encryption_key_pairs::{StorableEncryptionKeyPair, StorableEncryptionPublicKeyRef},
    epoch_key_pairs::{StorableEpochKeyPairs, StorableEpochKeyPairsRef},
    group_data::{GroupDataType, StorableGroupData, StorableGroupDataRef},
    key_packages::{StorableHashRef, StorableKeyPackage, StorableKeyPackageRef},
    own_leaf_nodes::{StorableLeafNode, StorableLeafNodeRef},
    proposals::{StorableProposal, StorableProposalRef},
    psks::{StorablePskBundle, StorablePskBundleRef, StorablePskIdRef},
    signature_key_pairs::{
        StorableSignatureKeyPairs, StorableSignatureKeyPairsRef, StorableSignaturePublicKeyRef,
    },
};

pub(crate) struct SqliteStorageProvider<'a> {
    connection: RefCell<&'a mut SqliteConnection>,
}

impl<'a> SqliteStorageProvider<'a> {
    pub(crate) fn new(connection: &'a mut SqliteConnection) -> Self {
        Self {
            connection: RefCell::new(connection),
        }
    }
}

impl StorageProvider<CURRENT_VERSION> for SqliteStorageProvider<'_> {
    type Error = sqlx::Error;

    fn write_mls_join_config<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        MlsGroupJoinConfig: traits::MlsGroupJoinConfig<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        config: &MlsGroupJoinConfig,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupDataRef(config);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(&mut **connection, group_id, GroupDataType::JoinGroupConfig);
        block_async_in_place(task)
    }

    fn append_own_leaf_node<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        LeafNode: traits::LeafNode<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        leaf_node: &LeafNode,
    ) -> Result<(), Self::Error> {
        let storable = StorableLeafNodeRef(leaf_node);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(&mut **connection, group_id);
        block_async_in_place(task)
    }

    fn queue_proposal<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        ProposalRef: traits::ProposalRef<CURRENT_VERSION>,
        QueuedProposal: traits::QueuedProposal<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        proposal_ref: &ProposalRef,
        proposal: &QueuedProposal,
    ) -> Result<(), Self::Error> {
        let storable = StorableProposalRef(proposal_ref, proposal);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(&mut **connection, group_id);
        block_async_in_place(task)
    }

    fn write_tree<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        TreeSync: traits::TreeSync<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        tree: &TreeSync,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupDataRef(tree);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(&mut **connection, group_id, GroupDataType::Tree);
        block_async_in_place(task)
    }

    fn write_interim_transcript_hash<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        InterimTranscriptHash: traits::InterimTranscriptHash<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        interim_transcript_hash: &InterimTranscriptHash,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupDataRef(interim_transcript_hash);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(
            &mut **connection,
            group_id,
            GroupDataType::InterimTranscriptHash,
        );
        block_async_in_place(task)
    }

    fn write_context<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        GroupContext: traits::GroupContext<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        group_context: &GroupContext,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupDataRef(group_context);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(&mut **connection, group_id, GroupDataType::Context);
        block_async_in_place(task)
    }

    fn write_confirmation_tag<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        ConfirmationTag: traits::ConfirmationTag<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        confirmation_tag: &ConfirmationTag,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupDataRef(confirmation_tag);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(&mut **connection, group_id, GroupDataType::ConfirmationTag);
        block_async_in_place(task)
    }

    fn write_group_state<
        GroupState: traits::GroupState<CURRENT_VERSION>,
        GroupId: traits::GroupId<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        group_state: &GroupState,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupDataRef(group_state);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(&mut **connection, group_id, GroupDataType::GroupState);
        block_async_in_place(task)
    }

    fn write_message_secrets<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        MessageSecrets: traits::MessageSecrets<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        message_secrets: &MessageSecrets,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupDataRef(message_secrets);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(&mut **connection, group_id, GroupDataType::MessageSecrets);
        block_async_in_place(task)
    }

    fn write_resumption_psk_store<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        ResumptionPskStore: traits::ResumptionPskStore<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        resumption_psk_store: &ResumptionPskStore,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupDataRef(resumption_psk_store);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(
            &mut **connection,
            group_id,
            GroupDataType::ResumptionPskStore,
        );
        block_async_in_place(task)
    }

    fn write_own_leaf_index<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        LeafNodeIndex: traits::LeafNodeIndex<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        own_leaf_index: &LeafNodeIndex,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupDataRef(own_leaf_index);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(&mut **connection, group_id, GroupDataType::OwnLeafIndex);
        block_async_in_place(task)
    }

    fn write_group_epoch_secrets<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        GroupEpochSecrets: traits::GroupEpochSecrets<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        group_epoch_secrets: &GroupEpochSecrets,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupDataRef(group_epoch_secrets);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(
            &mut **connection,
            group_id,
            GroupDataType::GroupEpochSecrets,
        );
        block_async_in_place(task)
    }

    fn write_signature_key_pair<
        SignaturePublicKey: traits::SignaturePublicKey<CURRENT_VERSION>,
        SignatureKeyPair: traits::SignatureKeyPair<CURRENT_VERSION>,
    >(
        &self,
        public_key: &SignaturePublicKey,
        signature_key_pair: &SignatureKeyPair,
    ) -> Result<(), Self::Error> {
        let storable = StorableSignatureKeyPairsRef(signature_key_pair);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(&mut **connection, public_key);
        block_async_in_place(task)
    }

    fn write_encryption_key_pair<
        EncryptionKey: traits::EncryptionKey<CURRENT_VERSION>,
        HpkeKeyPair: traits::HpkeKeyPair<CURRENT_VERSION>,
    >(
        &self,
        public_key: &EncryptionKey,
        key_pair: &HpkeKeyPair,
    ) -> Result<(), Self::Error> {
        let storable = StorableEncryptionKeyPairRef(key_pair);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(&mut **connection, public_key);
        block_async_in_place(task)
    }

    fn write_encryption_epoch_key_pairs<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        EpochKey: traits::EpochKey<CURRENT_VERSION>,
        HpkeKeyPair: traits::HpkeKeyPair<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        epoch: &EpochKey,
        leaf_index: u32,
        key_pairs: &[HpkeKeyPair],
    ) -> Result<(), Self::Error> {
        let storable = StorableEpochKeyPairsRef(key_pairs);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(&mut **connection, group_id, epoch, leaf_index);
        block_async_in_place(task)
    }

    fn write_key_package<
        HashReference: traits::HashReference<CURRENT_VERSION>,
        KeyPackage: traits::KeyPackage<CURRENT_VERSION>,
    >(
        &self,
        hash_ref: &HashReference,
        key_package: &KeyPackage,
    ) -> Result<(), Self::Error> {
        let storable = StorableKeyPackageRef(key_package);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(&mut **connection, hash_ref);
        block_async_in_place(task)
    }

    fn write_psk<
        PskId: traits::PskId<CURRENT_VERSION>,
        PskBundle: traits::PskBundle<CURRENT_VERSION>,
    >(
        &self,
        psk_id: &PskId,
        psk: &PskBundle,
    ) -> Result<(), Self::Error> {
        let storable = StorablePskBundleRef(psk);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(&mut **connection, psk_id);
        block_async_in_place(task)
    }

    fn mls_group_join_config<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        MlsGroupJoinConfig: traits::MlsGroupJoinConfig<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Option<MlsGroupJoinConfig>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task =
            StorableGroupData::load(&mut **connection, group_id, GroupDataType::JoinGroupConfig);
        block_async_in_place(task)
    }

    fn own_leaf_nodes<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        LeafNode: traits::LeafNode<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Vec<LeafNode>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task = StorableLeafNode::load(&mut **connection, group_id);
        block_async_in_place(task)
    }

    fn queued_proposal_refs<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        ProposalRef: traits::ProposalRef<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Vec<ProposalRef>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task = StorableProposal::<u8, ProposalRef>::load_refs(&mut **connection, group_id);
        block_async_in_place(task)
    }

    fn queued_proposals<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        ProposalRef: traits::ProposalRef<CURRENT_VERSION>,
        QueuedProposal: traits::QueuedProposal<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Vec<(ProposalRef, QueuedProposal)>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task = StorableProposal::load(&mut **connection, group_id);
        block_async_in_place(task)
    }

    fn tree<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        TreeSync: traits::TreeSync<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Option<TreeSync>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task = StorableGroupData::load(&mut **connection, group_id, GroupDataType::Tree);
        block_async_in_place(task)
    }

    fn group_context<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        GroupContext: traits::GroupContext<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Option<GroupContext>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task = StorableGroupData::load(&mut **connection, group_id, GroupDataType::Context);
        block_async_in_place(task)
    }

    fn interim_transcript_hash<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        InterimTranscriptHash: traits::InterimTranscriptHash<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Option<InterimTranscriptHash>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task = StorableGroupData::load(
            &mut **connection,
            group_id,
            GroupDataType::InterimTranscriptHash,
        );
        block_async_in_place(task)
    }

    fn confirmation_tag<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        ConfirmationTag: traits::ConfirmationTag<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Option<ConfirmationTag>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task =
            StorableGroupData::load(&mut **connection, group_id, GroupDataType::ConfirmationTag);
        block_async_in_place(task)
    }

    fn group_state<
        GroupState: traits::GroupState<CURRENT_VERSION>,
        GroupId: traits::GroupId<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Option<GroupState>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task = StorableGroupData::load(&mut **connection, group_id, GroupDataType::GroupState);
        block_async_in_place(task)
    }

    fn message_secrets<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        MessageSecrets: traits::MessageSecrets<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Option<MessageSecrets>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task =
            StorableGroupData::load(&mut **connection, group_id, GroupDataType::MessageSecrets);
        block_async_in_place(task)
    }

    fn resumption_psk_store<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        ResumptionPskStore: traits::ResumptionPskStore<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Option<ResumptionPskStore>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task = StorableGroupData::load(
            &mut **connection,
            group_id,
            GroupDataType::ResumptionPskStore,
        );
        block_async_in_place(task)
    }

    fn own_leaf_index<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        LeafNodeIndex: traits::LeafNodeIndex<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Option<LeafNodeIndex>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task =
            StorableGroupData::load(&mut **connection, group_id, GroupDataType::OwnLeafIndex);
        block_async_in_place(task)
    }

    fn group_epoch_secrets<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        GroupEpochSecrets: traits::GroupEpochSecrets<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Option<GroupEpochSecrets>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task = StorableGroupData::load(
            &mut **connection,
            group_id,
            GroupDataType::GroupEpochSecrets,
        );
        block_async_in_place(task)
    }

    fn signature_key_pair<
        SignaturePublicKey: traits::SignaturePublicKey<CURRENT_VERSION>,
        SignatureKeyPair: traits::SignatureKeyPair<CURRENT_VERSION>,
    >(
        &self,
        public_key: &SignaturePublicKey,
    ) -> Result<Option<SignatureKeyPair>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task = StorableSignatureKeyPairs::load(&mut **connection, public_key);
        block_async_in_place(task)
    }

    fn encryption_key_pair<
        HpkeKeyPair: traits::HpkeKeyPair<CURRENT_VERSION>,
        EncryptionKey: traits::EncryptionKey<CURRENT_VERSION>,
    >(
        &self,
        public_key: &EncryptionKey,
    ) -> Result<Option<HpkeKeyPair>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task = StorableEncryptionKeyPair::load(&mut **connection, public_key);
        block_async_in_place(task)
    }

    fn encryption_epoch_key_pairs<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        EpochKey: traits::EpochKey<CURRENT_VERSION>,
        HpkeKeyPair: traits::HpkeKeyPair<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        epoch: &EpochKey,
        leaf_index: u32,
    ) -> Result<Vec<HpkeKeyPair>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task = StorableEpochKeyPairs::load(&mut **connection, group_id, epoch, leaf_index);
        block_async_in_place(task)
    }

    fn key_package<
        KeyPackageRef: traits::HashReference<CURRENT_VERSION>,
        KeyPackage: traits::KeyPackage<CURRENT_VERSION>,
    >(
        &self,
        hash_ref: &KeyPackageRef,
    ) -> Result<Option<KeyPackage>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task = StorableKeyPackage::load(&mut **connection, hash_ref);
        block_async_in_place(task)
    }

    fn psk<PskBundle: traits::PskBundle<CURRENT_VERSION>, PskId: traits::PskId<CURRENT_VERSION>>(
        &self,
        psk_id: &PskId,
    ) -> Result<Option<PskBundle>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task = StorablePskBundle::load(&mut **connection, psk_id);
        block_async_in_place(task)
    }

    fn remove_proposal<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        ProposalRef: traits::ProposalRef<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        proposal_ref: &ProposalRef,
    ) -> Result<(), Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let storable = StorableGroupIdRef(group_id);
        let task = storable.delete_proposal(&mut **connection, proposal_ref);
        block_async_in_place(task)
    }

    fn delete_own_leaf_nodes<GroupId: traits::GroupId<CURRENT_VERSION>>(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_leaf_nodes(&mut **connection);
        block_async_in_place(task)
    }

    fn delete_group_config<GroupId: traits::GroupId<CURRENT_VERSION>>(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_group_data(&mut **connection, GroupDataType::JoinGroupConfig);
        block_async_in_place(task)
    }

    fn delete_tree<GroupId: traits::GroupId<CURRENT_VERSION>>(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_group_data(&mut **connection, GroupDataType::Tree);
        block_async_in_place(task)
    }

    fn delete_confirmation_tag<GroupId: traits::GroupId<CURRENT_VERSION>>(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_group_data(&mut **connection, GroupDataType::ConfirmationTag);
        block_async_in_place(task)
    }

    fn delete_group_state<GroupId: traits::GroupId<CURRENT_VERSION>>(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_group_data(&mut **connection, GroupDataType::GroupState);
        block_async_in_place(task)
    }

    fn delete_context<GroupId: traits::GroupId<CURRENT_VERSION>>(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_group_data(&mut **connection, GroupDataType::Context);
        block_async_in_place(task)
    }

    fn delete_interim_transcript_hash<GroupId: traits::GroupId<CURRENT_VERSION>>(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task =
            storable.delete_group_data(&mut **connection, GroupDataType::InterimTranscriptHash);
        block_async_in_place(task)
    }

    fn delete_message_secrets<GroupId: traits::GroupId<CURRENT_VERSION>>(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_group_data(&mut **connection, GroupDataType::MessageSecrets);
        block_async_in_place(task)
    }

    fn delete_all_resumption_psk_secrets<GroupId: traits::GroupId<CURRENT_VERSION>>(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_group_data(&mut **connection, GroupDataType::ResumptionPskStore);
        block_async_in_place(task)
    }

    fn delete_own_leaf_index<GroupId: traits::GroupId<CURRENT_VERSION>>(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_group_data(&mut **connection, GroupDataType::OwnLeafIndex);
        block_async_in_place(task)
    }

    fn delete_group_epoch_secrets<GroupId: traits::GroupId<CURRENT_VERSION>>(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_group_data(&mut **connection, GroupDataType::GroupEpochSecrets);
        block_async_in_place(task)
    }

    fn clear_proposal_queue<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        ProposalRef: traits::ProposalRef<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_all_proposals(&mut **connection);
        block_async_in_place(task)
    }

    fn delete_signature_key_pair<
        SignaturePublicKey: traits::SignaturePublicKey<CURRENT_VERSION>,
    >(
        &self,
        public_key: &SignaturePublicKey,
    ) -> Result<(), Self::Error> {
        let storable = StorableSignaturePublicKeyRef(public_key);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete(&mut **connection);
        block_async_in_place(task)
    }

    fn delete_encryption_key_pair<EncryptionKey: traits::EncryptionKey<CURRENT_VERSION>>(
        &self,
        public_key: &EncryptionKey,
    ) -> Result<(), Self::Error> {
        let storable = StorableEncryptionPublicKeyRef(public_key);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete(&mut **connection);
        block_async_in_place(task)
    }

    fn delete_encryption_epoch_key_pairs<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        EpochKey: traits::EpochKey<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        epoch: &EpochKey,
        leaf_index: u32,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_epoch_key_pair(&mut **connection, epoch, leaf_index);
        block_async_in_place(task)
    }

    fn delete_all_encryption_epoch_key_pairs<GroupId: traits::GroupId<CURRENT_VERSION>>(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_all_epoch_key_pairs(&mut **connection);
        block_async_in_place(task)
    }

    fn delete_key_package<KeyPackageRef: traits::HashReference<CURRENT_VERSION>>(
        &self,
        hash_ref: &KeyPackageRef,
    ) -> Result<(), Self::Error> {
        let storable = StorableHashRef(hash_ref);
        let mut connection = self.connection.borrow_mut();
        let task = async {
            // The material a sibling retains to rederive this key package keeps
            // its derivation epoch alive, so it goes with the key package.
            storable
                .delete_retained_key_package_material(&mut **connection)
                .await?;
            storable.delete_key_package(&mut **connection).await
        };
        block_async_in_place(task)
    }

    fn delete_psk<PskKey: traits::PskId<CURRENT_VERSION>>(
        &self,
        psk_id: &PskKey,
    ) -> Result<(), Self::Error> {
        let storable = StorablePskIdRef(psk_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete(&mut **connection);
        block_async_in_place(task)
    }

    fn write_application_export_tree<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        ApplicationExportTree: traits::ApplicationExportTree<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        application_export_tree: &ApplicationExportTree,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupDataRef(application_export_tree);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store(
            &mut **connection,
            group_id,
            GroupDataType::ApplicationExportTree,
        );
        block_async_in_place(task)
    }

    fn application_export_tree<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        ApplicationExportTree: traits::ApplicationExportTree<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Option<ApplicationExportTree>, Self::Error> {
        let mut connection = self.connection.borrow_mut();
        let task = StorableGroupData::load(
            &mut **connection,
            group_id,
            GroupDataType::ApplicationExportTree,
        );
        block_async_in_place(task)
    }

    fn delete_application_export_tree<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        ApplicationExportTree: traits::ApplicationExportTree<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task =
            storable.delete_group_data(&mut **connection, GroupDataType::ApplicationExportTree);
        block_async_in_place(task)
    }

    fn write_vc_derivation_epoch_state<
        EpochId: traits::VcEpochId<CURRENT_VERSION>,
        VcDerivationEpochState: traits::VcDerivationEpochState<CURRENT_VERSION>,
    >(
        &self,
        epoch_id: &EpochId,
        vc_derivation_epoch_state: &VcDerivationEpochState,
    ) -> Result<(), Self::Error> {
        let storable = StorableVcSecretRef(vc_derivation_epoch_state);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store_vc_emulation_group_secret(
            &mut **connection,
            epoch_id,
            StorableVcSecretType::EmulationEpochState,
        );
        block_async_in_place(task)
    }

    fn vc_derivation_epoch_state<
        EpochId: traits::VcEpochId<CURRENT_VERSION>,
        VcDerivationEpochState: traits::VcDerivationEpochState<CURRENT_VERSION>,
    >(
        &self,
        epoch_id: &EpochId,
    ) -> Result<Option<VcDerivationEpochState>, Self::Error> {
        let storable = StorableVcEpochIdRef(epoch_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.load_vc_emulation_group_secret(
            &mut **connection,
            StorableVcSecretType::EmulationEpochState,
        );
        block_async_in_place(task)
    }

    fn write_vc_emulation_binding<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        EpochKey: traits::EpochKey<CURRENT_VERSION>,
        EpochId: traits::VcEpochId<CURRENT_VERSION>,
        VcEmulationBinding: traits::VcEmulationBinding<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        group_epoch: &EpochKey,
        epoch_id: &EpochId,
        binding: &VcEmulationBinding,
    ) -> Result<(), Self::Error> {
        let storable = StorableEmulationBindingRef(binding);
        let mut connection = self.connection.borrow_mut();
        let task =
            storable.store_vc_emulation_binding(&mut **connection, group_id, group_epoch, epoch_id);
        block_async_in_place(task)
    }

    fn vc_emulation_binding<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        EpochKey: traits::EpochKey<CURRENT_VERSION>,
        VcEmulationBinding: traits::VcEmulationBinding<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        group_epoch: &EpochKey,
    ) -> Result<Option<VcEmulationBinding>, Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.load_vc_emulation_binding(&mut **connection, group_epoch);
        block_async_in_place(task)
    }

    fn vc_emulation_bindings<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        VcEmulationBinding: traits::VcEmulationBinding<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Vec<VcEmulationBinding>, Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.load_vc_emulation_bindings(&mut **connection);
        block_async_in_place(task)
    }

    fn delete_vc_emulation_bindings<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        EpochKey: traits::EpochKey<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        group_epochs: &[EpochKey],
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_vc_emulation_bindings(&mut connection, group_epochs);
        block_async_in_place(task)
    }

    fn delete_all_vc_emulation_bindings<GroupId: traits::GroupId<CURRENT_VERSION>>(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_all_vc_emulation_bindings(&mut **connection);
        block_async_in_place(task)
    }

    fn write_vc_derivation_epoch_log_entry<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        EpochId: traits::VcEpochId<CURRENT_VERSION>,
        VcDerivationEpochLogEntry: traits::VcDerivationEpochLogEntry<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        epoch_id: &EpochId,
        entry: &VcDerivationEpochLogEntry,
    ) -> Result<(), Self::Error> {
        let storable = StorableVcDerivationEpochLogEntryRef(entry);
        let mut connection = self.connection.borrow_mut();
        let task =
            storable.store_vc_derivation_epoch_log_entry(&mut **connection, group_id, epoch_id);
        block_async_in_place(task)
    }

    fn vc_derivation_epoch_log_entries<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        VcDerivationEpochLogEntry: traits::VcDerivationEpochLogEntry<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
    ) -> Result<Vec<VcDerivationEpochLogEntry>, Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.load_vc_derivation_epoch_log_entries(&mut **connection);
        block_async_in_place(task)
    }

    fn delete_vc_derivation_epoch_log_entries<
        GroupId: traits::GroupId<CURRENT_VERSION>,
        EpochId: traits::VcEpochId<CURRENT_VERSION>,
    >(
        &self,
        group_id: &GroupId,
        epoch_ids: &[EpochId],
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_vc_derivation_epoch_log_entries(&mut connection, epoch_ids);
        block_async_in_place(task)
    }

    fn delete_vc_derivation_epoch_log<GroupId: traits::GroupId<CURRENT_VERSION>>(
        &self,
        group_id: &GroupId,
    ) -> Result<(), Self::Error> {
        let storable = StorableGroupIdRef(group_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_vc_derivation_epoch_log(&mut **connection);
        block_async_in_place(task)
    }

    fn write_vc_operation_tree<
        EpochId: traits::VcEpochId<CURRENT_VERSION>,
        VcOperationTree: traits::VcOperationTree<CURRENT_VERSION>,
    >(
        &self,
        epoch_id: &EpochId,
        vc_operation_tree: &VcOperationTree,
    ) -> Result<(), Self::Error> {
        let storable = StorableOperationTreeRef(vc_operation_tree);
        let mut connection = self.connection.borrow_mut();
        let task = storable.store_vc_operation_tree(&mut **connection, epoch_id);
        block_async_in_place(task)
    }

    fn vc_operation_tree<
        EpochId: traits::VcEpochId<CURRENT_VERSION>,
        VcOperationTree: traits::VcOperationTree<CURRENT_VERSION>,
    >(
        &self,
        epoch_id: &EpochId,
    ) -> Result<Option<VcOperationTree>, Self::Error> {
        let storable = StorableVcEpochIdRef(epoch_id);
        let mut connection = self.connection.borrow_mut();
        let task = storable.load_vc_operation_tree(&mut **connection);
        block_async_in_place(task)
    }

    fn write_retained_key_package_material_batch<
        EpochId: traits::VcEpochId<CURRENT_VERSION>,
        VcOperationTree: traits::VcOperationTree<CURRENT_VERSION>,
        KeyPackageRef: traits::HashReference<CURRENT_VERSION>,
        RetainedKeyPackageMaterial: traits::RetainedKeyPackageMaterial<CURRENT_VERSION>,
    >(
        &self,
        epoch_id: &EpochId,
        operation_tree: &VcOperationTree,
        materials: &[(KeyPackageRef, RetainedKeyPackageMaterial)],
    ) -> Result<(), Self::Error> {
        // The application should call this within a transaction so the advanced
        // tree and all materials are written together and roll back together on
        // error, leaving the tree unadvanced.
        let mut connection = self.connection.borrow_mut();
        let task = async {
            StorableOperationTreeRef(operation_tree)
                .store_vc_operation_tree(&mut **connection, epoch_id)
                .await?;
            for (hash_ref, record) in materials {
                StorableRetainedKeyPackageMaterialRef(record)
                    .store_retained_key_package_material(&mut **connection, epoch_id, hash_ref)
                    .await?;
            }
            Ok(())
        };
        block_async_in_place(task)
    }

    fn retained_key_package_material<
        KeyPackageRef: traits::HashReference<CURRENT_VERSION>,
        RetainedKeyPackageMaterial: traits::RetainedKeyPackageMaterial<CURRENT_VERSION>,
    >(
        &self,
        hash_ref: &KeyPackageRef,
    ) -> Result<Option<RetainedKeyPackageMaterial>, Self::Error> {
        let storable = StorableHashRef(hash_ref);
        let mut connection = self.connection.borrow_mut();
        let task = storable.load_retained_key_package_material(&mut **connection);
        block_async_in_place(task)
    }

    fn delete_unreferenced_vc_derivation_epoch_states<
        EpochId: traits::VcEpochId<CURRENT_VERSION>,
    >(
        &self,
    ) -> Result<Vec<EpochId>, Self::Error> {
        // NB: Call this within a transaction so the reference checks and the
        // deletions apply atomically and a reference stored concurrently
        // cannot be orphaned.
        let mut connection = self.connection.borrow_mut();
        let task = sweep_unreferenced_vc_derivation_epoch_states(&mut connection);
        block_async_in_place(task)
    }

    fn delete_retained_key_package_material<
        KeyPackageRef: traits::HashReference<CURRENT_VERSION>,
    >(
        &self,
        hash_ref: &KeyPackageRef,
    ) -> Result<(), Self::Error> {
        let storable = StorableHashRef(hash_ref);
        let mut connection = self.connection.borrow_mut();
        let task = storable.delete_retained_key_package_material(&mut **connection);
        block_async_in_place(task)
    }
}

impl<T: Key<CURRENT_VERSION>> Type<Sqlite> for KeyRefWrapper<'_, T> {
    fn type_info() -> SqliteTypeInfo {
        <Vec<u8> as Type<Sqlite>>::type_info()
    }
}

impl<'q, T: Key<CURRENT_VERSION>> Encode<'q, Sqlite> for KeyRefWrapper<'_, T> {
    fn encode_by_ref(
        &self,
        buf: &mut <Sqlite as sqlx::Database>::ArgumentBuffer,
    ) -> Result<sqlx::encode::IsNull, sqlx::error::BoxDynError> {
        let key_bytes = PersistenceCodec::to_vec(&self.0)?;
        Encode::<Sqlite>::encode(key_bytes, buf)
    }
}

impl<T: Entity<CURRENT_VERSION>> Type<Sqlite> for EntityRefWrapper<'_, T> {
    fn type_info() -> <Sqlite as Database>::TypeInfo {
        <Vec<u8> as Type<Sqlite>>::type_info()
    }
}

impl<T: Entity<CURRENT_VERSION>> Encode<'_, Sqlite> for EntityRefWrapper<'_, T> {
    fn encode_by_ref(
        &self,
        buf: &mut <Sqlite as Database>::ArgumentBuffer,
    ) -> Result<IsNull, BoxDynError> {
        let entity_bytes = PersistenceCodec::to_vec(&self.0)?;
        Encode::<Sqlite>::encode(entity_bytes, buf)
    }
}

impl<GroupData: Entity<CURRENT_VERSION>> StorableGroupDataRef<'_, GroupData> {
    pub(super) async fn store<GroupId: Key<CURRENT_VERSION>>(
        &self,
        executor: impl SqliteExecutor<'_>,
        group_id: &GroupId,
        data_type: GroupDataType,
    ) -> sqlx::Result<()> {
        let group_id = KeyRefWrapper(group_id);
        let group_data = EntityRefWrapper(self.0);
        query!(
            "INSERT OR REPLACE INTO group_data (group_id, data_type, group_data) VALUES (?, ?, ?)",
            group_id,
            data_type,
            group_data,
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

impl<SignatureKeyPairs: Entity<CURRENT_VERSION>>
    StorableSignatureKeyPairsRef<'_, SignatureKeyPairs>
{
    async fn store<SignaturePublicKey: Key<CURRENT_VERSION>>(
        &self,
        executor: impl SqliteExecutor<'_>,
        public_key: &SignaturePublicKey,
    ) -> sqlx::Result<()> {
        let public_key = KeyRefWrapper(public_key);
        let signature_key = EntityRefWrapper(self.0);
        query!(
            "INSERT INTO signature_key (public_key, signature_key) VALUES (?1, ?2)",
            public_key,
            signature_key
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

impl<LeafNode: Entity<CURRENT_VERSION>> StorableLeafNodeRef<'_, LeafNode> {
    async fn store<GroupId: Key<CURRENT_VERSION>>(
        &self,
        executor: impl SqliteExecutor<'_>,
        group_id: &GroupId,
    ) -> sqlx::Result<()> {
        let group_id = KeyRefWrapper(group_id);
        let entity = EntityRefWrapper(self.0);
        query!(
            "INSERT INTO own_leaf_node (group_id, leaf_node) VALUES (?1, ?2)",
            group_id,
            entity,
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

impl<T: Entity<CURRENT_VERSION>> Type<Sqlite> for EntitySliceWrapper<'_, T> {
    fn type_info() -> <Sqlite as Database>::TypeInfo {
        <Vec<u8> as Type<Sqlite>>::type_info()
    }
}

impl<T: Entity<CURRENT_VERSION>> Encode<'_, Sqlite> for EntitySliceWrapper<'_, T> {
    fn encode_by_ref(
        &self,
        buf: &mut <Sqlite as Database>::ArgumentBuffer,
    ) -> Result<IsNull, BoxDynError> {
        let entity_bytes = PersistenceCodec::to_vec(&self.0)?;
        Encode::<Sqlite>::encode(entity_bytes, buf)
    }
}

impl<KeyPackage: Entity<CURRENT_VERSION>> StorableKeyPackageRef<'_, KeyPackage> {
    async fn store<KeyPackageRef: Key<CURRENT_VERSION>>(
        &self,
        executor: impl SqliteExecutor<'_>,
        key_package_ref: &KeyPackageRef,
    ) -> sqlx::Result<()> {
        let key_package_ref = KeyRefWrapper(key_package_ref);
        let key_package = EntityRefWrapper(self.0);
        query!(
            "INSERT INTO key_package (key_package_ref, key_package) VALUES (?1, ?2)",
            key_package_ref,
            key_package,
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

impl<EpochKeyPairs: Entity<CURRENT_VERSION>> StorableEpochKeyPairsRef<'_, EpochKeyPairs> {
    async fn store<GroupId: Key<CURRENT_VERSION>, EpochKey: Key<CURRENT_VERSION>>(
        &self,
        executor: impl SqliteExecutor<'_>,
        group_id: &GroupId,
        epoch_id: &EpochKey,
        leaf_index: u32,
    ) -> sqlx::Result<()> {
        let group_id = KeyRefWrapper(group_id);
        let epoch_id = KeyRefWrapper(epoch_id);
        let entity = EntitySliceWrapper(self.0);
        query!(
            "INSERT INTO epoch_key_pairs (group_id, epoch_id, leaf_index, key_pairs)
            VALUES (?1, ?2, ?3, ?4)",
            group_id,
            epoch_id,
            leaf_index,
            entity,
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

impl<PskBundle: Entity<CURRENT_VERSION>> StorablePskBundleRef<'_, PskBundle> {
    async fn store<PskId: Key<CURRENT_VERSION>>(
        &self,
        executor: impl SqliteExecutor<'_>,
        psk_id: &PskId,
    ) -> sqlx::Result<()> {
        let psk_id = KeyRefWrapper(psk_id);
        let psk_bundle = EntityRefWrapper(self.0);
        query!(
            "INSERT OR REPLACE INTO psk (psk_id, psk_bundle) VALUES (?1, ?2)",
            psk_id,
            psk_bundle,
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

impl<T: Entity<CURRENT_VERSION>> Type<Sqlite> for EntityWrapper<T> {
    fn type_info() -> <Sqlite as Database>::TypeInfo {
        <Vec<u8> as Type<Sqlite>>::type_info()
    }
}

impl<T: Entity<CURRENT_VERSION>> Decode<'_, Sqlite> for EntityWrapper<T> {
    fn decode(value: <Sqlite as Database>::ValueRef<'_>) -> Result<Self, BoxDynError> {
        let bytes: &[u8] = Decode::<Sqlite>::decode(value)?;
        let entity = PersistenceCodec::from_slice(bytes)?;
        Ok(Self(entity))
    }
}

impl<GroupData: Entity<CURRENT_VERSION>> StorableGroupData<GroupData> {
    async fn load<GroupId: Key<CURRENT_VERSION>>(
        executor: impl SqliteExecutor<'_>,
        group_id: &GroupId,
        data_type: GroupDataType,
    ) -> sqlx::Result<Option<GroupData>> {
        sqlx::query("SELECT group_data FROM group_data WHERE group_id = ? AND data_type = ?")
            .bind(KeyRefWrapper(group_id))
            .bind(data_type)
            .fetch_optional(executor)
            .await?
            .map(|row| {
                let EntityWrapper(group_data) = row.try_get(0)?;
                Ok(group_data)
            })
            .transpose()
    }
}

impl<Proposal: Entity<CURRENT_VERSION>, ProposalRef: Entity<CURRENT_VERSION>>
    StorableProposalRef<'_, Proposal, ProposalRef>
{
    async fn store<GroupId: Key<CURRENT_VERSION>>(
        &self,
        executor: impl SqliteExecutor<'_>,
        group_id: &GroupId,
    ) -> sqlx::Result<()> {
        let group_id = KeyRefWrapper(group_id);
        let proposal_ref = EntityRefWrapper(self.0);
        let proposal = EntityRefWrapper(self.1);
        // Insert or ignore: if the proposal ref matches, the content matches as
        // well, so re-queuing the same proposal is a no-op.
        query!(
            "INSERT OR IGNORE INTO proposal (group_id, proposal_ref, proposal) VALUES (?1, ?2, ?3)",
            group_id,
            proposal_ref,
            proposal
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

impl<LeafNode: Entity<CURRENT_VERSION>> StorableLeafNode<LeafNode> {
    async fn load<GroupId: Key<CURRENT_VERSION>>(
        executor: impl SqliteExecutor<'_>,
        group_id: &GroupId,
    ) -> sqlx::Result<Vec<LeafNode>> {
        sqlx::query("SELECT leaf_node FROM own_leaf_node WHERE group_id = ?")
            .bind(KeyRefWrapper(group_id))
            .fetch(executor)
            .map(|row| {
                let EntityWrapper(leaf_node) = row?.try_get(0)?;
                Ok(leaf_node)
            })
            .collect()
            .await
    }
}

impl<Proposal: Entity<CURRENT_VERSION>, ProposalRef: Entity<CURRENT_VERSION>>
    StorableProposal<Proposal, ProposalRef>
{
    async fn load<GroupId: Key<CURRENT_VERSION>>(
        executor: impl SqliteExecutor<'_>,
        group_id: &GroupId,
    ) -> sqlx::Result<Vec<(ProposalRef, Proposal)>> {
        sqlx::query("SELECT proposal_ref, proposal FROM proposal WHERE group_id = ?1")
            .bind(KeyRefWrapper(group_id))
            .fetch(executor)
            .map(|row| {
                let row = row?;
                let EntityWrapper(proposal_ref) = row.try_get(0)?;
                let EntityWrapper(proposal) = row.try_get(1)?;
                Ok((proposal_ref, proposal))
            })
            .collect()
            .await
    }

    async fn load_refs<GroupId: Key<CURRENT_VERSION>>(
        executor: impl SqliteExecutor<'_>,
        group_id: &GroupId,
    ) -> sqlx::Result<Vec<ProposalRef>> {
        sqlx::query("SELECT proposal_ref FROM proposal WHERE group_id = ?1")
            .bind(KeyRefWrapper(group_id))
            .fetch(executor)
            .map(|row| {
                let EntityWrapper(proposal_ref) = row?.try_get(0)?;
                Ok(proposal_ref)
            })
            .collect()
            .await
    }
}

impl<SignatureKeyPairs: Entity<CURRENT_VERSION>> StorableSignatureKeyPairs<SignatureKeyPairs> {
    async fn load<SignaturePublicKey: SignaturePublicKeyTrait<CURRENT_VERSION>>(
        executor: impl SqliteExecutor<'_>,
        public_key: &SignaturePublicKey,
    ) -> sqlx::Result<Option<SignatureKeyPairs>> {
        sqlx::query("SELECT signature_key FROM signature_key WHERE public_key = ?1")
            .bind(KeyRefWrapper(public_key))
            .fetch_optional(executor)
            .await?
            .map(|row| {
                let EntityWrapper(signature_key) = row.try_get(0)?;
                Ok(signature_key)
            })
            .transpose()
    }
}

impl<EncryptionKeyPair: Entity<CURRENT_VERSION>> StorableEncryptionKeyPair<EncryptionKeyPair> {
    async fn load<EncryptionKey: Key<CURRENT_VERSION>>(
        executor: impl SqliteExecutor<'_>,
        public_key: &EncryptionKey,
    ) -> sqlx::Result<Option<EncryptionKeyPair>> {
        sqlx::query("SELECT key_pair FROM encryption_key WHERE public_key = ?1")
            .bind(KeyRefWrapper(public_key))
            .fetch_optional(executor)
            .await?
            .map(|row| {
                let EntityWrapper(encryption_key_pair) = row.try_get(0)?;
                Ok(encryption_key_pair)
            })
            .transpose()
    }
}

impl<EncryptionKeyPair: Entity<CURRENT_VERSION>>
    StorableEncryptionKeyPairRef<'_, EncryptionKeyPair>
{
    async fn store<EncryptionKey: Key<CURRENT_VERSION>>(
        &self,
        executor: impl SqliteExecutor<'_>,
        public_key: &EncryptionKey,
    ) -> sqlx::Result<()> {
        let public_key = KeyRefWrapper(public_key);
        let key_pair = EntityRefWrapper(self.0);
        query!(
            "INSERT INTO encryption_key (public_key, key_pair) VALUES (?1, ?2)",
            public_key,
            key_pair
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

impl<EpochKeyPairs: Entity<CURRENT_VERSION>> StorableEpochKeyPairs<EpochKeyPairs> {
    async fn load<GroupId: Key<CURRENT_VERSION>, EpochKey: Key<CURRENT_VERSION>>(
        executor: impl SqliteExecutor<'_>,
        group_id: &GroupId,
        epoch_id: &EpochKey,
        leaf_index: u32,
    ) -> sqlx::Result<Vec<EpochKeyPairs>> {
        let group_id = KeyRefWrapper(group_id);
        let epoch_id = KeyRefWrapper(epoch_id);
        sqlx::query(
            "SELECT key_pairs FROM epoch_key_pairs
            WHERE group_id = ?1 AND epoch_id = ?2 AND leaf_index = ?3",
        )
        .bind(group_id)
        .bind(epoch_id)
        .bind(leaf_index)
        .fetch_optional(executor)
        .await?
        .map(|row| {
            let EntityVecWrapper(key_pairs) = row.try_get(0)?;
            Ok(key_pairs)
        })
        .transpose()
        .map(|res| res.unwrap_or_default())
    }
}

impl<T: Entity<CURRENT_VERSION>> Type<Sqlite> for EntityVecWrapper<T> {
    fn type_info() -> <Sqlite as Database>::TypeInfo {
        <Vec<u8> as Type<Sqlite>>::type_info()
    }
}

impl<T: Entity<CURRENT_VERSION>> Decode<'_, Sqlite> for EntityVecWrapper<T> {
    fn decode(value: <Sqlite as Database>::ValueRef<'_>) -> Result<Self, BoxDynError> {
        let bytes: &[u8] = Decode::<Sqlite>::decode(value)?;
        let entities = PersistenceCodec::from_slice(bytes)?;
        Ok(Self(entities))
    }
}

impl<KeyPackage: Entity<CURRENT_VERSION>> StorableKeyPackage<KeyPackage> {
    async fn load<KeyPackageRef: Key<CURRENT_VERSION>>(
        executor: impl SqliteExecutor<'_>,
        key_package_ref: &KeyPackageRef,
    ) -> sqlx::Result<Option<KeyPackage>> {
        sqlx::query("SELECT key_package FROM key_package WHERE key_package_ref = ?1")
            .bind(KeyRefWrapper(key_package_ref))
            .fetch_optional(executor)
            .await?
            .map(|row| {
                let EntityWrapper(key_package) = row.try_get(0)?;
                Ok(key_package)
            })
            .transpose()
    }
}

impl<PskBundle: Entity<CURRENT_VERSION>> StorablePskBundle<PskBundle> {
    async fn load<PskId: Key<CURRENT_VERSION>>(
        executor: impl SqliteExecutor<'_>,
        psk_id: &PskId,
    ) -> sqlx::Result<Option<PskBundle>> {
        sqlx::query("SELECT psk_bundle FROM psk WHERE psk_id = ?1")
            .bind(KeyRefWrapper(psk_id))
            .fetch_optional(executor)
            .await?
            .map(|row| {
                let EntityWrapper(psk) = row.try_get(0)?;
                Ok(psk)
            })
            .transpose()
    }
}

impl<GroupId: Key<CURRENT_VERSION>> StorableGroupIdRef<'_, GroupId> {
    async fn delete_all_proposals(&self, executor: impl SqliteExecutor<'_>) -> sqlx::Result<()> {
        let group_id = KeyRefWrapper(self.0);
        query!("DELETE FROM proposal WHERE group_id = ?1", group_id)
            .execute(executor)
            .await?;
        Ok(())
    }

    async fn delete_proposal<ProposalRef: ProposalRefTrait<CURRENT_VERSION>>(
        &self,
        executor: impl SqliteExecutor<'_>,
        proposal_ref: &ProposalRef,
    ) -> sqlx::Result<()> {
        let group_id = KeyRefWrapper(self.0);
        let proposal_ref = KeyRefWrapper(proposal_ref);
        query!(
            "DELETE FROM proposal WHERE group_id = ?1 AND proposal_ref = ?2",
            group_id,
            proposal_ref,
        )
        .execute(executor)
        .await?;
        Ok(())
    }

    async fn delete_leaf_nodes(&self, executor: impl SqliteExecutor<'_>) -> sqlx::Result<()> {
        let group_id = KeyRefWrapper(self.0);
        query!("DELETE FROM own_leaf_node WHERE group_id = ?1", group_id)
            .execute(executor)
            .await?;
        Ok(())
    }

    async fn delete_group_data(
        &self,
        executor: impl SqliteExecutor<'_>,
        data_type: GroupDataType,
    ) -> sqlx::Result<()> {
        let group_id = KeyRefWrapper(self.0);
        query!(
            "DELETE FROM group_data WHERE group_id = ? AND data_type = ?",
            group_id,
            data_type
        )
        .execute(executor)
        .await?;
        Ok(())
    }

    async fn delete_epoch_key_pair<EpochKey: Key<CURRENT_VERSION>>(
        &self,
        executor: impl SqliteExecutor<'_>,
        epoch_key: &EpochKey,
        leaf_index: u32,
    ) -> sqlx::Result<()> {
        let group_id = KeyRefWrapper(self.0);
        let epoch_key = KeyRefWrapper(epoch_key);
        query!(
            "DELETE FROM epoch_key_pairs WHERE group_id = ? AND epoch_id = ? AND leaf_index = ?",
            group_id,
            epoch_key,
            leaf_index,
        )
        .execute(executor)
        .await?;
        Ok(())
    }

    async fn delete_all_epoch_key_pairs(
        &self,
        executor: impl SqliteExecutor<'_>,
    ) -> sqlx::Result<()> {
        query!(
            "DELETE FROM epoch_key_pairs WHERE group_id = ?1",
            KeyRefWrapper(self.0)
        )
        .execute(executor)
        .await?;
        Ok(())
    }

    pub(super) async fn load_vc_emulation_binding<
        EpochKey: Key<CURRENT_VERSION>,
        VcEmulationBinding: Entity<CURRENT_VERSION>,
    >(
        &self,
        executor: impl SqliteExecutor<'_>,
        group_epoch: &EpochKey,
    ) -> sqlx::Result<Option<VcEmulationBinding>> {
        sqlx::query(
            "SELECT binding FROM vc_emulation_binding
                WHERE group_id = ?1 AND group_epoch = ?2",
        )
        .bind(KeyRefWrapper(self.0))
        .bind(KeyRefWrapper(group_epoch))
        .fetch_optional(executor)
        .await?
        .map(|row| {
            let EntityWrapper(binding) = row.try_get(0)?;
            Ok(binding)
        })
        .transpose()
    }

    pub(super) async fn load_vc_emulation_bindings<VcEmulationBinding: Entity<CURRENT_VERSION>>(
        &self,
        executor: impl SqliteExecutor<'_>,
    ) -> sqlx::Result<Vec<VcEmulationBinding>> {
        sqlx::query("SELECT binding FROM vc_emulation_binding WHERE group_id = ?1")
            .bind(KeyRefWrapper(self.0))
            .fetch_all(executor)
            .await?
            .into_iter()
            .map(|row| {
                let EntityWrapper(binding) = row.try_get(0)?;
                Ok(binding)
            })
            .collect()
    }

    pub(super) async fn delete_vc_emulation_bindings<EpochKey: Key<CURRENT_VERSION>>(
        &self,
        executor: &mut SqliteConnection,
        group_epochs: &[EpochKey],
    ) -> sqlx::Result<()> {
        let group_id = KeyRefWrapper(self.0);
        for group_epoch in group_epochs {
            query!(
                "DELETE FROM vc_emulation_binding WHERE group_id = ?1 AND group_epoch = ?2",
                group_id,
                KeyRefWrapper(group_epoch),
            )
            .execute(&mut *executor)
            .await?;
        }
        Ok(())
    }

    pub(super) async fn delete_all_vc_emulation_bindings(
        &self,
        executor: impl SqliteExecutor<'_>,
    ) -> sqlx::Result<()> {
        let group_id = KeyRefWrapper(self.0);
        query!(
            "DELETE FROM vc_emulation_binding WHERE group_id = ?1",
            group_id,
        )
        .execute(executor)
        .await?;
        Ok(())
    }

    pub(super) async fn load_vc_derivation_epoch_log_entries<
        VcDerivationEpochLogEntry: Entity<CURRENT_VERSION>,
    >(
        &self,
        executor: impl SqliteExecutor<'_>,
    ) -> sqlx::Result<Vec<VcDerivationEpochLogEntry>> {
        sqlx::query("SELECT entry FROM vc_derivation_epoch_log_entry WHERE group_id = ?1")
            .bind(KeyRefWrapper(self.0))
            .fetch_all(executor)
            .await?
            .into_iter()
            .map(|row| {
                let EntityWrapper(entry) = row.try_get(0)?;
                Ok(entry)
            })
            .collect()
    }

    pub(super) async fn delete_vc_derivation_epoch_log_entries<EpochId: Key<CURRENT_VERSION>>(
        &self,
        executor: &mut SqliteConnection,
        epoch_ids: &[EpochId],
    ) -> sqlx::Result<()> {
        let group_id = KeyRefWrapper(self.0);
        for epoch_id in epoch_ids {
            query!(
                "DELETE FROM vc_derivation_epoch_log_entry
                    WHERE group_id = ?1 AND epoch_id = ?2",
                group_id,
                KeyRefWrapper(epoch_id),
            )
            .execute(&mut *executor)
            .await?;
        }
        Ok(())
    }

    pub(super) async fn delete_vc_derivation_epoch_log(
        &self,
        executor: impl SqliteExecutor<'_>,
    ) -> sqlx::Result<()> {
        let group_id = KeyRefWrapper(self.0);
        query!(
            "DELETE FROM vc_derivation_epoch_log_entry WHERE group_id = ?1",
            group_id,
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

impl<SignaturePublicKey: Key<CURRENT_VERSION>>
    StorableSignaturePublicKeyRef<'_, SignaturePublicKey>
{
    async fn delete(&self, executor: impl SqliteExecutor<'_>) -> sqlx::Result<()> {
        let public_key = KeyRefWrapper(self.0);
        query!(
            "DELETE FROM signature_key WHERE public_key = ?1",
            public_key
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

impl<EncryptionPublicKey: Key<CURRENT_VERSION>>
    StorableEncryptionPublicKeyRef<'_, EncryptionPublicKey>
{
    async fn delete(&self, executor: impl SqliteExecutor<'_>) -> sqlx::Result<()> {
        let public_key = KeyRefWrapper(self.0);
        query!(
            "DELETE FROM encryption_key WHERE public_key = ?1",
            public_key
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

impl<KeyPackageRef: Key<CURRENT_VERSION>> StorableHashRef<'_, KeyPackageRef> {
    async fn delete_key_package(&self, executor: impl SqliteExecutor<'_>) -> sqlx::Result<()> {
        let hash_ref = KeyRefWrapper(self.0);
        query!(
            "DELETE FROM key_package WHERE key_package_ref = ?1",
            hash_ref,
        )
        .execute(executor)
        .await?;
        Ok(())
    }

    pub(super) async fn load_retained_key_package_material<
        RetainedKeyPackageMaterial: Entity<CURRENT_VERSION>,
    >(
        &self,
        executor: impl SqliteExecutor<'_>,
    ) -> sqlx::Result<Option<RetainedKeyPackageMaterial>> {
        sqlx::query(
            "SELECT record
                FROM vc_retained_key_package_material
                WHERE key_package_ref = ?1",
        )
        .bind(KeyRefWrapper(self.0))
        .fetch_optional(executor)
        .await?
        .map(|row| {
            let EntityWrapper(record) = row.try_get(0)?;
            Ok(record)
        })
        .transpose()
    }

    pub(super) async fn delete_retained_key_package_material(
        &self,
        executor: impl SqliteExecutor<'_>,
    ) -> sqlx::Result<()> {
        let key_package_ref = KeyRefWrapper(self.0);
        query!(
            "DELETE FROM vc_retained_key_package_material WHERE key_package_ref = ?1",
            key_package_ref
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

impl<PskId: Key<CURRENT_VERSION>> StorablePskIdRef<'_, PskId> {
    async fn delete(&self, executor: impl SqliteExecutor<'_>) -> sqlx::Result<()> {
        let psks_id = KeyRefWrapper(self.0);
        query!("DELETE FROM psk WHERE psk_id = ?1", psks_id)
            .execute(executor)
            .await?;
        Ok(())
    }
}

impl<VcSecret: Entity<CURRENT_VERSION>> StorableVcSecretRef<'_, VcSecret> {
    pub(super) async fn store_vc_emulation_group_secret<EpochId: Key<CURRENT_VERSION>>(
        &self,
        executor: impl SqliteExecutor<'_>,
        epoch_id: &EpochId,
        secret_type: StorableVcSecretType,
    ) -> sqlx::Result<()> {
        let epoch_id = KeyRefWrapper(epoch_id);
        let vc_secret = EntityRefWrapper(self.0);
        query!(
            "INSERT INTO vc_emulation_group_secret
                (epoch_id, secret_type, vc_secret)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(epoch_id, secret_type) DO UPDATE SET
                vc_secret = excluded.vc_secret",
            epoch_id,
            secret_type,
            vc_secret,
        )
        .execute(executor)
        .await?;

        Ok(())
    }
}

impl<VcEpochId: Key<CURRENT_VERSION>> StorableVcEpochIdRef<'_, VcEpochId> {
    pub(super) async fn load_vc_emulation_group_secret<VcSecret: Entity<CURRENT_VERSION>>(
        &self,
        executor: impl SqliteExecutor<'_>,
        secret_type: StorableVcSecretType,
    ) -> sqlx::Result<Option<VcSecret>> {
        sqlx::query(
            "SELECT vc_secret
                FROM vc_emulation_group_secret
                WHERE epoch_id = ?1 AND secret_type = ?2",
        )
        .bind(KeyRefWrapper(self.0))
        .bind(secret_type)
        .fetch_optional(executor)
        .await?
        .map(|row| {
            let EntityWrapper(secret) = row.try_get(0)?;
            Ok(secret)
        })
        .transpose()
    }

    pub(super) async fn load_vc_operation_tree<VcOperationTree: Entity<CURRENT_VERSION>>(
        &self,
        executor: impl SqliteExecutor<'_>,
    ) -> sqlx::Result<Option<VcOperationTree>> {
        sqlx::query(
            "SELECT operation_tree
                FROM vc_operation_tree
                WHERE epoch_id = ?1",
        )
        .bind(KeyRefWrapper(self.0))
        .fetch_optional(executor)
        .await?
        .map(|row| {
            let EntityWrapper(tree) = row.try_get(0)?;
            Ok(tree)
        })
        .transpose()
    }
}

impl<'a, VcEmulationBinding: Entity<CURRENT_VERSION>>
    StorableEmulationBindingRef<'a, VcEmulationBinding>
{
    pub(super) async fn store_vc_emulation_binding<
        GroupId: Key<CURRENT_VERSION>,
        EpochKey: Key<CURRENT_VERSION>,
        EpochId: Key<CURRENT_VERSION>,
    >(
        &self,
        executor: impl SqliteExecutor<'_>,
        group_id: &GroupId,
        group_epoch: &EpochKey,
        epoch_id: &EpochId,
    ) -> sqlx::Result<()> {
        query!(
            "INSERT INTO vc_emulation_binding(group_id, group_epoch, epoch_id, binding)
            VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT(group_id, group_epoch) DO UPDATE SET
                epoch_id = excluded.epoch_id,
                binding = excluded.binding",
            KeyRefWrapper(group_id),
            KeyRefWrapper(group_epoch),
            KeyRefWrapper(epoch_id),
            EntityRefWrapper(self.0),
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

impl<'a, VcDerivationEpochLogEntry: Entity<CURRENT_VERSION>>
    StorableVcDerivationEpochLogEntryRef<'a, VcDerivationEpochLogEntry>
{
    pub(super) async fn store_vc_derivation_epoch_log_entry<
        GroupId: Key<CURRENT_VERSION>,
        EpochId: Key<CURRENT_VERSION>,
    >(
        &self,
        executor: impl SqliteExecutor<'_>,
        group_id: &GroupId,
        epoch_id: &EpochId,
    ) -> sqlx::Result<()> {
        query!(
            "INSERT INTO vc_derivation_epoch_log_entry(group_id, epoch_id, entry)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(group_id, epoch_id) DO UPDATE SET
                entry = excluded.entry",
            KeyRefWrapper(group_id),
            KeyRefWrapper(epoch_id),
            EntityRefWrapper(self.0),
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

/// Deletes the stored MLS state of a group without decoding it. Covers the
/// same rows as `MlsGroup::delete`, for state that no longer decodes.
pub(crate) async fn purge_group_state<GroupId: traits::GroupId<CURRENT_VERSION>>(
    connection: &mut SqliteConnection,
    group_id: &GroupId,
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM group_data WHERE group_id = ?1",
        KeyRefWrapper(group_id)
    )
    .execute(&mut *connection)
    .await?;
    let storable = StorableGroupIdRef(group_id);
    storable
        .delete_all_epoch_key_pairs(&mut *connection)
        .await?;
    storable.delete_all_proposals(&mut *connection).await?;
    storable.delete_leaf_nodes(&mut *connection).await?;
    storable
        .delete_all_vc_emulation_bindings(&mut *connection)
        .await?;
    storable
        .delete_vc_derivation_epoch_log(&mut *connection)
        .await?;
    sweep_unreferenced_vc_derivation_epoch_states::<EpochId>(connection).await?;
    Ok(())
}

/// Implements the sweep of
/// [`StorageProvider::delete_unreferenced_vc_derivation_epoch_states`].
///
/// Besides the references the trait names, a row in
/// `vc_derivation_epoch_legacy_hold` keeps an epoch until its `held_until`
/// has passed. The retention migration writes these rows for the epoch state
/// from before the derivation epoch log, see `groups::vc_epoch_retention`.
/// Expired rows are dropped along the way.
async fn sweep_unreferenced_vc_derivation_epoch_states<VcEpochId: Entity<CURRENT_VERSION>>(
    executor: &mut SqliteConnection,
) -> sqlx::Result<Vec<VcEpochId>> {
    let now = TimeStamp::now();
    query!(
        "DELETE FROM vc_derivation_epoch_legacy_hold WHERE held_until <= ?1",
        now,
    )
    .execute(&mut *executor)
    .await?;

    let epoch_states = query_scalar!(
        r#"DELETE FROM vc_emulation_group_secret
        WHERE secret_type = 'emulation_epoch_state'
            AND NOT EXISTS (
                SELECT 1 FROM vc_derivation_epoch_log_entry
                WHERE epoch_id = vc_emulation_group_secret.epoch_id
            )
            AND NOT EXISTS (
                SELECT 1 FROM vc_emulation_binding
                WHERE epoch_id = vc_emulation_group_secret.epoch_id
            )
            AND NOT EXISTS (
                SELECT 1 FROM vc_retained_key_package_material
                WHERE epoch_id = vc_emulation_group_secret.epoch_id
            )
            AND NOT EXISTS (
                SELECT 1 FROM vc_derivation_epoch_legacy_hold
                WHERE epoch_id = vc_emulation_group_secret.epoch_id
            )
        RETURNING epoch_id AS "epoch_id!: Vec<u8>""#
    )
    .fetch_all(&mut *executor)
    .await?;

    let operation_trees = query_scalar!(
        r#"DELETE FROM vc_operation_tree
        WHERE NOT EXISTS (
                SELECT 1 FROM vc_derivation_epoch_log_entry
                WHERE epoch_id = vc_operation_tree.epoch_id
            )
            AND NOT EXISTS (
                SELECT 1 FROM vc_emulation_binding
                WHERE epoch_id = vc_operation_tree.epoch_id
            )
            AND NOT EXISTS (
                SELECT 1 FROM vc_retained_key_package_material
                WHERE epoch_id = vc_operation_tree.epoch_id
            )
            AND NOT EXISTS (
                SELECT 1 FROM vc_derivation_epoch_legacy_hold
                WHERE epoch_id = vc_operation_tree.epoch_id
            )
        RETURNING epoch_id AS "epoch_id!: Vec<u8>""#
    )
    .fetch_all(&mut *executor)
    .await?;

    epoch_states
        .into_iter()
        .chain(operation_trees)
        .collect::<BTreeSet<_>>()
        .iter()
        .map(|epoch_id| {
            PersistenceCodec::from_slice(epoch_id)
                .map_err(|error| sqlx::Error::Decode(error.into()))
        })
        .collect()
}

impl<'a, VcOperationTree: Entity<CURRENT_VERSION>> StorableOperationTreeRef<'a, VcOperationTree> {
    pub(super) async fn store_vc_operation_tree<EpochId: VcEpochId<CURRENT_VERSION>>(
        &self,
        executor: impl SqliteExecutor<'_>,
        epoch_id: &EpochId,
    ) -> sqlx::Result<()> {
        query!(
            "INSERT INTO vc_operation_tree (epoch_id, operation_tree)
            VALUES (?1, ?2)
            ON CONFLICT(epoch_id) DO UPDATE SET
                operation_tree = excluded.operation_tree",
            KeyRefWrapper(epoch_id),
            EntityRefWrapper(self.0),
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

impl<RetainedKeyPackageMaterial: Entity<CURRENT_VERSION>>
    StorableRetainedKeyPackageMaterialRef<'_, RetainedKeyPackageMaterial>
{
    pub(super) async fn store_retained_key_package_material<
        EpochId: Key<CURRENT_VERSION>,
        KeyPackageRef: Key<CURRENT_VERSION>,
    >(
        &self,
        executor: impl SqliteExecutor<'_>,
        epoch_id: &EpochId,
        key_package_ref: &KeyPackageRef,
    ) -> sqlx::Result<()> {
        query!(
            "INSERT INTO vc_retained_key_package_material (key_package_ref, epoch_id, record)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(key_package_ref) DO UPDATE SET
                epoch_id = excluded.epoch_id,
                record = excluded.record",
            KeyRefWrapper(key_package_ref),
            KeyRefWrapper(epoch_id),
            EntityRefWrapper(self.0),
        )
        .execute(executor)
        .await?;
        Ok(())
    }
}

/// Runs and waits for the given future to complete in a synchronous context.
///
/// Note that even though this function is called in a synchronous context, at some point down the
/// stack it must be called in a multi-threaded asynchronous context. In particular, tests must be
/// asynchronous and of flavor `multi_thread`.
fn block_async_in_place<F>(task: F) -> F::Output
where
    F: Future,
{
    tokio::task::block_in_place(|| tokio::runtime::Handle::current().block_on(task))
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Utc};
    use openmls_traits::storage::traits;
    use serde::{Deserialize, Serialize};

    use crate::{db::access::DbAccess, utils::persistence::open_db_in_memory};

    use super::*;

    /// Opaque stand-in for the OpenMLS keys, the sweep only compares ids.
    #[derive(Serialize, Deserialize, Debug, PartialEq)]
    struct TestKey(Vec<u8>);

    impl Key<CURRENT_VERSION> for TestKey {}
    impl Entity<CURRENT_VERSION> for TestKey {}
    impl traits::VcEpochId<CURRENT_VERSION> for TestKey {}
    impl traits::GroupId<CURRENT_VERSION> for TestKey {}
    impl traits::EpochKey<CURRENT_VERSION> for TestKey {}
    impl traits::HashReference<CURRENT_VERSION> for TestKey {}

    #[derive(Serialize, Deserialize, Debug, PartialEq)]
    struct TestEntity(Vec<u8>);

    impl Entity<CURRENT_VERSION> for TestEntity {}
    impl traits::VcDerivationEpochState<CURRENT_VERSION> for TestEntity {}
    impl traits::VcOperationTree<CURRENT_VERSION> for TestEntity {}
    impl traits::VcEmulationBinding<CURRENT_VERSION> for TestEntity {}
    impl traits::VcDerivationEpochLogEntry<CURRENT_VERSION> for TestEntity {}
    impl traits::RetainedKeyPackageMaterial<CURRENT_VERSION> for TestEntity {}

    fn epoch_id() -> TestKey {
        TestKey(b"epoch".to_vec())
    }

    fn group_id() -> TestKey {
        TestKey(b"group".to_vec())
    }

    fn group_epoch(epoch: u8) -> TestKey {
        TestKey(vec![epoch])
    }

    fn store_epoch_state(provider: &SqliteStorageProvider<'_>) -> anyhow::Result<()> {
        provider.write_vc_derivation_epoch_state(&epoch_id(), &TestEntity(b"state".to_vec()))?;
        provider.write_vc_operation_tree(&epoch_id(), &TestEntity(b"tree".to_vec()))?;
        Ok(())
    }

    fn epoch_state_is_stored(provider: &SqliteStorageProvider<'_>) -> anyhow::Result<bool> {
        let state: Option<TestEntity> = provider.vc_derivation_epoch_state(&epoch_id())?;
        let tree: Option<TestEntity> = provider.vc_operation_tree(&epoch_id())?;
        assert_eq!(
            state.is_some(),
            tree.is_some(),
            "state and operation tree are deleted together"
        );
        Ok(state.is_some())
    }

    fn sweep(provider: &SqliteStorageProvider<'_>) -> anyhow::Result<Vec<TestKey>> {
        Ok(provider.delete_unreferenced_vc_derivation_epoch_states()?)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn sweep_deletes_unreferenced_epoch_state() -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(open_db_in_memory().await?);
        let mut connection = pool.write().await?;
        let provider = SqliteStorageProvider::new(connection.as_mut());

        store_epoch_state(&provider)?;
        assert!(epoch_state_is_stored(&provider)?);

        assert_eq!(sweep(&provider)?, vec![epoch_id()]);
        assert!(!epoch_state_is_stored(&provider)?);
        // Nothing left to report.
        assert!(sweep(&provider)?.is_empty());

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn keeps_epoch_state_referenced_by_retained_key_package() -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(open_db_in_memory().await?);
        let mut connection = pool.write().await?;
        let provider = SqliteStorageProvider::new(connection.as_mut());

        store_epoch_state(&provider)?;
        let key_package_ref = TestKey(b"kp".to_vec());
        provider.write_retained_key_package_material_batch(
            &epoch_id(),
            &TestEntity(b"tree".to_vec()),
            &[(key_package_ref, TestEntity(b"material".to_vec()))],
        )?;

        assert!(sweep(&provider)?.is_empty());
        assert!(epoch_state_is_stored(&provider)?);

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn keeps_epoch_state_bound_by_a_group() -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(open_db_in_memory().await?);
        let mut connection = pool.write().await?;
        let provider = SqliteStorageProvider::new(connection.as_mut());

        store_epoch_state(&provider)?;
        provider.write_vc_emulation_binding(
            &group_id(),
            &group_epoch(3),
            &epoch_id(),
            &TestEntity(b"binding".to_vec()),
        )?;
        let binding: Option<TestEntity> =
            provider.vc_emulation_binding(&group_id(), &group_epoch(3))?;
        assert_eq!(binding, Some(TestEntity(b"binding".to_vec())));

        assert!(sweep(&provider)?.is_empty());
        assert!(epoch_state_is_stored(&provider)?);

        // Once the group drops the binding, nothing keeps the epoch alive.
        provider.delete_vc_emulation_bindings(&group_id(), &[group_epoch(3)])?;
        let bindings: Vec<TestEntity> = provider.vc_emulation_bindings(&group_id())?;
        assert!(bindings.is_empty());
        assert_eq!(sweep(&provider)?, vec![epoch_id()]);
        assert!(!epoch_state_is_stored(&provider)?);

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn deletes_all_bindings_of_a_group() -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(open_db_in_memory().await?);
        let mut connection = pool.write().await?;
        let provider = SqliteStorageProvider::new(connection.as_mut());

        let other_group = TestKey(b"other-group".to_vec());
        for epoch in [1, 2] {
            provider.write_vc_emulation_binding(
                &group_id(),
                &group_epoch(epoch),
                &epoch_id(),
                &TestEntity(vec![epoch]),
            )?;
        }
        provider.write_vc_emulation_binding(
            &other_group,
            &group_epoch(1),
            &epoch_id(),
            &TestEntity(b"other".to_vec()),
        )?;

        provider.delete_all_vc_emulation_bindings(&group_id())?;

        let bindings: Vec<TestEntity> = provider.vc_emulation_bindings(&group_id())?;
        assert!(bindings.is_empty());
        let bindings: Vec<TestEntity> = provider.vc_emulation_bindings(&other_group)?;
        assert_eq!(bindings, vec![TestEntity(b"other".to_vec())]);

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn keeps_epoch_state_named_by_a_log_entry() -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(open_db_in_memory().await?);
        let mut connection = pool.write().await?;
        let provider = SqliteStorageProvider::new(connection.as_mut());

        store_epoch_state(&provider)?;
        provider.write_vc_derivation_epoch_log_entry(
            &group_id(),
            &epoch_id(),
            &TestEntity(b"entry".to_vec()),
        )?;

        assert!(sweep(&provider)?.is_empty());
        assert!(epoch_state_is_stored(&provider)?);

        // Deleting the group's log releases the epoch.
        provider.delete_vc_derivation_epoch_log(&group_id())?;
        let entries: Vec<TestEntity> = provider.vc_derivation_epoch_log_entries(&group_id())?;
        assert!(entries.is_empty());
        assert_eq!(sweep(&provider)?, vec![epoch_id()]);
        assert!(!epoch_state_is_stored(&provider)?);

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn deletes_selected_log_entries() -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(open_db_in_memory().await?);
        let mut connection = pool.write().await?;
        let provider = SqliteStorageProvider::new(connection.as_mut());

        let other_epoch = TestKey(b"other".to_vec());
        provider.write_vc_derivation_epoch_log_entry(
            &group_id(),
            &epoch_id(),
            &TestEntity(b"entry".to_vec()),
        )?;
        provider.write_vc_derivation_epoch_log_entry(
            &group_id(),
            &other_epoch,
            &TestEntity(b"other entry".to_vec()),
        )?;

        provider.delete_vc_derivation_epoch_log_entries(&group_id(), &[other_epoch])?;

        let entries: Vec<TestEntity> = provider.vc_derivation_epoch_log_entries(&group_id())?;
        assert_eq!(entries, vec![TestEntity(b"entry".to_vec())]);

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn deleting_a_key_package_releases_its_retained_material() -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(open_db_in_memory().await?);
        let mut connection = pool.write().await?;
        let provider = SqliteStorageProvider::new(connection.as_mut());

        store_epoch_state(&provider)?;
        let key_package_ref = TestKey(b"kp".to_vec());
        provider.write_retained_key_package_material_batch(
            &epoch_id(),
            &TestEntity(b"tree".to_vec()),
            &[(TestKey(b"kp".to_vec()), TestEntity(b"material".to_vec()))],
        )?;
        assert!(sweep(&provider)?.is_empty());

        provider.delete_key_package(&key_package_ref)?;

        let material: Option<TestEntity> =
            provider.retained_key_package_material(&key_package_ref)?;
        assert!(material.is_none());
        assert_eq!(sweep(&provider)?, vec![epoch_id()]);

        Ok(())
    }

    async fn hold_epoch(
        connection: &mut SqliteConnection,
        held_until: DateTime<Utc>,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO vc_derivation_epoch_legacy_hold(epoch_id, held_until)
            VALUES (?1, ?2)
            ON CONFLICT(epoch_id) DO UPDATE SET held_until = excluded.held_until",
        )
        .bind(PersistenceCodec::to_vec(&epoch_id())?)
        .bind(TimeStamp::from(held_until))
        .execute(connection)
        .await?;
        Ok(())
    }

    async fn hold_count(connection: &mut SqliteConnection) -> anyhow::Result<i64> {
        Ok(
            sqlx::query_scalar("SELECT COUNT(*) FROM vc_derivation_epoch_legacy_hold")
                .fetch_one(connection)
                .await?,
        )
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn keeps_held_epoch_state_until_the_hold_expires() -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(open_db_in_memory().await?);
        let mut connection = pool.write().await?;

        {
            let provider = SqliteStorageProvider::new(connection.as_mut());
            store_epoch_state(&provider)?;
        }
        hold_epoch(connection.as_mut(), Utc::now() + chrono::Duration::days(1)).await?;
        {
            let provider = SqliteStorageProvider::new(connection.as_mut());
            assert!(sweep(&provider)?.is_empty());
            assert!(epoch_state_is_stored(&provider)?);
        }
        assert_eq!(hold_count(connection.as_mut()).await?, 1);

        hold_epoch(connection.as_mut(), Utc::now() - chrono::Duration::days(1)).await?;
        {
            let provider = SqliteStorageProvider::new(connection.as_mut());
            assert_eq!(sweep(&provider)?, vec![epoch_id()]);
            assert!(!epoch_state_is_stored(&provider)?);
        }
        assert_eq!(hold_count(connection.as_mut()).await?, 0);

        Ok(())
    }
}
