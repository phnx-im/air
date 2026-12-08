// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The per-user quota on provisioned upload bytes.

use std::assert_matches;

use airapiclient::ds_api::DsRequestError;
use aircoreclient::{
    ChatId,
    clients::{CoreUser, StorageObjectType},
};
use airprotos::common::v1::{StatusDetails, UploadQuotaExceededDetail, status_details::Detail};
use airserver_test_harness::utils::setup::{TestBackend, TestBackendParams, WindowLimit};
use chrono::Duration;
use uuid::Uuid;

const LIMIT_BYTES: u64 = 2 * 64 * 1024;

async fn backend_with_quota() -> TestBackend {
    TestBackend::single_with_params(TestBackendParams {
        upload_quota: Some(WindowLimit {
            limit: LIMIT_BYTES,
            window: Duration::hours(1),
        }),
        ..Default::default()
    })
    .await
}

async fn upload(user: &CoreUser, chat_id: ChatId, size: u64) -> anyhow::Result<()> {
    let declared_size = i64::try_from(size)?;
    let content = vec![0; usize::try_from(size)?];
    user.upload_with_declared_size(chat_id, Uuid::new_v4(), declared_size, content)
        .await
}

fn ds_status(error: anyhow::Error) -> tonic::Status {
    match error.downcast::<DsRequestError>().unwrap() {
        DsRequestError::Tonic(status) => status,
        error => panic!("unexpected error: {error:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn uploads_beyond_the_quota_are_rejected() {
    let mut setup = backend_with_quota().await;
    let [alice, bob] = setup.add_users().await;
    let chat_id = setup.connect_users(&alice, &bob).await;

    upload(&alice, chat_id, LIMIT_BYTES / 2).await.unwrap();
    upload(&alice, chat_id, LIMIT_BYTES / 2).await.unwrap();

    // Half of the quota drains in half of the window.
    let status = ds_status(upload(&alice, chat_id, LIMIT_BYTES / 2).await.unwrap_err());
    assert_eq!(status.code(), tonic::Code::ResourceExhausted);
    let detail = StatusDetails::from_status(&status).and_then(|details| details.detail);
    assert_matches!(
        detail,
        Some(Detail::UploadQuotaExceeded(UploadQuotaExceededDetail {
            retry_after_secs: Some(1..=1800),
            limit_bytes: LIMIT_BYTES,
        }))
    );

    // The quota is per user.
    upload(&bob, chat_id, LIMIT_BYTES).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn uploads_naming_another_members_leaf_charge_nobody() {
    let mut setup = backend_with_quota().await;
    let [alice, mallory] = setup.add_users().await;
    let chat_id = setup.connect_users(&alice, &mallory).await;

    let error = mallory
        .provision_attachment_as_member(chat_id, alice.user_id(), LIMIT_BYTES as i64)
        .await
        .unwrap_err();
    let status = ds_status(error);
    assert_eq!(status.code(), tonic::Code::Unauthenticated, "{status:?}");

    upload(&alice, chat_id, LIMIT_BYTES).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn debug_logs_do_not_count_against_the_upload_quota() {
    let mut setup = backend_with_quota().await;
    let [alice, bob] = setup.add_users().await;
    let chat_id = setup.connect_users(&alice, &bob).await;

    upload(&alice, chat_id, LIMIT_BYTES).await.unwrap();

    alice
        .upload_user_attachment(StorageObjectType::DebugLogs, vec![0; 60])
        .await
        .unwrap()
        .unwrap();
}
