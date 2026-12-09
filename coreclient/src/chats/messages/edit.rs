// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::{
    identifiers::{MimiId, UserId},
    time::TimeStamp,
};
use anyhow::{Context, ensure};
use chrono::{DateTime, TimeDelta, Utc};
use mimi_content::{MessageStatus, MimiContent};
use openmls::group::GroupId;

use crate::{
    ChatMessage, ContentMessage, MessageId,
    chats::{StatusRecord, draft::MessageDraft, messages::mentions, reactions::Reaction},
    clients::{CoreUser, attachment::MessageAttachmentRecord},
    db::access::{ReadConnection, WriteConnection, WriteDbTransaction},
    outbound_service::receipt_queue::ReceiptQueue,
};

/// How long after sending a message its sender can edit it.
pub const EDIT_WINDOW: TimeDelta = TimeDelta::hours(24);

/// How often the sender can edit a message.
pub const MAX_EDITS: u32 = 10;

/// How much later than [`EDIT_WINDOW`] receivers still accept an edit.
const EDIT_WINDOW_GRACE: TimeDelta = TimeDelta::hours(1);

/// The reason why a message cannot be edited anymore
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MessageEditError {
    #[error("The edit window of the message has passed")]
    WindowPassed,
    #[error("The message was edited the maximum number of times")]
    LimitReached,
}

fn check_edit_limits(
    sent_at: DateTime<Utc>,
    edit_count: u32,
    edited_at: DateTime<Utc>,
    window: TimeDelta,
) -> Result<(), MessageEditError> {
    if edit_count >= MAX_EDITS {
        return Err(MessageEditError::LimitReached);
    }
    if edited_at >= sent_at + window {
        return Err(MessageEditError::WindowPassed);
    }
    Ok(())
}

/// Checks that `message` can still take an edit made at `edited_at`, given
/// the edit window `window`.
async fn check_edit(
    connection: impl ReadConnection,
    message: &ChatMessage,
    edited_at: TimeStamp,
    window: TimeDelta,
) -> anyhow::Result<()> {
    ensure!(
        !message.message().is_deleted(),
        "A deleted message cannot be edited"
    );
    let edit_count = MessageEdit::count_by_message_id(connection, message.id()).await?;
    check_edit_limits(message.timestamp(), edit_count, *edited_at, window)?;
    Ok(())
}

/// Checks that `sender` can still edit their own `message` at `now`.
pub(crate) async fn check_own_edit(
    connection: impl ReadConnection,
    message: &ChatMessage,
    sender: &UserId,
    now: TimeStamp,
) -> anyhow::Result<()> {
    ensure!(
        message.message().sender() == Some(sender),
        "Only the sender of a message can edit it"
    );
    // Until the DS confirmed the message, an edit would replace a version the
    // other members never received.
    ensure!(
        message.is_sent(),
        "A message cannot be edited before it is sent"
    );
    check_edit(connection, message, now, EDIT_WINDOW).await
}

/// One version of a message
#[derive(Debug, Clone, PartialEq)]
pub struct MessageVersion {
    pub content: MimiContent,
    /// When the original was sent, or when the edit was made.
    pub created_at: TimeStamp,
}

/// Loads all versions of `message`, oldest first, ending with the current one.
pub(crate) async fn load_versions(
    connection: impl ReadConnection,
    message: &ChatMessage,
) -> anyhow::Result<Vec<MessageVersion>> {
    let current = message
        .message()
        .mimi_content()
        .context("Message does not have mimi content")?
        .clone();
    let edits = MessageEdit::load_by_message_id(connection, message.id()).await?;

    let mut versions = Vec::with_capacity(edits.len() + 1);
    let mut created_at = TimeStamp::from(message.timestamp());
    for (replaced_at, content) in edits {
        versions.push(MessageVersion {
            content,
            created_at,
        });
        created_at = replaced_at;
    }
    versions.push(MessageVersion {
        content: current,
        created_at,
    });
    Ok(versions)
}

/// Stamps an own edit with its DS timestamp, once the DS accepted it.
pub(crate) async fn confirm_own_edit(
    connection: impl WriteConnection,
    message: &ChatMessage,
    ds_timestamp: TimeStamp,
) -> anyhow::Result<()> {
    let Some(replaced_mimi_id) = message
        .message()
        .mimi_content()
        .and_then(|content| content.replaces)
        .map(MimiId::from)
    else {
        return Ok(());
    };
    MessageEdit::set_created_at(connection, &replaced_mimi_id, ds_timestamp).await?;
    Ok(())
}

pub(crate) struct MessageEdit<'a> {
    mimi_id: &'a MimiId,
    message_id: MessageId,
    created_at: TimeStamp,
    mimi_content: &'a MimiContent,
}

impl<'a> MessageEdit<'a> {
    pub(crate) fn new(
        mimi_id: &'a MimiId,
        message_id: MessageId,
        created_at: TimeStamp,
        mimi_content: &'a MimiContent,
    ) -> Self {
        Self {
            mimi_id,
            message_id,
            created_at,
            mimi_content,
        }
    }
}

/// Removes what a deleted message leaves behind, keeping only the placeholder
/// row: the replies pointing at it are repointed at the placeholder, and its
/// edit history, attachments, reactions, own reply reference and a draft
/// editing it are dropped.
///
/// `original_mimi_id` is the ID the message had before the deletion, which is
/// what replies and reactions still reference. `placeholder_mimi_id` is the ID
/// of the null part that takes its place. Repointing and reaction removal have
/// to come first, since both resolve superseded versions of the message
/// through the edit history.
pub(crate) async fn purge_deleted_message(
    mut connection: impl WriteConnection,
    message_id: MessageId,
    original_mimi_id: Option<&MimiId>,
    placeholder_mimi_id: Option<&MimiId>,
) -> anyhow::Result<()> {
    purge_deleted_message_except_attachments(
        &mut connection,
        message_id,
        original_mimi_id,
        placeholder_mimi_id,
    )
    .await?;
    MessageAttachmentRecord::delete_by_message_id(&mut connection, message_id).await?;
    MessageDraft::delete_editing(&mut connection, message_id).await?;
    Ok(())
}

