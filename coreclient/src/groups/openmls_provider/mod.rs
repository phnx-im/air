// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use openmls_rust_crypto::RustCrypto;
use openmls_traits::{
    OpenMlsProvider,
    storage::{CURRENT_VERSION, Entity, Key},
};
use serde::Serialize;
use storage_provider::SqliteStorageProvider;

pub(crate) mod encryption_key_pairs;
pub(crate) mod epoch_key_pairs;
pub(crate) mod group_data;
pub(crate) mod key_packages;
pub(crate) mod own_leaf_nodes;
pub(crate) mod proposals;
pub(crate) mod psks;
pub(crate) mod signature_key_pairs;
pub(crate) mod storage_provider;

#[derive(Debug, Serialize)]
pub(crate) struct KeyRefWrapper<'a, T: Key<CURRENT_VERSION>>(pub &'a T);

struct EntityWrapper<T: Entity<CURRENT_VERSION>>(pub T);

struct EntityRefWrapper<'a, T: Entity<CURRENT_VERSION>>(pub &'a T);

struct EntitySliceWrapper<'a, T: Entity<CURRENT_VERSION>>(pub &'a [T]);

struct EntityVecWrapper<T: Entity<CURRENT_VERSION>>(pub Vec<T>);

struct StorableGroupIdRef<'a, GroupId: Key<CURRENT_VERSION>>(pub &'a GroupId);

#[derive(Debug, sqlx::Type)]
#[sqlx(rename_all = "snake_case")]
enum StorableVcSecretType {
    Pprf,
    EmulationEpochState,
}

struct StorableVcSecretRef<'a, VcSecret: Entity<CURRENT_VERSION>>(pub &'a VcSecret);

struct StorableVcEpochIdRef<'a, VcEpochId: Key<CURRENT_VERSION>>(pub &'a VcEpochId);

struct StorableEmulationBindingRef<'a, VcEmulationBinding: Entity<CURRENT_VERSION>>(
    pub &'a VcEmulationBinding,
);

struct StorableVcDerivationEpochLogEntryRef<'a, VcDerivationEpochLogEntry: Entity<CURRENT_VERSION>>(
    pub &'a VcDerivationEpochLogEntry,
);

struct StorableOperationTreeRef<'a, VcOperationTree: Entity<CURRENT_VERSION>>(
    pub &'a VcOperationTree,
);

struct StorableRetainedKeyPackageMaterialRef<
    'a,
    RetainedKeyPackageMaterial: Entity<CURRENT_VERSION>,
>(pub &'a RetainedKeyPackageMaterial);

pub(crate) struct AirOpenMlsProvider<'a> {
    storage: SqliteStorageProvider<'a>,
    crypto: RustCrypto,
}

impl<'a> AirOpenMlsProvider<'a> {
    pub(crate) fn new(connection: &'a mut sqlx::SqliteConnection) -> Self {
        Self {
            storage: SqliteStorageProvider::new(connection),
            crypto: RustCrypto::default(),
        }
    }
}

impl<'a> OpenMlsProvider for AirOpenMlsProvider<'a> {
    type StorageProvider = SqliteStorageProvider<'a>;
    type CryptoProvider = RustCrypto;

    /// Get the crypto provider.
    fn crypto(&self) -> &Self::CryptoProvider {
        &self.crypto
    }

    fn storage(&self) -> &Self::StorageProvider {
        &self.storage
    }
}
