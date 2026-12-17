// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Resyncs of linked devices keep the user on one leaf shared by all its
//! devices.

use aircoreclient::{ChatId, ResyncStatus, clients::CoreUser};
use airserver_test_harness::utils::{core_user_ext::CoreUserExt, setup::TestBackend};

use super::{assert_same_epoch_and_leaf, link_sibling, send_and_receive};

/// Alice and Bob in a group that Alice created before she linked a second
/// device. Her leaf is a per-device leaf.
async fn group_of_single_device_alice(
    setup: &mut TestBackend,
    apq: bool,
) -> (CoreUser, CoreUser, ChatId) {
    let [alice, bob] = setup.add_users().await;
    setup.connect_users(&alice, &bob).await;
    let chat_id = if apq {
        setup.create_apq_group(&alice).await
    } else {
        setup.create_non_apq_group(&alice).await
    };
    setup.invite_to_group(chat_id, &alice, &[&bob]).await;
    assert_eq!(
        alice.own_leaf_is_virtual_client(chat_id).await.unwrap(),
        Some(false),
        "a single device creates a per-device leaf"
    );
    (alice, bob, chat_id)
}

/// The second device stands in for an older client and joins onto a new
/// per-device leaf, which evicts the first device unnoticed. Bob's next
/// message makes the first device resync onto a shared leaf.
async fn recover_from_per_device_takeover(
    alice: &CoreUser,
    alice2: &CoreUser,
    bob: &CoreUser,
    chat_id: ChatId,
) {
    alice2.resync_onto_per_device_leaf(chat_id).await.unwrap();
    alice2.outbound_service().run_once().await;
    assert_eq!(
        alice2.own_leaf_is_virtual_client(chat_id).await.unwrap(),
        Some(false),
        "the stand-in installs a per-device leaf"
    );
    alice.drain().await;
    assert!(
        alice.resync_status(chat_id).await.unwrap().is_none(),
        "the evicted device does not see the takeover"
    );

    bob.drain().await;
    bob.send_text(chat_id, "after the takeover").await;
    alice.drain().await;
    assert_eq!(
        alice.resync_status(chat_id).await.unwrap(),
        Some(ResyncStatus::Pending),
        "the evicted device should resync on the next message"
    );
    alice.outbound_service().run_once().await;
    assert!(
        alice.resync_status(chat_id).await.unwrap().is_none(),
        "the resync should succeed"
    );
    assert_eq!(
        alice.own_leaf_is_virtual_client(chat_id).await.unwrap(),
        Some(true),
        "the evicted device resyncs onto a shared leaf"
    );
}

/// Acks the queued messages of `device` without processing them.
async fn miss_queued_messages(device: &CoreUser) {
    let messages = device.qs_fetch_messages().await.unwrap();
    let last = messages.last().expect("queued messages");
    let (mut stream, responder) = device.listen_queue().await.unwrap();
    responder.ack(last.sequence_number + 1).await;
    responder.close(&mut stream).await;
}

async fn assert_messages_flow(
    alice: &CoreUser,
    alice2: &CoreUser,
    bob: &CoreUser,
    chat_id: ChatId,
) {
    send_and_receive(bob, &[alice, alice2], chat_id, "from Bob").await;
    send_and_receive(alice, &[alice2, bob], chat_id, "from Alice's first device").await;
    send_and_receive(alice2, &[alice, bob], chat_id, "from Alice's second device").await;
    for device in [alice, alice2] {
        assert!(
            device.resync_status(chat_id).await.unwrap().is_none(),
            "sending must not trigger another resync"
        );
    }
}