/// [`purge_deleted_message`] without the attachments.
async fn purge_deleted_message_except_attachments(
    mut connection: impl WriteConnection,
    message_id: MessageId,
    original_mimi_id: Option<&MimiId>,
    placeholder_mimi_id: Option<&MimiId>,
) -> anyhow::Result<()> {
    if let Some(original_mimi_id) = original_mimi_id
        && let Some(placeholder_mimi_id) = placeholder_mimi_id
    {
        let updated_message_ids = ChatMessage::redact_all_in_reply_to_mimi_ids(
            &mut connection,
            &message_id,
            original_mimi_id,
            placeholder_mimi_id,
        )
        .await?;
        for updated_message_id in updated_message_ids {
            connection.notifier().add(updated_message_id);
        }
    }

    Reaction::delete_by_message_versions(&mut connection, message_id, original_mimi_id).await?;
    MessageEdit::delete_by_message_id(&mut connection, message_id).await?;
    ChatMessage::clear_in_reply_to(&mut connection, message_id).await?;

    Ok(())
}

/// Purges what deletions processed by older client versions left behind:
/// edit history, reply reference and edit timestamp.
///
/// Their attachments are dropped by the later attachment split migration,
/// since no part of a deleted message points to them.
///
/// Stale rows are found by content, not by status: a peer's status report may
/// have overwritten the deleted status, but every deletion under those
/// versions stamped an edit time, and current versions purge at deletion time.
/// The rows are re-marked as deleted so that status-based queries treat them
/// as such again. Reactions targeting the version deleted last are not
/// resolvable here and are swept up by the migration instead.
pub(crate) async fn purge_stale_deleted_messages(
    mut connection: impl WriteConnection,
) -> anyhow::Result<()> {
    for message in ChatMessage::load_all_edited(&mut connection).await? {
        if !message.message().is_deleted() {
            continue;
        }
        purge_deleted_message_except_attachments(
            &mut connection,
            message.id(),
            None,
            message.message().mimi_id(),
        )
        .await?;
        // The attachment split later drops attachments no part points to
        ChatMessage::mark_deleted(&mut connection, message.id()).await?;
    }
    Ok(())
}

/// Applies an incoming edit (or delete, indicated by a null part) to the
/// message identified by `replaces`.
///
/// Returns the updated message. The caller is responsible for persisting it.
#[expect(clippy::too_many_arguments)]
pub(crate) async fn handle_message_edit(
    txn: &mut WriteDbTransaction<'_>,
    group_id: &GroupId,
    members: impl IntoIterator<Item = UserId>,
    ds_timestamp: TimeStamp,
    sender: &UserId,
    replaces: MimiId,
    content: MimiContent,
    own_user_id: &UserId,
) -> anyhow::Result<ChatMessage> {
    let is_delete = content.nested_part.is_null_part();

    // First try to directly load the original message by mimi id (non-edited message) and fallback
    // to the history of edits otherwise.
    let mut message = match ChatMessage::load_by_mimi_id(&mut *txn, &replaces).await? {
        Some(message) => message,
        None => {
            let message_id = MessageEdit::find_message_id(&mut *txn, &replaces)
                .await?
                .with_context(|| {
                    format!("Original message id not found for editing; mimi_id = {replaces:?}")
                })?;

            ChatMessage::load(&mut *txn, message_id)
                .await?
                .with_context(|| {
                    format!("Original message not found for editing; message_id = {message_id:?}")
                })?
        }
    };

    let original_message_id = message.id();
    let original_mimi_id = message
        .message()
        .mimi_id()
        .context("Original message does not have mimi id")?;
    let original_sender = message
        .message()
        .sender()
        .context("Original message does not have sender")?;
    let original_mimi_content = message
        .message()
        .mimi_content()
        .context("Original message does not have mimi content")?;

    // TODO: Use mimi-room-policy for capabilities
    ensure!(
        original_sender == sender,
        "Only edits and deletes from original users are allowed for now"
    );

    if !is_delete {
        check_edit(
            &mut *txn,
            &message,
            ds_timestamp,
            EDIT_WINDOW + EDIT_WINDOW_GRACE,
        )
        .await?;

        // Store message edit
        MessageEdit::new(
            original_mimi_id,
            message.id(),
            ds_timestamp,
            original_mimi_content,
        )
        .store(&mut *txn)
        .await?;
    }
    let original_mimi_id = *original_mimi_id;
    let original_sender = original_sender.clone();

    // Update the original message
    let mentions = mentions::valid_mentions(&content, members);
    let mentions_me = &original_sender != own_user_id && mentions.contains(own_user_id);
    let is_sent = true;
    message.set_content_message(ContentMessage::new(
        original_sender,
        is_sent,
        content,
        group_id,
    ));
    message.set_mentions_me(mentions_me);
    message.set_mentions(mentions);
    if let Some(current_mimi_id) = message.message().mimi_id() {
        ReceiptQueue::remove_superseded(&mut *txn, message.id(), current_mimi_id).await?;
    }
    if is_delete {
        message.set_status(MessageStatus::Deleted);
        purge_deleted_message(
            &mut *txn,
            original_message_id,
            Some(&original_mimi_id),
            message.message().mimi_id(),
        )
        .await?;
        message.take_in_reply_to();
    } else {
        message.set_edited_at(ds_timestamp);
        message.set_status(MessageStatus::Unread);
        // An edit can bring, replace or drop attachments
        CoreUser::reconcile_attachments(&mut *txn, &message).await?;
    }

    // Clear the status of the message
    StatusRecord::clear(txn, message.id()).await?;

    Ok(message)
}

mod persistence {
    use aircommon::codec::{BlobDecoded, BlobEncoded};
    use sqlx::{query, query_scalar};

    use crate::{
        chats::messages::persistence::VersionedMessage,
        db::access::{ReadConnection, WriteConnection},
    };

    use super::*;