async fn assert_per_device_takeover_heals(apq: bool) {
    let mut setup = TestBackend::single().await;
    let (alice, bob, chat_id) = group_of_single_device_alice(&mut setup, apq).await;
    let alice2 = link_sibling(&alice).await;

    recover_from_per_device_takeover(&alice, &alice2, &bob, chat_id).await;

    alice2.drain().await;
    bob.drain().await;
    assert_same_epoch_and_leaf(&alice, &alice2, chat_id, "after the recovery").await;
    assert!(
        alice2.resync_status(chat_id).await.unwrap().is_none(),
        "the device on the per-device leaf should follow without a resync"
    );
    assert_messages_flow(&alice, &alice2, &bob, chat_id).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn per_device_takeover_heals() {
    assert_per_device_takeover_heals(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn per_device_takeover_heals_apq() {
    assert_per_device_takeover_heals(true).await;
}

/// The second device misses the commit that moved the leaf onto a shared one.
/// It still holds a per-device leaf locally, but resyncs onto the shared leaf,
/// which the first device follows.
async fn assert_stale_device_resyncs_onto_the_shared_leaf(apq: bool) {
    let mut setup = TestBackend::single().await;
    let (alice, bob, chat_id) = group_of_single_device_alice(&mut setup, apq).await;
    let alice2 = link_sibling(&alice).await;
    recover_from_per_device_takeover(&alice, &alice2, &bob, chat_id).await;

    miss_queued_messages(&alice2).await;
    bob.drain().await;
    bob.send_text(chat_id, "while the second device is behind")
        .await;
    alice.drain().await;
    alice2.drain().await;
    assert_eq!(
        alice2.resync_status(chat_id).await.unwrap(),
        Some(ResyncStatus::Pending),
        "the stale device should resync"
    );
    alice2.outbound_service().run_once().await;
    assert!(
        alice2.resync_status(chat_id).await.unwrap().is_none(),
        "the resync should succeed"
    );
    assert_eq!(
        alice2.own_leaf_is_virtual_client(chat_id).await.unwrap(),
        Some(true),
        "the stale device resyncs onto the shared leaf"
    );

    alice.drain().await;
    bob.drain().await;
    assert_same_epoch_and_leaf(&alice2, &alice, chat_id, "after the resync").await;
    assert!(
        alice.resync_status(chat_id).await.unwrap().is_none(),
        "the first device should follow without a resync"
    );
    assert_messages_flow(&alice, &alice2, &bob, chat_id).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn stale_device_resyncs_onto_the_shared_leaf() {
    assert_stale_device_resyncs_onto_the_shared_leaf(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn stale_device_resyncs_onto_the_shared_leaf_apq() {
    assert_stale_device_resyncs_onto_the_shared_leaf(true).await;
}

/// After unlinking its only sibling, a device still holds a shared leaf. Its
/// resync keeps the leaf shared.
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn last_device_resyncs_onto_the_shared_leaf() {
    let mut setup = TestBackend::single().await;
    let [alice, bob] = setup.add_users().await;
    setup.connect_users(&alice, &bob).await;
    let alice2 = link_sibling(&alice).await;
    let chat_id = setup.create_non_apq_group(&alice).await;
    setup.invite_to_group(chat_id, &alice, &[&bob]).await;
    assert_eq!(
        alice.own_leaf_is_virtual_client(chat_id).await.unwrap(),
        Some(true),
        "a device with a sibling creates a shared leaf"
    );

    alice
        .unlink_device(alice2.own_client_id().await.unwrap())
        .await
        .unwrap();
    alice.drain().await;

    bob.update_key(chat_id).await.unwrap();
    miss_queued_messages(&alice).await;
    bob.send_text(chat_id, "after the missed update").await;
    alice.drain().await;
    assert_eq!(
        alice.resync_status(chat_id).await.unwrap(),
        Some(ResyncStatus::Pending),
        "the stale device should resync"
    );
    alice.outbound_service().run_once().await;
    assert!(
        alice.resync_status(chat_id).await.unwrap().is_none(),
        "the resync should succeed"
    );
    assert_eq!(
        alice.own_leaf_is_virtual_client(chat_id).await.unwrap(),
        Some(true),
        "the resync keeps the leaf shared"
    );

    bob.drain().await;
    send_and_receive(&alice, &[&bob], chat_id, "from Alice").await;
    send_and_receive(&bob, &[&alice], chat_id, "from Bob").await;
}