    impl MessageEdit<'_> {
        pub(crate) async fn store(
            &self,
            mut connection: impl WriteConnection,
        ) -> anyhow::Result<()> {
            let versioned_message =
                BlobEncoded(VersionedMessage::from_mimi_content(self.mimi_content)?);
            query!(
                "INSERT INTO message_edit (
                    mimi_id,
                    message_id,
                    created_at,
                    content
                ) VALUES (?, ?, ?, ?)",
                self.mimi_id,
                self.message_id,
                self.created_at,
                versioned_message,
            )
            .execute(connection.as_mut())
            .await?;
            Ok(())
        }

        pub(crate) async fn count_by_message_id(
            mut connection: impl ReadConnection,
            message_id: MessageId,
        ) -> sqlx::Result<u32> {
            let count = query_scalar!(
                "SELECT COUNT(*) FROM message_edit WHERE message_id = ?",
                message_id,
            )
            .fetch_one(connection.as_mut())
            .await?;
            // A count is never negative. Saturating keeps the edit limit in
            // force.
            Ok(u32::try_from(count).unwrap_or(u32::MAX))
        }

        /// Loads the replaced versions of a message with the times they were
        /// replaced, oldest first.
        pub(crate) async fn load_by_message_id(
            mut connection: impl ReadConnection,
            message_id: MessageId,
        ) -> anyhow::Result<Vec<(TimeStamp, MimiContent)>> {
            let rows = query!(
                r#"SELECT
                    created_at AS "created_at: TimeStamp",
                    content AS "content: BlobDecoded<VersionedMessage>"
                FROM message_edit
                WHERE message_id = ?
                ORDER BY created_at, rowid"#,
                message_id,
            )
            .fetch_all(connection.as_mut())
            .await?;
            rows.into_iter()
                .map(|row| Ok((row.created_at, row.content.into_inner().to_mimi_content()?)))
                .collect()
        }

        pub(crate) async fn set_created_at(
            mut connection: impl WriteConnection,
            mimi_id: &MimiId,
            created_at: TimeStamp,
        ) -> sqlx::Result<()> {
            query!(
                "UPDATE message_edit SET created_at = ? WHERE mimi_id = ?",
                created_at,
                mimi_id,
            )
            .execute(connection.as_mut())
            .await?;
            Ok(())
        }

        pub(crate) async fn find_message_id(
            mut connection: impl ReadConnection,
            mimi_id: &MimiId,
        ) -> sqlx::Result<Option<MessageId>> {
            query_scalar!(
                r#"SELECT message_id AS "message_id: _"
                FROM message_edit
                WHERE mimi_id = ?"#,
                mimi_id,
            )
            .fetch_optional(connection.as_mut())
            .await
        }

        /// Delete all edit history for a message.
        pub(crate) async fn delete_by_message_id(
            mut connection: impl WriteConnection,
            message_id: MessageId,
        ) -> sqlx::Result<()> {
            query!("DELETE FROM message_edit WHERE message_id = ?", message_id,)
                .execute(connection.as_mut())
                .await?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use aircommon::identifiers::MimiId;
    use chrono::{TimeDelta, Utc};
    use mimi_content::MimiContent;
    use sqlx::SqlitePool;
    use uuid::Uuid;

    use crate::{
        Chat, MessageId,
        chats::{
            messages::persistence::tests::{store_test_chat_message, test_chat_message},
            persistence::tests::test_chat,
        },
        db::access::{DbAccess, WriteConnection},
    };

    use super::*;

    #[sqlx::test]
    async fn delete_edit_history_by_message_id(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let message = test_chat_message(chat.id());
        message.store(pool.write().await?).await?;

        // Create multiple edit history entries
        let mimi_id_1 = MimiId::from_slice(&[1u8; 32])?;
        let mimi_id_2 = MimiId::from_slice(&[2u8; 32])?;
        let edit_content_1 =
            MimiContent::simple_markdown_message("First edit".to_string(), [1; 16]);
        let edit_content_2 =
            MimiContent::simple_markdown_message("Second edit".to_string(), [2; 16]);

        let edit_1 = MessageEdit::new(&mimi_id_1, message.id(), TimeStamp::now(), &edit_content_1);
        let edit_2 = MessageEdit::new(&mimi_id_2, message.id(), TimeStamp::now(), &edit_content_2);
        edit_1.store(pool.write().await?).await?;
        edit_2.store(pool.write().await?).await?;

        // Verify edit history exists
        assert_eq!(
            MessageEdit::find_message_id(pool.read().await?, &mimi_id_1).await?,
            Some(message.id())
        );
        assert_eq!(
            MessageEdit::find_message_id(pool.read().await?, &mimi_id_2).await?,
            Some(message.id())
        );

        // Delete edit history by message ID
        MessageEdit::delete_by_message_id(pool.write().await?, message.id()).await?;

        // Verify edit history is gone
        assert!(
            MessageEdit::find_message_id(pool.read().await?, &mimi_id_1)
                .await?
                .is_none()
        );
        assert!(
            MessageEdit::find_message_id(pool.read().await?, &mimi_id_2)
                .await?
                .is_none()
        );

        // Verify message still exists
        let loaded = crate::ChatMessage::load(pool.read().await?, message.id()).await?;
        assert!(loaded.is_some());

        Ok(())
    }

    #[sqlx::test]
    async fn delete_edit_history_nonexistent_message(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        // Try to delete edit history for a nonexistent message
        let fake_message_id = MessageId::random();
        let result = MessageEdit::delete_by_message_id(pool.write().await?, fake_message_id).await;

        // Should succeed without error (idempotent operation)
        assert!(result.is_ok());

        Ok(())
    }

    /// Editing a message to add or remove a mention updates `mentions_me`.
    #[sqlx::test]
    async fn test_handle_message_edit_recomputes_mentions_me(
        pool: SqlitePool,
    ) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let group_id = chat.group_id();
        let alice = UserId::random("localhost".parse().unwrap());
        let bob = UserId::random("localhost".parse().unwrap());

        // Alice sends a message without a mention
        let alice_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(
                alice.clone(),
                false,
                MimiContent::simple_markdown_message("Hello!".to_string(), [0; 16]),
                group_id,
            ),
        );
        alice_message.store(pool.write().await?).await?;
        assert!(!alice_message.mentions_me());

        // Alice edits the message to mention Bob; from Bob's perspective the
        // flag is now set.
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;
        let edited_content =
            MimiContent::simple_markdown_message(format!("Hello [@Bob]({})!", bob.uri()), [0; 16]);
        let edited_message = handle_message_edit(
            &mut txn,
            group_id,
            [alice.clone(), bob.clone()],
            TimeStamp::now(),
            &alice,
            *alice_message.message().mimi_id().unwrap(),
            edited_content,
            &bob,
        )
        .await?;
        assert!(edited_message.mentions_me());
        assert_eq!(edited_message.mentions(), std::slice::from_ref(&bob));
        edited_message.update(&mut txn).await?;
        let loaded = ChatMessage::load(&mut txn, edited_message.id())
            .await?
            .unwrap();
        assert!(loaded.mentions_me());

        // Deleting the message clears the flag
        let deleted_message = handle_message_edit(
            &mut txn,
            group_id,
            [alice.clone(), bob.clone()],
            TimeStamp::now(),
            &alice,
            *edited_message.message().mimi_id().unwrap(),
            edited_message.null_part_content()?,
            &bob,
        )
        .await?;
        assert!(!deleted_message.mentions_me());
        assert_eq!(deleted_message.mentions(), []);

        Ok(())
    }

    /// An edit mentioning the editing user themself does not set `mentions_me`.
    #[sqlx::test]
    async fn test_handle_message_edit_ignores_self_mention(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let group_id = chat.group_id();
        let alice = UserId::random("localhost".parse().unwrap());

        let alice_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(
                alice.clone(),
                false,
                MimiContent::simple_markdown_message("Hello!".to_string(), [0; 16]),
                group_id,
            ),
        );
        alice_message.store(pool.write().await?).await?;

        // From Alice's own perspective, her edit mentioning herself does not
        // set the flag.
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;
        let edited_content = MimiContent::simple_markdown_message(
            format!("Note to [@self]({})!", alice.uri()),
            [0; 16],
        );
        let edited_message = handle_message_edit(
            &mut txn,
            group_id,
            [alice.clone()],
            TimeStamp::now(),
            &alice,
            *alice_message.message().mimi_id().unwrap(),
            edited_content,
            &alice,
        )
        .await?;
        assert!(!edited_message.mentions_me());

        Ok(())
    }

    /// Editing a message (without deleting) should not update any `in_reply_to` references.
    #[sqlx::test]
    async fn test_handle_message_edit_does_not_update_reply_references(
        pool: SqlitePool,
    ) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let group_id = chat.group_id();
        let domain = "localhost".parse().unwrap();
        let alice = UserId::random(domain);
        let bob = UserId::random("localhost".parse().unwrap());

        // Alice sends a message
        let alice_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(
                alice.clone(),
                false,
                MimiContent::simple_markdown_message("Hello from Alice!".to_string(), [0; 16]),
                group_id,
            ),
        );
        alice_message.store(pool.write().await?).await?;
        let original_alice_mimi_id = *alice_message.message().mimi_id().unwrap();

        // Bob replies to Alice's message
        let mut bob_mimi_content =
            MimiContent::simple_markdown_message("Hello from Bob!".to_string(), [1; 16]);
        bob_mimi_content.in_reply_to = alice_message
            .message()
            .mimi_id()
            .map(|mimi_id| (*mimi_id).into());
        let bob_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(bob.clone(), false, bob_mimi_content, group_id),
        );
        bob_message.store(pool.write().await?).await?;

        // Alice edits her message (no delete)
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;
        let edited_alice_content = MimiContent::simple_markdown_message(
            "Hello from Alice! WITH EDIT".to_string(),
            [0; 16],
        );
        let alice_message = handle_message_edit(
            &mut txn,
            group_id,
            [],
            TimeStamp::now(),
            &alice,
            original_alice_mimi_id,
            edited_alice_content,
            &alice,
        )
        .await?;
        alice_message.update(&mut txn).await?;

        // Bob's in_reply_to should still reference the original MIMI ID
        let bob_message = ChatMessage::load(&mut txn, bob_message.id())
            .await?
            .unwrap();
        assert_eq!(bob_message.in_reply_to().unwrap().0, original_alice_mimi_id);

        Ok(())
    }

    #[sqlx::test]
    #[ignore = "an edit from another chat is applied to the message"]
    async fn test_handle_message_edit_rejects_edit_from_other_chat(
        pool: SqlitePool,
    ) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let alice = UserId::random("localhost".parse().unwrap());
        let original_content =
            MimiContent::simple_markdown_message("Hello from Alice!".to_string(), [0; 16]);
        let alice_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(
                alice.clone(),
                false,
                original_content.clone(),
                chat.group_id(),
            ),
        );
        alice_message.store(pool.write().await?).await?;

        // Alice sends the edit in another group she shares with the receiver.
        let other_group_id = GroupId::from_slice(&[1; 32]);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;
        let result = handle_message_edit(
            &mut txn,
            &other_group_id,
            [],
            TimeStamp::now(),
            &alice,
            *alice_message.message().mimi_id().unwrap(),
            MimiContent::simple_markdown_message("Edited elsewhere".to_string(), [0; 16]),
            &alice,
        )
        .await;
        assert!(result.is_err());

        let loaded = ChatMessage::load(&mut txn, alice_message.id())
            .await?
            .unwrap();
        assert_eq!(loaded.message().mimi_content(), Some(&original_content));

        Ok(())
    }

    /// Deleting a message with no replies should succeed without any side effects.
    #[sqlx::test]
    async fn test_handle_message_delete_without_replies(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let group_id = chat.group_id();
        let domain = "localhost".parse().unwrap();
        let alice = UserId::random(domain);

        // Alice sends a message
        let alice_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(
                alice.clone(),
                false,
                MimiContent::simple_markdown_message("Hello from Alice!".to_string(), [0; 16]),
                group_id,
            ),
        );
        alice_message.store(pool.write().await?).await?;

        // Alice deletes her message
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;
        let alice_message = handle_message_edit(
            &mut txn,
            group_id,
            [],
            TimeStamp::now(),
            &alice,
            *alice_message.message().mimi_id().unwrap(),
            alice_message.null_part_content()?,
            &alice,
        )
        .await?;
        alice_message.update(&mut txn).await?;

        let alice_message = ChatMessage::load(&mut txn, alice_message.id())
            .await?
            .unwrap();
        assert_eq!(alice_message.status(), mimi_content::MessageStatus::Deleted);

        Ok(())
    }

    /// Deleting a message takes its edit history, the reactions on it and its
    /// own reply reference with it.
    #[sqlx::test]
    async fn test_handle_message_delete_purges_leftover_state(
        pool: SqlitePool,
    ) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let group_id = chat.group_id();
        let domain = "localhost".parse().unwrap();
        let alice = UserId::random(domain);
        let bob = UserId::random("localhost".parse().unwrap());

        // Bob sends a message that Alice replies to
        let bob_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(
                bob.clone(),
                false,
                MimiContent::simple_markdown_message("Hello from Bob!".to_string(), [1; 16]),
                group_id,
            ),
        );
        bob_message.store(pool.write().await?).await?;

        let mut alice_content =
            MimiContent::simple_markdown_message("Hello from Alice!".to_string(), [0; 16]);
        alice_content.in_reply_to = bob_message
            .message()
            .mimi_id()
            .map(|mimi_id| (*mimi_id).into());
        let alice_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(alice.clone(), false, alice_content, group_id),
        );
        alice_message.store(pool.write().await?).await?;
        let alice_mimi_id = *alice_message.message().mimi_id().unwrap();

        // An earlier version of Alice's message, and Bob's reaction to it
        let superseded_mimi_id = MimiId::from_slice(&[7u8; 32])?;
        let superseded_content =
            MimiContent::simple_markdown_message("Earlier version".to_string(), [2; 16]);
        MessageEdit::new(
            &superseded_mimi_id,
            alice_message.id(),
            TimeStamp::now(),
            &superseded_content,
        )
        .store(pool.write().await?)
        .await?;

        Reaction::new(
            MimiId::from_slice(&[8u8; 32])?,
            alice_mimi_id,
            chat.id(),
            bob.clone(),
            "👍".to_string(),
            TimeStamp::now(),
        )
        .store(pool.write().await?)
        .await?;

        // A reaction Bob applied before Alice's edit, still targeting the
        // superseded version
        Reaction::new(
            MimiId::from_slice(&[9u8; 32])?,
            superseded_mimi_id,
            chat.id(),
            bob.clone(),
            "🎉".to_string(),
            TimeStamp::now(),
        )
        .store(pool.write().await?)
        .await?;

        // Alice deletes her message
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;
        let alice_message = handle_message_edit(
            &mut txn,
            group_id,
            [],
            TimeStamp::now(),
            &alice,
            alice_mimi_id,
            alice_message.null_part_content()?,
            &alice,
        )
        .await?;
        alice_message.update(&mut txn).await?;

        assert!(
            MessageEdit::find_message_id(&mut txn, &superseded_mimi_id)
                .await?
                .is_none()
        );
        assert!(
            Reaction::load_by_target(&mut txn, &alice_mimi_id)
                .await?
                .is_empty()
        );
        assert!(
            Reaction::load_by_target(&mut txn, &superseded_mimi_id)
                .await?
                .is_empty()
        );

        let alice_message = ChatMessage::load(&mut txn, alice_message.id())
            .await?
            .unwrap();
        assert_eq!(alice_message.in_reply_to(), None);
        assert!(alice_message.reactions().is_empty());

        Ok(())
    }

    #[sqlx::test]
    async fn test_handle_message_edit_drops_superseded_receipts(
        pool: SqlitePool,
    ) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;
        let group_id = chat.group_id();
        let bob = UserId::random("localhost".parse().unwrap());

        let bob_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(
                bob.clone(),
                true,
                MimiContent::simple_markdown_message("Hello from Bob!".to_string(), [1; 16]),
                group_id,
            ),
        );
        bob_message.store(pool.write().await?).await?;
        let original_mimi_id = *bob_message.message().mimi_id().unwrap();

        // Receipts for the original are queued but not sent yet
        for status in [MessageStatus::Delivered, MessageStatus::Read] {
            ReceiptQueue::new(bob_message.id(), status)
                .enqueue(pool.write().await?, chat.id(), &original_mimi_id)
                .await?;
        }

        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;
        let edited = handle_message_edit(
            &mut txn,
            group_id,
            [],
            TimeStamp::now(),
            &bob,
            original_mimi_id,
            MimiContent::simple_markdown_message("Edited by Bob".to_string(), [2; 16]),
            &bob,
        )
        .await?;
        edited.update(&mut txn).await?;
        txn.commit().await?;

        let queued =
            ReceiptQueue::dequeue(pool.write().await?, Uuid::new_v4(), TimeStamp::now()).await?;
        assert!(
            queued.is_none(),
            "receipts for the replaced version were kept"
        );
        Ok(())
    }

    /// Rows deleted by older client versions kept their edit history, edit
    /// timestamp and reply reference, and a peer's status report may have
    /// overwritten their deleted status. The open-time sweep purges them by
    /// content while leaving live edited messages alone.
    #[sqlx::test]
    async fn test_purge_stale_deleted_messages(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let group_id = chat.group_id();
        let alice = UserId::random("localhost".parse().unwrap());
        let bob = UserId::random("localhost".parse().unwrap());

        // Bob sends a message that Alice replies to
        let bob_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(
                bob.clone(),
                false,
                MimiContent::simple_markdown_message("Hello from Bob!".to_string(), [1; 16]),
                group_id,
            ),
        );
        bob_message.store(pool.write().await?).await?;

        let mut alice_content =
            MimiContent::simple_markdown_message("Hello from Alice!".to_string(), [0; 16]);
        alice_content.in_reply_to = bob_message
            .message()
            .mimi_id()
            .map(|mimi_id| (*mimi_id).into());
        let mut alice_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(alice.clone(), false, alice_content, group_id),
        );
        alice_message.store(pool.write().await?).await?;

        // An earlier version of Alice's message, and Bob's reaction to it
        let superseded_mimi_id = MimiId::from_slice(&[7u8; 32])?;
        let superseded_content =
            MimiContent::simple_markdown_message("Earlier version".to_string(), [2; 16]);
        MessageEdit::new(
            &superseded_mimi_id,
            alice_message.id(),
            TimeStamp::now(),
            &superseded_content,
        )
        .store(pool.write().await?)
        .await?;

        Reaction::new(
            MimiId::from_slice(&[8u8; 32])?,
            superseded_mimi_id,
            chat.id(),
            bob.clone(),
            "👍".to_string(),
            TimeStamp::now(),
        )
        .store(pool.write().await?)
        .await?;

        // Alice's message deleted the way older versions did it: placeholder
        // content, an edit time stamped, and the deleted status later
        // overwritten by a peer's status report
        let null_content = alice_message.null_part_content()?;
        alice_message.set_content_message(ContentMessage::new(
            alice.clone(),
            true,
            null_content,
            group_id,
        ));
        alice_message.set_edited_at(TimeStamp::now());
        alice_message.set_status(mimi_content::MessageStatus::Read);
        alice_message.update(pool.write().await?).await?;

        // A live edited message from Bob that the sweep must leave alone
        let mut edited_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(
                bob.clone(),
                false,
                MimiContent::simple_markdown_message("Edited version".to_string(), [3; 16]),
                group_id,
            ),
        );
        edited_message.store(pool.write().await?).await?;
        let edited_superseded_mimi_id = MimiId::from_slice(&[11u8; 32])?;
        MessageEdit::new(
            &edited_superseded_mimi_id,
            edited_message.id(),
            TimeStamp::now(),
            &MimiContent::simple_markdown_message("Original version".to_string(), [4; 16]),
        )
        .store(pool.write().await?)
        .await?;
        edited_message.set_edited_at(TimeStamp::now());
        edited_message.update(pool.write().await?).await?;

        purge_stale_deleted_messages(pool.write().await?).await?;

        assert!(
            MessageEdit::find_message_id(pool.read().await?, &superseded_mimi_id)
                .await?
                .is_none()
        );
        assert!(
            Reaction::load_by_target(pool.read().await?, &superseded_mimi_id)
                .await?
                .is_empty()
        );
        let alice_message = ChatMessage::load(pool.read().await?, alice_message.id())
            .await?
            .unwrap();
        assert_eq!(alice_message.in_reply_to(), None);
        assert_eq!(alice_message.edited_at(), None);
        assert_eq!(alice_message.status(), mimi_content::MessageStatus::Deleted);

        assert_eq!(
            MessageEdit::find_message_id(pool.read().await?, &edited_superseded_mimi_id).await?,
            Some(edited_message.id())
        );
        let edited_message = ChatMessage::load(pool.read().await?, edited_message.id())
            .await?
            .unwrap();
        assert!(edited_message.edited_at().is_some());

        Ok(())
    }

    /// The migration drops reactions whose target resolves through neither a
    /// message nor its edit history, and keeps reactions targeting superseded
    /// versions of live edited messages.
    #[sqlx::test]
    async fn test_purge_migration_keeps_reactions_resolvable_through_edits(
        pool: SqlitePool,
    ) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let message = test_chat_message(chat.id());
        message.store(pool.write().await?).await?;
        let current_mimi_id = *message.message().mimi_id().unwrap();

        // An earlier version of the live message
        let superseded_mimi_id = MimiId::from_slice(&[7u8; 32])?;
        MessageEdit::new(
            &superseded_mimi_id,
            message.id(),
            TimeStamp::now(),
            &MimiContent::simple_markdown_message("Earlier version".to_string(), [2; 16]),
        )
        .store(pool.write().await?)
        .await?;

        // A target matching neither table, left by a deletion that took the
        // message row and its edit history with it
        let dangling_mimi_id = MimiId::from_slice(&[6u8; 32])?;

        let sender = UserId::random("localhost".parse().unwrap());
        for (reaction_id, target) in [
            ([8u8; 32], current_mimi_id),
            ([9u8; 32], superseded_mimi_id),
            ([10u8; 32], dangling_mimi_id),
        ] {
            Reaction::new(
                MimiId::from_slice(&reaction_id)?,
                target,
                chat.id(),
                sender.clone(),
                "👍".to_string(),
                TimeStamp::now(),
            )
            .store(pool.write().await?)
            .await?;
        }

        let mut connection = pool.write().await?;
        sqlx::raw_sql(include_str!(
            "../../../migrations/20260811120000_purge_deleted_message_state.sql"
        ))
        .execute(connection.as_mut())
        .await?;
        drop(connection);

        assert_eq!(
            Reaction::load_by_target(pool.read().await?, &current_mimi_id)
                .await?
                .len(),
            1
        );
        assert_eq!(
            Reaction::load_by_target(pool.read().await?, &superseded_mimi_id)
                .await?
                .len(),
            1
        );
        assert!(
            Reaction::load_by_target(pool.read().await?, &dangling_mimi_id)
                .await?
                .is_empty()
        );

        Ok(())
    }

    /// When multiple messages reply to the same message, deleting it should update all of their
    /// `in_reply_to` references.
    #[sqlx::test]
    async fn test_handle_message_delete_updates_multiple_replies(
        pool: SqlitePool,
    ) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let group_id = chat.group_id();
        let domain = "localhost".parse().unwrap();
        let alice = UserId::random(domain);
        let bob = UserId::random("localhost".parse().unwrap());
        let carol = UserId::random("localhost".parse().unwrap());

        // Alice sends a message
        let alice_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(
                alice.clone(),
                false,
                MimiContent::simple_markdown_message("Hello from Alice!".to_string(), [0; 16]),
                group_id,
            ),
        );
        alice_message.store(pool.write().await?).await?;

        // Bob replies to Alice's message
        let mut bob_mimi_content =
            MimiContent::simple_markdown_message("Reply from Bob!".to_string(), [1; 16]);
        bob_mimi_content.in_reply_to = alice_message
            .message()
            .mimi_id()
            .map(|mimi_id| (*mimi_id).into());
        let bob_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(bob.clone(), false, bob_mimi_content, group_id),
        );
        bob_message.store(pool.write().await?).await?;

        // Carol also replies to Alice's message
        let mut carol_mimi_content =
            MimiContent::simple_markdown_message("Reply from Carol!".to_string(), [2; 16]);
        carol_mimi_content.in_reply_to = alice_message
            .message()
            .mimi_id()
            .map(|mimi_id| (*mimi_id).into());
        let carol_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(carol.clone(), false, carol_mimi_content, group_id),
        );
        carol_message.store(pool.write().await?).await?;

        // Alice deletes her message
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;
        let alice_message = handle_message_edit(
            &mut txn,
            group_id,
            [],
            TimeStamp::now(),
            &alice,
            *alice_message.message().mimi_id().unwrap(),
            alice_message.null_part_content()?,
            &alice,
        )
        .await?;
        alice_message.update(&mut txn).await?;

        // Both Bob's and Carol's in_reply_to should reference Alice's deleted MIMI ID
        let deleted_mimi_id = alice_message.message().mimi_id().unwrap();
        let bob_message = ChatMessage::load(&mut txn, bob_message.id())
            .await?
            .unwrap();
        let carol_message = ChatMessage::load(&mut txn, carol_message.id())
            .await?
            .unwrap();
        assert_eq!(&bob_message.in_reply_to().unwrap().0, deleted_mimi_id);
        assert_eq!(&carol_message.in_reply_to().unwrap().0, deleted_mimi_id);

        Ok(())
    }

    /// If a message is edited and then another user replies to the *edited* version, deleting the
    /// message should still update the reply's `in_reply_to` reference.
    #[sqlx::test]
    async fn test_handle_message_delete_updates_reply_to_edited_message(
        pool: SqlitePool,
    ) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let group_id = chat.group_id();
        let domain = "localhost".parse().unwrap();
        let alice = UserId::random(domain);
        let bob = UserId::random("localhost".parse().unwrap());

        // Alice sends a message
        let alice_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(
                alice.clone(),
                false,
                MimiContent::simple_markdown_message("Hello from Alice!".to_string(), [0; 16]),
                group_id,
            ),
        );
        alice_message.store(pool.write().await?).await?;

        // Alice edits her message -- the MIMI ID changes
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;
        let edited_alice_content = MimiContent::simple_markdown_message(
            "Hello from Alice! WITH EDIT".to_string(),
            [0; 16],
        );
        let alice_message = handle_message_edit(
            &mut txn,
            group_id,
            [],
            TimeStamp::now(),
            &alice,
            *alice_message.message().mimi_id().unwrap(),
            edited_alice_content,
            &alice,
        )
        .await?;
        alice_message.update(&mut txn).await?;
        txn.commit().await?;

        // Bob replies to the *edited* version of Alice's message
        let edited_alice_mimi_id = *alice_message.message().mimi_id().unwrap();
        let mut bob_mimi_content =
            MimiContent::simple_markdown_message("Reply to edited message!".to_string(), [1; 16]);
        bob_mimi_content.in_reply_to = Some(edited_alice_mimi_id.into());
        let bob_message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            TimeStamp::now(),
            ContentMessage::new(bob.clone(), false, bob_mimi_content, group_id),
        );
        bob_message.store(pool.write().await?).await?;

        // Alice deletes her (edited) message
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;
        let alice_message = ChatMessage::load(&mut txn, alice_message.id())
            .await?
            .unwrap();
        let alice_message = handle_message_edit(
            &mut txn,
            group_id,
            [],
            TimeStamp::now(),
            &alice,
            *alice_message.message().mimi_id().unwrap(),
            alice_message.null_part_content()?,
            &alice,
        )
        .await?;
        alice_message.update(&mut txn).await?;

        // Bob's in_reply_to should reference Alice's deleted MIMI ID (not the edited one)
        let deleted_mimi_id = alice_message.message().mimi_id().unwrap();
        let bob_message = ChatMessage::load(&mut txn, bob_message.id())
            .await?
            .unwrap();
        assert_eq!(&bob_message.in_reply_to().unwrap().0, deleted_mimi_id);

        Ok(())
    }

    #[test]
    fn edit_limits() {
        let sent_at = Utc::now();
        let last_moment = sent_at + EDIT_WINDOW - TimeDelta::seconds(1);
        assert_eq!(
            check_edit_limits(sent_at, MAX_EDITS - 1, last_moment, EDIT_WINDOW),
            Ok(())
        );
        assert_eq!(
            check_edit_limits(sent_at, MAX_EDITS, sent_at, EDIT_WINDOW),
            Err(MessageEditError::LimitReached)
        );
        assert_eq!(
            check_edit_limits(sent_at, 0, sent_at + EDIT_WINDOW, EDIT_WINDOW),
            Err(MessageEditError::WindowPassed)
        );
    }

    async fn receive_edit(
        pool: &DbAccess,
        chat: &Chat,
        message: &ChatMessage,
        content: MimiContent,
        ds_timestamp: TimeStamp,
    ) -> anyhow::Result<ChatMessage> {
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;
        let own_user_id = UserId::random("localhost".parse().unwrap());
        let edited = handle_message_edit(
            &mut txn,
            chat.group_id(),
            [],
            ds_timestamp,
            message.message().sender().unwrap(),
            *message.message().mimi_id().unwrap(),
            content,
            &own_user_id,
        )
        .await?;
        edited.update(&mut txn).await?;
        txn.commit().await?;
        Ok(edited)
    }

    fn text(text: &str) -> MimiContent {
        MimiContent::simple_markdown_message(text.to_owned(), [0; 16])
    }

    #[sqlx::test]
    async fn incoming_edit_beyond_limit_is_rejected(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let chat = test_chat();
        chat.store(pool.write().await?).await?;
        let alice = UserId::random("localhost".parse().unwrap());

        let mut message =
            store_test_chat_message(&pool, &chat, &alice, true, TimeStamp::now()).await?;
        for edit in 1..=MAX_EDITS {
            let content = text(&format!("v{edit}"));
            message = receive_edit(&pool, &chat, &message, content, TimeStamp::now()).await?;
        }

        let error = receive_edit(&pool, &chat, &message, text("v11"), TimeStamp::now())
            .await
            .unwrap_err();
        assert_eq!(
            error.downcast_ref::<MessageEditError>(),
            Some(&MessageEditError::LimitReached)
        );

        let loaded = ChatMessage::load(pool.read().await?, message.id())
            .await?
            .unwrap();
        let rendered = loaded
            .message()
            .mimi_content()
            .unwrap()
            .string_rendering()?;
        assert_eq!(rendered, format!("v{MAX_EDITS}"));
        assert_eq!(loaded.edits_left(), 0);
        assert_eq!(loaded.editable_until(), None);

        Ok(())
    }

    #[sqlx::test]
    async fn incoming_edit_after_window_is_rejected(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let chat = test_chat();
        chat.store(pool.write().await?).await?;
        let alice = UserId::random("localhost".parse().unwrap());

        let sent_at = TimeStamp::from(Utc::now() - TimeDelta::days(2));
        let message = store_test_chat_message(&pool, &chat, &alice, true, sent_at).await?;

        // An edit that reaches the DS shortly after the window still applies.
        let late = TimeStamp::from(*sent_at + EDIT_WINDOW + EDIT_WINDOW_GRACE / 2);
        let message = receive_edit(&pool, &chat, &message, text("v1"), late).await?;

        let too_late = TimeStamp::from(*sent_at + EDIT_WINDOW + EDIT_WINDOW_GRACE);
        let error = receive_edit(&pool, &chat, &message, text("v2"), too_late)
            .await
            .unwrap_err();
        assert_eq!(
            error.downcast_ref::<MessageEditError>(),
            Some(&MessageEditError::WindowPassed)
        );

        // Deleting is not bound to the window.
        let deletion = message.null_part_content()?;
        let deleted = receive_edit(&pool, &chat, &message, deletion, TimeStamp::now()).await?;
        assert!(deleted.message().is_deleted());

        Ok(())
    }

    #[sqlx::test]
    async fn incoming_edit_of_deleted_message_is_rejected(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let chat = test_chat();
        chat.store(pool.write().await?).await?;
        let alice = UserId::random("localhost".parse().unwrap());

        let message = store_test_chat_message(&pool, &chat, &alice, true, TimeStamp::now()).await?;
        let deletion = message.null_part_content()?;
        let deleted = receive_edit(&pool, &chat, &message, deletion, TimeStamp::now()).await?;

        let result = receive_edit(&pool, &chat, &deleted, text("back"), TimeStamp::now()).await;
        assert!(result.is_err());
        let loaded = ChatMessage::load(pool.read().await?, message.id())
            .await?
            .unwrap();
        assert!(loaded.message().is_deleted());

        Ok(())
    }

    #[sqlx::test]
    async fn edits_count_against_the_allowance(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let chat = test_chat();
        chat.store(pool.write().await?).await?;
        let alice = UserId::random("localhost".parse().unwrap());

        let sent_at = TimeStamp::from(Utc::now() - TimeDelta::hours(1));
        let first_edit_at = TimeStamp::from(*sent_at + TimeDelta::minutes(10));
        let second_edit_at = TimeStamp::from(*sent_at + TimeDelta::minutes(20));
        let message = store_test_chat_message(&pool, &chat, &alice, true, sent_at).await?;
        let message = receive_edit(&pool, &chat, &message, text("v1"), first_edit_at).await?;
        receive_edit(&pool, &chat, &message, text("v2"), second_edit_at).await?;

        let loaded = ChatMessage::load(pool.read().await?, message.id())
            .await?
            .unwrap();
        assert_eq!(loaded.edits_left(), MAX_EDITS - 2);
        assert_eq!(loaded.editable_until(), Some(*sent_at + EDIT_WINDOW));

        Ok(())
    }

    fn texts(versions: &[MessageVersion]) -> Vec<String> {
        versions
            .iter()
            .map(|version| version.content.string_rendering().unwrap())
            .collect()
    }

    #[sqlx::test]
    async fn versions_are_listed_oldest_first(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let chat = test_chat();
        chat.store(pool.write().await?).await?;
        let alice = UserId::random("localhost".parse().unwrap());

        let sent_at = TimeStamp::from(Utc::now() - TimeDelta::hours(1));
        let first_edit_at = TimeStamp::from(*sent_at + TimeDelta::minutes(10));
        let second_edit_at = TimeStamp::from(*sent_at + TimeDelta::minutes(20));
        let message = store_test_chat_message(&pool, &chat, &alice, true, sent_at).await?;
        let message = receive_edit(&pool, &chat, &message, text("v1"), first_edit_at).await?;
        receive_edit(&pool, &chat, &message, text("v2"), second_edit_at).await?;

        let loaded = ChatMessage::load(pool.read().await?, message.id())
            .await?
            .unwrap();
        let versions = load_versions(pool.read().await?, &loaded).await?;
        assert_eq!(texts(&versions), ["v0", "v1", "v2"]);
        let created_at: Vec<_> = versions.iter().map(|version| version.created_at).collect();
        assert_eq!(created_at, [sent_at, first_edit_at, second_edit_at]);

        Ok(())
    }

    #[sqlx::test]
    async fn unedited_message_has_one_version(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let chat = test_chat();
        chat.store(pool.write().await?).await?;
        let alice = UserId::random("localhost".parse().unwrap());

        let sent_at = TimeStamp::now();
        let message = store_test_chat_message(&pool, &chat, &alice, true, sent_at).await?;

        let versions = load_versions(pool.read().await?, &message).await?;
        assert_eq!(texts(&versions), ["v0"]);
        assert_eq!(versions[0].created_at, sent_at);

        Ok(())
    }

    #[sqlx::test]
    async fn confirming_own_edit_stamps_ds_time(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let chat = test_chat();
        chat.store(pool.write().await?).await?;
        let alice = UserId::random("localhost".parse().unwrap());

        let mut message =
            store_test_chat_message(&pool, &chat, &alice, true, TimeStamp::now()).await?;
        let original_content = message.message().mimi_content().unwrap().clone();
        let original_mimi_id = *message.message().mimi_id().unwrap();
        let edited_at = TimeStamp::from(Utc::now() - TimeDelta::minutes(5));
        MessageEdit::new(
            &original_mimi_id,
            message.id(),
            edited_at,
            &original_content,
        )
        .store(pool.write().await?)
        .await?;
        let mut edit = text("v1");
        edit.replaces = Some(original_mimi_id.into());
        message.set_content_message(ContentMessage::new(alice, false, edit, chat.group_id()));

        let ds_timestamp = TimeStamp::now();
        confirm_own_edit(pool.write().await?, &message, ds_timestamp).await?;

        let edits = MessageEdit::load_by_message_id(pool.read().await?, message.id()).await?;
        assert_eq!(edits, [(ds_timestamp, original_content)]);

        Ok(())
    }
}
