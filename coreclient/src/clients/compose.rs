// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::pin::Pin;

use aircommon::{crypto::secrets::Secret, identifiers::MimiId};
use anyhow::{Context, bail, ensure};
use chrono::Utc;
use mimi_content::{
    Disposition, MessageStatus, MimiContent, NestedPart, content_container::PartSemantics,
};
use tracing::warn;

use crate::{
    AttachmentContent, AttachmentId, AttachmentProgress, AttachmentStatus, BlockedContactError,
    Chat, ChatId, ChatMessage, ContentMessage, MarkChatAsRead, MessageId, PartIndex,
    UploadTaskError,
    chats::messages::content::{MimiContentExt as _, is_caption_slot},
    clients::{
        CoreUser,
        attachment::{
            AttachmentRecord, AttachmentTransferRecord, MessageAttachmentRecord, NewAttachment,
            persistence::{AttachmentRole, TransferFailure, UploadSourceRecord},
            process::AttachmentPart,
            stage::StagedAttachment,
            thumbnail::store_ready_thumbnail,
            upload::{
                AttachmentMetadata, AttachmentSource, AttachmentSpec,
                hold_message_with_failed_upload,
            },
        },
        message::UnsentContent,
    },
    link_preview::{self, CardImage, FetchedLinkPreview},
    media_type,
    utils::image::SourceThumbnail,
};

impl CoreUser {
    pub fn compose(&self, chat_id: ChatId) -> MessageComposer<'_> {
        MessageComposer {
            core_user: self,
            chat_id,
            text: None,
            in_reply_to: None,
            replaces: None,
            link_preview: None,
            attachments: Vec::new(),
            mark_as_read: MarkChatAsRead::Yes,
        }
    }

    /// Restarts the failed uploads of a held message and queues it again.
    ///
    /// An upload that failed before its attachment was processed restarts from
    /// its source file. Fails without a change if that file is unknown or gone,
    /// because there is nothing to upload again.
    pub async fn retry_message(&self, message_id: MessageId) -> anyhow::Result<Vec<UploadHandle>> {
        let (chat_id, uploads) = self
            .db()
            .with_write_transaction(async |txn| -> anyhow::Result<_> {
                let mut message = ChatMessage::load(&mut *txn, message_id)
                    .await?
                    .context("Message not found")?;
                ensure!(!message.is_sent(), "Message is already sent");
                ensure!(
                    !AttachmentTransferRecord::has_active_upload(&mut *txn, message_id).await?,
                    "Message is still uploading"
                );
                let chat_id = message.chat_id();

                let failed =
                    AttachmentTransferRecord::load_failed_uploads(&mut *txn, message_id).await?;
                let mut uploads = Vec::with_capacity(failed.len());
                for attachment_id in failed {
                    let reference = MessageAttachmentRecord::load_first(&mut *txn, attachment_id)
                        .await?
                        .context("Attachment without a message")?;
                    let source = match AttachmentRecord::load_content(&mut *txn, attachment_id)
                        .await?
                    {
                        AttachmentContent::UploadFailed(bytes) => {
                            AttachmentSource::Processed(bytes)
                        }
                        _ => {
                            let record = UploadSourceRecord::load(&mut *txn, attachment_id).await?;
                            let source = match record {
                                Some(record) => {
                                    AttachmentSource::recorded(record, &reference).await
                                }
                                None => None,
                            };
                            source.with_context(|| {
                                format!("Attachment {attachment_id} has no content to upload")
                            })?
                        }
                    };
                    uploads.push((reference, source));
                }

                let now = Utc::now();
                for (reference, _source) in &uploads {
                    AttachmentTransferRecord::restart_upload(
                        &mut *txn,
                        reference.attachment_id,
                        now,
                    )
                    .await?;
                }
                // Holding the message marked it as failed
                message.set_status(MessageStatus::Unread);
                message.update(&mut *txn).await?;
                self.outbound_service()
                    .enqueue_chat_message_in_chat(txn, chat_id, message_id)
                    .await?;

                Ok((chat_id, uploads))
            })
            .await?;

        Ok(uploads
            .into_iter()
            .map(|(reference, source)| self.upload_handle(chat_id, reference, source))
            .collect())
    }

    /// Sends a held message without the attachments whose upload failed.
    ///
    /// The failed attachments are removed from the message. Fails if the
    /// message would be left empty.
    pub async fn send_without_failed_attachments(
        &self,
        message_id: MessageId,
    ) -> anyhow::Result<()> {
        self.db()
            .with_write_transaction(async |txn| -> anyhow::Result<()> {
                let mut message = ChatMessage::load(&mut *txn, message_id)
                    .await?
                    .context("Message not found")?;
                ensure!(!message.is_sent(), "Message is already sent");
                ensure!(
                    !AttachmentTransferRecord::has_active_upload(&mut *txn, message_id).await?,
                    "Message is still uploading"
                );
                let chat_id = message.chat_id();

                let failed =
                    AttachmentTransferRecord::load_failed_uploads(&mut *txn, message_id).await?;
                ensure!(!failed.is_empty(), "Message has no failed attachment");
                let mut failed_parts = Vec::with_capacity(failed.len());
                for attachment_id in failed {
                    let reference = MessageAttachmentRecord::load_first(&mut *txn, attachment_id)
                        .await?
                        .context("Attachment without a message")?;
                    failed_parts.push(reference.part_index);
                }

                let original = message
                    .message()
                    .mimi_content()
                    .context("Attachment message without content")?;
                let (content, moved) = without_failed_attachments(original, &failed_parts)?;

                // The triggers and cascades delete the attachments and their
                // transfers, content, remote records and thumbnails
                for part_index in failed_parts {
                    MessageAttachmentRecord::delete(&mut *txn, message_id, part_index).await?;
                }
                // Ascending order: an index only decreases and moves to a free slot
                for (from, to) in moved {
                    MessageAttachmentRecord::update_part_index(&mut *txn, message_id, from, to)
                        .await?;
                }

                let is_final = AttachmentPart::collect(&content)?
                    .iter()
                    .all(AttachmentPart::is_processed);
                ensure!(is_final, "all failed attachments were removed");

                let group_id = Chat::load_group_id(&mut *txn, chat_id)
                    .await?
                    .context("Group of the message is gone")?;
                message.set_content_message(ContentMessage::new(
                    self.user_id().clone(),
                    false,
                    content,
                    &group_id,
                ));
                // Holding the message marked it as failed
                message.set_status(MessageStatus::Unread);
                message.update(&mut *txn).await?;
                self.outbound_service()
                    .enqueue_chat_message_in_chat(txn, chat_id, message_id)
                    .await?;
                Ok(())
            })
            .await
    }

    /// Restarts the uploads of queued messages that a killed process left
    /// running.
    ///
    /// An upload without stored content restarts from its source file. Without
    /// a source file it is failed, which holds its message.
    pub async fn resume_interrupted_uploads(&self) -> anyhow::Result<Vec<UploadHandle>> {
        let uploads = self
            .db()
            .with_write_transaction(async |txn| -> anyhow::Result<_> {
                let interrupted = AttachmentTransferRecord::load_active_uploads(&mut *txn).await?;
                let now = Utc::now();
                let mut uploads = Vec::with_capacity(interrupted.len());
                for (chat_id, attachment_id) in interrupted {
                    let Some(reference) =
                        MessageAttachmentRecord::load_first(&mut *txn, attachment_id).await?
                    else {
                        continue;
                    };
                    let source = match AttachmentRecord::load_content(&mut *txn, attachment_id)
                        .await?
                    {
                        AttachmentContent::Uploading(bytes) => {
                            Some(AttachmentSource::Processed(bytes))
                        }
                        _ => match UploadSourceRecord::load(&mut *txn, attachment_id).await? {
                            Some(record) => AttachmentSource::recorded(record, &reference).await,
                            None => None,
                        },
                    };
                    match source {
                        Some(source) => {
                            AttachmentTransferRecord::restart_upload(&mut *txn, attachment_id, now)
                                .await?;
                            uploads.push((chat_id, reference, source));
                        }
                        None => {
                            AttachmentTransferRecord::fail_upload(
                                &mut *txn,
                                attachment_id,
                                TransferFailure::Unknown,
                            )
                            .await?;
                            hold_message_with_failed_upload(txn, reference.message_id).await?;
                        }
                    }
                }
                Ok(uploads)
            })
            .await?;

        Ok(uploads
            .into_iter()
            .map(|(chat_id, reference, source)| self.upload_handle(chat_id, reference, source))
            .collect())
    }

    /// Handle of the upload of an attachment that is stored with its message.
    fn upload_handle(
        &self,
        chat_id: ChatId,
        reference: MessageAttachmentRecord,
        source: AttachmentSource,
    ) -> UploadHandle {
        let (progress_tx, progress) = AttachmentProgress::new();
        UploadHandle {
            attachment_id: reference.attachment_id,
            progress,
            task: Box::pin(self.upload_message_attachment(chat_id, reference, source, progress_tx)),
        }
    }
}

#[must_use]
pub struct MessageComposer<'a> {
    core_user: &'a CoreUser,
    chat_id: ChatId,
    text: Option<String>,
    in_reply_to: Option<MimiId>,
    replaces: Option<ChatMessage>,
    link_preview: Option<ComposedLinkPreview>,
    attachments: Vec<StagedAttachment>,
    mark_as_read: MarkChatAsRead,
}

#[derive(Debug)]
pub enum ComposedLinkPreview {
    /// A newly fetched card.
    ///
    /// Uploads its image, if it has one.
    Fetched(FetchedLinkPreview),
    /// The card of the replaced message.
    ///
    /// Only valid with `replaces`.
    Original,
}

impl MessageComposer<'_> {
    pub fn text(mut self, markdown: String) -> Self {
        self.text = Some(markdown);
        self
    }

    pub fn in_reply_to(mut self, mimi_id: impl Into<Option<MimiId>>) -> Self {
        self.in_reply_to = mimi_id.into();
        self
    }

    pub fn replaces(mut self, original: impl Into<Option<ChatMessage>>) -> Self {
        self.replaces = original.into();
        self
    }

    pub fn link_preview(mut self, preview: impl Into<Option<ComposedLinkPreview>>) -> Self {
        self.link_preview = preview.into();
        self
    }

    pub fn attachment(mut self, staged: StagedAttachment) -> Self {
        self.attachments.push(staged);
        self
    }

    pub fn mark_as_read(mut self, mark_as_read: MarkChatAsRead) -> Self {
        self.mark_as_read = mark_as_read;
        self
    }

    pub async fn send(mut self) -> anyhow::Result<ComposedMessage> {
        let core_user = self.core_user;
        let message_id = match &self.replaces {
            Some(original) => original.id(),
            None => MessageId::random(),
        };

        // checked before any image is decoded
        let shape = self.verify_shape()?;

        // pure, fails before anything is stored
        let Layout { content, uploads } = self.build_layout(shape, message_id)?;

        // size and hash of a file are unknown until it is processed
        let is_provisional = uploads
            .iter()
            .any(|upload| matches!(upload.source, AttachmentSource::File { .. }));

        let message = core_user
            .db()
            .with_write_transaction(async |txn| {
                let (group_id, is_blocked) =
                    Chat::load_group_id_and_is_blocked(&mut *txn, self.chat_id)
                        .await?
                        .with_context(|| format!("Can't find chat with id {}", self.chat_id))?;
                if is_blocked {
                    bail!(BlockedContactError);
                }

                let is_edit = self.replaces.is_some();
                let keeps_card = matches!(self.link_preview, Some(ComposedLinkPreview::Original));

                let message = if is_provisional {
                    // no Mimi ID yet
                    core_user
                        .store_provisional_message(
                            txn,
                            self.chat_id,
                            &group_id,
                            message_id,
                            content,
                            self.mark_as_read,
                        )
                        .await?
                } else {
                    let message = UnsentContent {
                        chat_id: self.chat_id,
                        message_id,
                        content,
                    }
                    .store_unsent_message(&mut *txn, core_user.user_id(), &group_id, self.replaces)
                    .await?;
                    core_user
                        .mark_as_read_until_message(&mut *txn, &message, self.mark_as_read)
                        .await?;
                    message
                };

                // old card goes unless the edit keeps the card
                if is_edit && !keeps_card {
                    MessageAttachmentRecord::delete_by_role(
                        &mut *txn,
                        message_id,
                        AttachmentRole::Preview,
                    )
                    .await?;
                }

                // Only a message with uploads needs its parts
                let parts = match (uploads.is_empty(), message.message().mimi_content()) {
                    (false, Some(content)) => AttachmentPart::collect(content)?,
                    _ => Vec::new(),
                };
                for upload in &uploads {
                    let attachment_id = upload.attachment.attachment_id;
                    match &upload.source {
                        AttachmentSource::File { file, .. } => {
                            upload.attachment.store(&mut *txn, None).await?;
                            // A path we do not own may change content before a
                            // retry, so only an owned file is recorded
                            if file.is_owned() {
                                match file.path().to_str() {
                                    Some(path) => {
                                        AttachmentTransferRecord::set_source(
                                            &mut *txn,
                                            attachment_id,
                                            path,
                                        )
                                        .await?;
                                    }
                                    None => warn!(%attachment_id, "Source path is not UTF-8"),
                                }
                            }
                        }
                        AttachmentSource::Processed(bytes) => {
                            upload.attachment.store(&mut *txn, Some(bytes)).await?;
                            let remote = parts
                                .iter()
                                .find(|part| part.index == upload.attachment.part_index)
                                .and_then(AttachmentPart::remote)
                                .context("upload without its part")?;
                            remote.store(&mut *txn, attachment_id).await?;
                        }
                    }
                    if let Some(thumbnail) = &upload.thumbnail {
                        store_ready_thumbnail(&mut *txn, attachment_id, thumbnail.bytes()).await?;
                    }
                }

                // held back by a gate in `ChatMessageQueue::dequeue` while uploads run
                core_user
                    .outbound_service()
                    .enqueue_chat_message_in_chat(txn, self.chat_id, message_id)
                    .await?;

                Ok(message)
            })
            .await?;

        // The database owns a recorded file now, so that a dropped upload task
        // leaves it for a retry
        for upload in &uploads {
            if let AttachmentSource::File { file, .. } = &upload.source
                && file.is_owned()
                && file.path().to_str().is_some()
            {
                file.keep();
            }
        }

        let uploads = uploads
            .into_iter()
            .map(|upload| {
                core_user.upload_handle(self.chat_id, upload.attachment.reference(), upload.source)
            })
            .collect();

        Ok(ComposedMessage { message, uploads })
    }

    /// Checks that the parts of the composer fit together.
    ///
    /// Moves the text and the attachments into the shape.
    fn verify_shape(&mut self) -> anyhow::Result<Shape> {
        ensure!(
            self.replaces.is_none() || self.attachments.is_empty(),
            "an edit cannot add attachments"
        );
        ensure!(
            self.link_preview.is_none() || self.attachments.is_empty(),
            "link preview and attachments are mutually exclusive"
        );

        let attachments = std::mem::take(&mut self.attachments);
        ensure!(
            attachments.len() <= MAX_ATTACHMENTS,
            "at most {MAX_ATTACHMENTS} attachments are supported"
        );
        match (self.text.take(), attachments) {
            // text message with an optional link preview
            (Some(text), staged) if staged.is_empty() => {
                let keeps_card = matches!(self.link_preview, Some(ComposedLinkPreview::Original));
                ensure!(
                    !keeps_card || self.replaces.is_some(),
                    "the original card needs a replaced message"
                );
                let original = self
                    .replaces
                    .as_ref()
                    .and_then(|message| message.message().mimi_content());
                if let Some(original) = original {
                    let original_has_attachment = AttachmentPart::collect(original)?
                        .iter()
                        .any(|part| part.role == AttachmentRole::Attachment);
                    if original_has_attachment {
                        ensure!(
                            self.link_preview.is_none(),
                            "link preview and attachments are mutually exclusive"
                        );
                        ensure!(
                            original.has_caption_slot(),
                            "the message has no caption slot"
                        );
                        return Ok(Shape::CaptionEdit { caption: text });
                    }
                }
                Ok(Shape::Text { text })
            }
            // attachments with a caption text
            (caption, staged) if !staged.is_empty() => Ok(Shape::Attachments { staged, caption }),
            _ => bail!("nothing to send"),
        }
    }

    fn build_layout(&self, shape: Shape, message_id: MessageId) -> anyhow::Result<Layout> {
        let (mut content, uploads) = match shape {
            Shape::Text { text } => build_text_layout(
                text,
                self.link_preview.as_ref(),
                self.replaces.as_ref(),
                message_id,
            )?,
            Shape::Attachments { staged, caption } => {
                build_attachments_layout(staged, caption, message_id)?
            }
            Shape::CaptionEdit { caption } => {
                let original = self
                    .replaces
                    .as_ref()
                    .and_then(|message| message.message().mimi_content())
                    .context("a caption edit needs a replaced message")?;
                build_caption_edit_layout(caption, original)?
            }
        };
        content.in_reply_to = self.in_reply_to.map(From::from);
        Ok(Layout { content, uploads })
    }
}

/// A text with an optional card.
///
/// ```text
/// text part                            ; partIndex 0
/// ```
///
/// With a card the text moves into a container.
///
/// ```text
/// MultiPart  render, processAll        ; partIndex 0
/// ├─ text part                         ; 1
/// ├─ card part                         ; 2
/// └─ card image part (optional)        ; 3
/// ```
///
/// The image of a fetched card is returned as an upload. The original card
/// keeps the image of `replaces`.
fn build_text_layout(
    text: String,
    link_preview: Option<&ComposedLinkPreview>,
    replaces: Option<&ChatMessage>,
    message_id: MessageId,
) -> anyhow::Result<(MimiContent, Vec<PlannedUpload>)> {
    let salt = *Secret::<16>::random()?.secret();
    let mut content = MimiContent::simple_markdown_message(text, salt);
    let mut uploads = Vec::new();

    match link_preview {
        None => (),
        Some(ComposedLinkPreview::Original) => {
            let original = replaces
                .and_then(|message| message.message().mimi_content())
                .context("the original card needs a replaced message")?;
            content = link_preview::with_original_card(content, original)?;
        }
        Some(ComposedLinkPreview::Fetched(fetched)) => {
            let (with_card, image) = link_preview::with_fetched_card(content, fetched, message_id)?;
            content = with_card;
            uploads.extend(image.map(|CardImage { attachment, bytes }| PlannedUpload {
                attachment,
                source: AttachmentSource::Processed(bytes),
                thumbnail: None,
            }));
        }
    }

    Ok((content, uploads))
}

/// Attachments with an optional caption.
///
/// ```text
/// MultiPart  render, processAll        ; partIndex 0
/// ├─ caption slot                      ; 1, a null part without a caption
/// ├─ item                              ; 2..
/// └─ ...
///
/// image item  MultiPart  inline, processAll
///             ├─ external part
///             └─ text/blurhash  preview
/// file item   external part
/// ```
fn build_attachments_layout(
    staged: Vec<StagedAttachment>,
    caption: Option<String>,
    message_id: MessageId,
) -> anyhow::Result<(MimiContent, Vec<PlannedUpload>)> {
    let mut parts = Vec::with_capacity(staged.len() + 1);
    parts.push(caption_slot(caption.unwrap_or_default()));
    let mut attachments = Vec::with_capacity(staged.len());
    for staged in staged {
        let mut part = staged.provisional_part();
        AttachmentMetadata::random()?.write_to(&mut part)?;
        let item = match staged.thumbnail() {
            Some(thumbnail) => NestedPart::MultiPart {
                disposition: Disposition::Inline,
                part_semantics: PartSemantics::ProcessAll,
                parts: vec![
                    part,
                    NestedPart::SinglePart {
                        disposition: Disposition::Preview,
                        language: String::new(),
                        content_type: media_type::TEXT_BLURHASH.to_owned(),
                        content: thumbnail.blurhash().as_bytes().to_vec(),
                    },
                ],
                language: String::new(),
            },
            None => part,
        };
        parts.push(item);
        attachments.push(staged);
    }
    let content = MimiContent {
        salt: Secret::<16>::random()?.secret().to_vec(),
        nested_part: NestedPart::MultiPart {
            disposition: Disposition::Render,
            part_semantics: PartSemantics::ProcessAll,
            parts,
            language: String::new(),
        },
        ..Default::default()
    };

    let part_indices: Vec<_> = AttachmentPart::collect(&content)?
        .into_iter()
        .filter(|part| part.role == AttachmentRole::Attachment)
        .map(|part| part.index)
        .collect();
    ensure!(
        part_indices.len() == attachments.len(),
        "the layout needs one part per attachment"
    );

    let uploads = attachments
        .into_iter()
        .zip(part_indices)
        .map(|(staged, part_index)| {
            let thumbnail = staged.thumbnail().cloned();
            let blurhash = thumbnail
                .as_ref()
                .map(|thumbnail| thumbnail.blurhash().to_owned());
            let is_animated = staged.is_animated();
            PlannedUpload {
                attachment: NewAttachment {
                    attachment_id: staged.id(),
                    message_id,
                    part_index,
                    role: AttachmentRole::Attachment,
                    filename: Some(staged.filename().to_owned()),
                    content_type: staged.content_type().to_owned(),
                    size: Some(staged.size()),
                    content_hash: None,
                    dimensions: staged.image_dimensions(),
                    blurhash,
                    status: AttachmentStatus::Uploading,
                    is_animated,
                    created_at: Utc::now(),
                },
                source: AttachmentSource::File {
                    spec: AttachmentSpec {
                        filename: staged.filename().to_owned(),
                        content_type: staged.content_type().to_owned(),
                        is_image: staged.is_image(),
                    },
                    file: staged.into_file(),
                },
                thumbnail,
            }
        })
        .collect();

    Ok((content, uploads))
}

/// The replaced message with another caption.
///
/// Only the caption slot is swapped, an empty caption becomes a null part.
fn build_caption_edit_layout(
    caption: String,
    original: &MimiContent,
) -> anyhow::Result<(MimiContent, Vec<PlannedUpload>)> {
    let mut nested_part = original.nested_part.clone();
    match &mut nested_part {
        NestedPart::MultiPart {
            disposition: Disposition::Render,
            part_semantics: PartSemantics::ProcessAll,
            parts,
            ..
        } => match parts.first_mut() {
            Some(slot) if is_caption_slot(slot) => *slot = caption_slot(caption),
            _ => bail!("the message has no caption slot"),
        },
        _ => bail!("the message has no caption slot"),
    }
    let content = MimiContent {
        salt: Secret::<16>::random()?.secret().to_vec(),
        nested_part,
        ..Default::default()
    };
    Ok((content, Vec::new()))
}

/// The message body without the items of the attachments at `failed`.
///
/// Also returns the moved attachment parts as (old, new) part indices, in
/// ascending order. Without an attachment item left, the body is the plain
/// caption.
fn without_failed_attachments(
    original: &MimiContent,
    failed: &[PartIndex],
) -> anyhow::Result<(MimiContent, Vec<(PartIndex, PartIndex)>)> {
    let failed_parts = failed
        .iter()
        .map(|&index| original.part_at(index).context("failed part is missing"))
        .collect::<anyhow::Result<Vec<_>>>()?;
    // An image item holds its external part first, a file item is the part
    let is_failed = |item: &NestedPart| {
        let external = match item {
            NestedPart::MultiPart { parts, .. } => parts.first(),
            part => Some(part),
        };
        external.is_some_and(|part| failed_parts.contains(&part))
    };

    let mut content = original.clone();
    content.salt = Secret::<16>::random()?.secret().to_vec();
    let NestedPart::MultiPart {
        disposition: Disposition::Render,
        part_semantics: PartSemantics::ProcessAll,
        parts,
        ..
    } = &mut content.nested_part
    else {
        bail!("the message has no caption slot");
    };
    ensure!(
        parts.first().is_some_and(is_caption_slot),
        "the message has no caption slot"
    );
    let count = parts.len();
    parts.retain(|part| !is_failed(part));
    ensure!(parts.len() < count, "no attachment item to remove");

    if parts.len() == 1 {
        let caption = original.caption().unwrap_or_default();
        ensure!(!caption.is_empty(), "the message would be empty");
        // Only the body is taken, the content keeps its fresh salt
        content.nested_part =
            MimiContent::simple_markdown_message(caption.to_owned(), [0; 16]).nested_part;
        return Ok((content, Vec::new()));
    }

    // The remaining attachment parts keep their order
    let old = AttachmentPart::collect(original)?
        .into_iter()
        .filter(|part| !failed.contains(&part.index));
    let new = AttachmentPart::collect(&content)?;
    let moved = old
        .zip(new)
        .map(|(old, new)| (old.index, new.index))
        .filter(|(old, new)| old != new)
        .collect();
    Ok((content, moved))
}

/// Caption slot part, a null part for an empty caption.
fn caption_slot(caption: String) -> NestedPart {
    if caption.is_empty() {
        NestedPart::NullPart {
            disposition: Disposition::Render,
            language: String::new(),
        }
    } else {
        NestedPart::SinglePart {
            disposition: Disposition::Render,
            language: String::new(),
            content_type: media_type::TEXT_MARKDOWN.to_owned(),
            content: caption.into_bytes(),
        }
    }
}

pub struct ComposedMessage {
    pub message: ChatMessage,
    pub uploads: Vec<UploadHandle>,
}

/// Number of attachments a message can have.
pub const MAX_ATTACHMENTS: usize = 10;

/// Upload of an attachment of a stored message.
///
/// Awaiting `task` uploads the attachment.
pub struct UploadHandle {
    pub attachment_id: AttachmentId,
    pub progress: AttachmentProgress,
    pub task: Pin<Box<dyn Future<Output = Result<(), UploadTaskError>> + Send>>,
}

/// What a composer holds, once its parts are known to fit together.
enum Shape {
    Text {
        text: String,
    },
    Attachments {
        staged: Vec<StagedAttachment>,
        caption: Option<String>,
    },
    CaptionEdit {
        caption: String,
    },
}

/// Content of a message to store and the uploads it depends on.
struct Layout {
    content: MimiContent,
    uploads: Vec<PlannedUpload>,
}

/// An attachment to store with the message and upload afterwards.
struct PlannedUpload {
    attachment: NewAttachment,
    source: AttachmentSource,
    thumbnail: Option<SourceThumbnail>,
}

#[cfg(test)]
pub(crate) mod tests {
    use std::{assert_matches, path::PathBuf};

    use tempfile::{TempDir, tempdir};

    use super::*;

    use crate::{
        AttachmentFile,
        chats::{
            messages::content::{PartIndex, VisitedPart},
            persistence::tests::test_chat,
        },
        clients::test_utils::offline_user,
        db::access::DbAccess,
        utils::persistence::open_db_in_memory,
    };

    fn staged(
        directory: &TempDir,
        name: &str,
        bytes: &[u8],
        thumbnail: Option<SourceThumbnail>,
    ) -> anyhow::Result<StagedAttachment> {
        let path = directory.path().join(name);
        std::fs::write(&path, bytes)?;
        match StagedAttachment::from_file(AttachmentFile::new(path), thumbnail)? {
            Ok(staged) => Ok(staged),
            Err(_error) => bail!("attachment must be accepted"),
        }
    }

    fn staged_image(directory: &TempDir) -> anyhow::Result<StagedAttachment> {
        let rgba = vec![127u8; 16 * 16 * 4];
        let bytes = webpx::Encoder::new_rgba(&rgba, 16, 16)
            .quality(80.0)
            .encode(webpx::Unstoppable)?;
        let thumbnail = SourceThumbnail::from_rgba(16, 16, rgba)?;
        staged(directory, "image.webp", &bytes, Some(thumbnail))
    }

    fn staged_file(directory: &TempDir) -> anyhow::Result<StagedAttachment> {
        staged(directory, "note.txt", b"plain file content", None)
    }

    fn attachments_layout(
        staged: StagedAttachment,
        caption: Option<&str>,
    ) -> anyhow::Result<(MimiContent, Vec<PlannedUpload>)> {
        build_attachments_layout(
            vec![staged],
            caption.map(str::to_owned),
            MessageId::random(),
        )
    }

    /// Texts and attachments (index, blurhash) of the content, in order.
    fn visit(content: &MimiContent) -> (Vec<String>, Vec<(PartIndex, Option<String>)>) {
        let mut texts = Vec::new();
        let mut attachments = Vec::new();
        content
            .visit_parts(|part| {
                match part {
                    VisitedPart::Text { content, .. } => texts.push(content.to_owned()),
                    VisitedPart::Attachment {
                        index, blurhash, ..
                    } => attachments.push((index, blurhash.map(str::to_owned))),
                    VisitedPart::LinkPreview { .. } | VisitedPart::Unknown(_) => {}
                }
                Ok(())
            })
            .unwrap();
        (texts, attachments)
    }

    #[test]
    fn captioned_image_is_laid_out_at_part_index_3() -> anyhow::Result<()> {
        let directory = tempdir()?;
        let (content, uploads) = attachments_layout(staged_image(&directory)?, Some("hello"))?;

        let (texts, attachments) = visit(&content);
        assert_eq!(texts, ["hello"]);
        let [(index, blurhash)] = attachments.as_slice() else {
            panic!("expected exactly one attachment");
        };
        assert_eq!(*index, PartIndex(3));
        assert!(blurhash.is_some());

        let [upload] = uploads.as_slice() else {
            panic!("expected exactly one upload");
        };
        assert_eq!(upload.attachment.part_index, PartIndex(3));
        assert!(upload.attachment.blurhash.is_some());
        assert!(upload.thumbnail.is_some());
        Ok(())
    }

    #[test]
    fn image_without_caption_keeps_part_index_3() -> anyhow::Result<()> {
        let directory = tempdir()?;
        let (content, uploads) = attachments_layout(staged_image(&directory)?, None)?;

        let (texts, attachments) = visit(&content);
        assert!(texts.is_empty());
        let [(index, blurhash)] = attachments.as_slice() else {
            panic!("expected exactly one attachment");
        };
        assert_eq!(*index, PartIndex(3));
        assert!(blurhash.is_some());
        assert!(content.has_caption_slot());

        let [upload] = uploads.as_slice() else {
            panic!("expected exactly one upload");
        };
        assert_eq!(upload.attachment.part_index, PartIndex(3));
        Ok(())
    }

    #[test]
    fn captioned_file_is_laid_out_at_part_index_2_without_blurhash() -> anyhow::Result<()> {
        let directory = tempdir()?;
        let (content, uploads) = attachments_layout(staged_file(&directory)?, Some("notes"))?;

        let (texts, attachments) = visit(&content);
        assert_eq!(texts, ["notes"]);
        assert_eq!(attachments, [(PartIndex(2), None)]);
        assert!(content.has_caption_slot());

        let [upload] = uploads.as_slice() else {
            panic!("expected exactly one upload");
        };
        assert_eq!(upload.attachment.part_index, PartIndex(2));
        assert_eq!(upload.attachment.blurhash, None);
        assert!(upload.thumbnail.is_none());
        Ok(())
    }

    #[test]
    fn caption_edit_keeps_the_attachment_at_part_index_3() -> anyhow::Result<()> {
        let directory = tempdir()?;
        let (original, _uploads) = attachments_layout(staged_image(&directory)?, Some("first"))?;

        let (changed, uploads) = build_caption_edit_layout("second".to_owned(), &original)?;
        assert!(uploads.is_empty());
        let (texts, attachments) = visit(&changed);
        assert_eq!(texts, ["second"]);
        let [(index, blurhash)] = attachments.as_slice() else {
            panic!("expected exactly one attachment");
        };
        assert_eq!(*index, PartIndex(3));
        assert!(blurhash.is_some());

        let (removed, uploads) = build_caption_edit_layout(String::new(), &changed)?;
        assert!(uploads.is_empty());
        let (texts, attachments) = visit(&removed);
        assert!(texts.is_empty());
        assert_eq!(attachments.len(), 1);
        assert_eq!(attachments[0].0, PartIndex(3));
        assert!(removed.has_caption_slot());

        let (added, uploads) = build_caption_edit_layout("third".to_owned(), &removed)?;
        assert!(uploads.is_empty());
        let (texts, attachments) = visit(&added);
        assert_eq!(texts, ["third"]);
        assert_eq!(attachments.len(), 1);
        assert_eq!(attachments[0].0, PartIndex(3));
        assert!(added.has_caption_slot());
        Ok(())
    }

    #[test]
    fn caption_edit_of_plain_markdown_fails() {
        let original = MimiContent::simple_markdown_message("hi".to_owned(), [0; 16]);
        assert!(build_caption_edit_layout("caption".to_owned(), &original).is_err());
    }

    #[test]
    fn caption_edit_of_flat_attachment_fails() -> anyhow::Result<()> {
        let directory = tempdir()?;
        let original = MimiContent {
            nested_part: staged_file(&directory)?.provisional_part(),
            ..Default::default()
        };
        assert!(build_caption_edit_layout("caption".to_owned(), &original).is_err());
        Ok(())
    }

    fn layout_of(
        staged: Vec<StagedAttachment>,
        caption: Option<&str>,
    ) -> anyhow::Result<MimiContent> {
        let (content, _uploads) =
            build_attachments_layout(staged, caption.map(str::to_owned), MessageId::random())?;
        Ok(content)
    }

    #[test]
    fn removing_the_middle_attachment_shifts_the_later_parts() -> anyhow::Result<()> {
        let directory = tempdir()?;
        let content = layout_of(
            vec![
                staged_image(&directory)?,
                staged_file(&directory)?,
                staged_image(&directory)?,
            ],
            Some("hello"),
        )?;
        let (_texts, before) = visit(&content);
        let indices: Vec<_> = before.iter().map(|(index, _)| *index).collect();
        assert_eq!(indices, [PartIndex(3), PartIndex(5), PartIndex(7)]);

        let (without, moved) = without_failed_attachments(&content, &[PartIndex(5)])?;

        let (texts, attachments) = visit(&without);
        assert_eq!(texts, ["hello"]);
        let [(first, first_blurhash), (second, second_blurhash)] = attachments.as_slice() else {
            panic!("expected exactly two attachments");
        };
        assert_eq!((*first, *second), (PartIndex(3), PartIndex(6)));
        assert_eq!(first_blurhash, &before[0].1);
        assert_eq!(second_blurhash, &before[2].1);
        assert_eq!(moved, [(PartIndex(7), PartIndex(6))]);
        assert_ne!(without.salt, content.salt);
        Ok(())
    }

    #[test]
    fn removing_the_only_attachment_leaves_the_plain_caption() -> anyhow::Result<()> {
        let directory = tempdir()?;
        let content = layout_of(vec![staged_image(&directory)?], Some("hello"))?;

        let (without, moved) = without_failed_attachments(&content, &[PartIndex(3)])?;

        assert!(moved.is_empty());
        assert_eq!(without.markdown_text(), Some("hello"));
        assert_eq!(
            without.nested_part,
            MimiContent::simple_markdown_message("hello".to_owned(), [0; 16]).nested_part
        );
        assert_ne!(without.salt, content.salt);
        Ok(())
    }

    #[test]
    fn removing_the_only_attachment_without_caption_fails() -> anyhow::Result<()> {
        let directory = tempdir()?;
        let content = layout_of(vec![staged_file(&directory)?], None)?;

        assert!(without_failed_attachments(&content, &[PartIndex(2)]).is_err());
        Ok(())
    }

    #[test]
    fn remaining_image_without_caption_keeps_the_nested_shape() -> anyhow::Result<()> {
        let directory = tempdir()?;
        let content = layout_of(
            vec![staged_image(&directory)?, staged_image(&directory)?],
            None,
        )?;

        let (without, moved) = without_failed_attachments(&content, &[PartIndex(3)])?;

        let (texts, attachments) = visit(&without);
        assert!(texts.is_empty());
        let [(index, blurhash)] = attachments.as_slice() else {
            panic!("expected exactly one attachment");
        };
        assert_eq!(*index, PartIndex(3));
        assert!(blurhash.is_some());
        assert_eq!(moved, [(PartIndex(6), PartIndex(3))]);
        let NestedPart::MultiPart { parts, .. } = &without.nested_part else {
            panic!("expected the root container");
        };
        assert_matches!(
            parts.as_slice(),
            [NestedPart::NullPart { .. }, NestedPart::MultiPart { .. }]
        );
        Ok(())
    }

    /// A user with a chat.
    pub(crate) async fn sender() -> anyhow::Result<(CoreUser, ChatId)> {
        let db = DbAccess::for_tests(open_db_in_memory().await?);
        let user = offline_user(db).await?;
        let chat = test_chat();
        chat.store(user.db().write().await?).await?;
        Ok((user, chat.id()))
    }

    /// Sends `file` and drops the upload before it runs, as a killed process
    /// does.
    pub(crate) async fn send_unprocessed(
        user: &CoreUser,
        chat_id: ChatId,
        file: AttachmentFile,
    ) -> anyhow::Result<(MessageId, AttachmentId, PathBuf)> {
        let Ok(staged) = user.stage_attachment(file, None).await? else {
            bail!("attachment must be accepted");
        };
        let path = staged.path().to_owned();
        let ComposedMessage { message, uploads } = user
            .compose(chat_id)
            .text("caption".to_owned())
            .attachment(staged)
            .send()
            .await?;
        let [upload] = uploads.as_slice() else {
            bail!("expected one upload");
        };
        let attachment_id = upload.attachment_id;
        drop(uploads);
        Ok((message.id(), attachment_id, path))
    }

    async fn status(
        user: &CoreUser,
        attachment_id: AttachmentId,
    ) -> anyhow::Result<AttachmentStatus> {
        AttachmentRecord::status(user.db().read().await?, attachment_id)
            .await?
            .context("attachment is gone")
    }

    #[tokio::test]
    async fn owned_upload_resumes_from_its_source() -> anyhow::Result<()> {
        let (user, chat_id) = sender().await?;
        let source_dir = tempdir()?;
        let source = source_dir.path().join("report.pdf");
        std::fs::write(&source, b"report")?;

        let (_message_id, attachment_id, path) =
            send_unprocessed(&user, chat_id, AttachmentFile::owned(&source)).await?;
        assert_eq!(path, source);
        // The dropped upload left the file to the database
        assert!(path.exists());

        let uploads = user.resume_interrupted_uploads().await?;
        let [upload] = uploads.as_slice() else {
            bail!("expected one resumed upload");
        };
        assert_eq!(upload.attachment_id, attachment_id);
        assert_eq!(
            status(&user, attachment_id).await?,
            AttachmentStatus::Uploading
        );
        let source =
            AttachmentTransferRecord::load_source(user.db().read().await?, attachment_id).await?;
        assert_eq!(source, Some(path));
        Ok(())
    }

    #[tokio::test]
    async fn upload_that_is_not_owned_fails_on_resume_and_retry() -> anyhow::Result<()> {
        let (user, chat_id) = sender().await?;
        let source_dir = tempdir()?;
        let source = source_dir.path().join("report.pdf");
        std::fs::write(&source, b"report")?;

        let (message_id, attachment_id, path) =
            send_unprocessed(&user, chat_id, AttachmentFile::new(&source)).await?;
        assert_eq!(path, source);
        let source =
            AttachmentTransferRecord::load_source(user.db().read().await?, attachment_id).await?;
        assert_eq!(source, None);

        let uploads = user.resume_interrupted_uploads().await?;
        assert!(uploads.is_empty());
        assert_eq!(
            status(&user, attachment_id).await?,
            AttachmentStatus::UploadFailed
        );

        assert!(user.retry_message(message_id).await.is_err());
        assert_eq!(
            status(&user, attachment_id).await?,
            AttachmentStatus::UploadFailed
        );
        assert!(path.exists());
        Ok(())
    }

    #[tokio::test]
    async fn upload_without_source_fails_on_resume() -> anyhow::Result<()> {
        let (user, chat_id) = sender().await?;
        let source_dir = tempdir()?;
        let source = source_dir.path().join("report.pdf");
        std::fs::write(&source, b"report")?;

        let (_message_id, attachment_id, _path) =
            send_unprocessed(&user, chat_id, AttachmentFile::owned(&source)).await?;
        std::fs::remove_file(&source)?;

        let uploads = user.resume_interrupted_uploads().await?;
        assert!(uploads.is_empty());
        assert_eq!(
            status(&user, attachment_id).await?,
            AttachmentStatus::UploadFailed
        );
        Ok(())
    }

    #[tokio::test]
    async fn failed_upload_retries_from_its_source() -> anyhow::Result<()> {
        let (user, chat_id) = sender().await?;
        let source_dir = tempdir()?;
        let source = source_dir.path().join("report.pdf");
        std::fs::write(&source, b"report")?;

        let (message_id, attachment_id, _path) =
            send_unprocessed(&user, chat_id, AttachmentFile::owned(&source)).await?;
        user.fail_cancelled_upload(attachment_id).await?;
        assert_eq!(
            status(&user, attachment_id).await?,
            AttachmentStatus::UploadFailed
        );

        let uploads = user.retry_message(message_id).await?;
        assert_eq!(uploads.len(), 1);
        assert_eq!(
            status(&user, attachment_id).await?,
            AttachmentStatus::Uploading
        );
        Ok(())
    }

    #[tokio::test]
    async fn retry_fails_when_the_source_is_gone() -> anyhow::Result<()> {
        let (user, chat_id) = sender().await?;
        let source_dir = tempdir()?;
        let source = source_dir.path().join("report.pdf");
        std::fs::write(&source, b"report")?;

        let (message_id, attachment_id, _path) =
            send_unprocessed(&user, chat_id, AttachmentFile::owned(&source)).await?;
        user.fail_cancelled_upload(attachment_id).await?;
        std::fs::remove_file(&source)?;

        assert!(user.retry_message(message_id).await.is_err());
        assert_eq!(
            status(&user, attachment_id).await?,
            AttachmentStatus::UploadFailed
        );
        Ok(())
    }

    #[tokio::test]
    async fn sending_without_the_failed_attachment_releases_its_source() -> anyhow::Result<()> {
        let (user, chat_id) = sender().await?;
        let source_dir = tempdir()?;
        let source = source_dir.path().join("report.pdf");
        std::fs::write(&source, b"report")?;

        let (message_id, attachment_id, path) =
            send_unprocessed(&user, chat_id, AttachmentFile::owned(&source)).await?;
        user.fail_cancelled_upload(attachment_id).await?;

        assert_eq!(
            user.outgoing_source_paths().await?,
            std::slice::from_ref(&path)
        );
        user.send_without_failed_attachments(message_id).await?;
        // Left to the caller that stored it
        assert!(path.exists());
        assert!(user.outgoing_source_paths().await?.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn deleting_the_message_releases_its_source() -> anyhow::Result<()> {
        let (user, chat_id) = sender().await?;
        let source_dir = tempdir()?;
        let owned = source_dir.path().join("owned.pdf");
        std::fs::write(&owned, b"owned")?;
        let not_owned = source_dir.path().join("not-owned.pdf");
        std::fs::write(&not_owned, b"not owned")?;

        let (owned_message_id, _, owned_path) =
            send_unprocessed(&user, chat_id, AttachmentFile::owned(&owned)).await?;
        let (message_id, _, _) =
            send_unprocessed(&user, chat_id, AttachmentFile::new(&not_owned)).await?;

        assert_eq!(
            user.outgoing_source_paths().await?,
            std::slice::from_ref(&owned_path)
        );

        user.delete_message(owned_message_id).await?;
        user.delete_message(message_id).await?;
        assert!(owned_path.exists());
        assert!(not_owned.exists());
        assert!(user.outgoing_source_paths().await?.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn unprocessed_upload_lists_its_source() -> anyhow::Result<()> {
        let (user, chat_id) = sender().await?;
        let source_dir = tempdir()?;
        let source = source_dir.path().join("report.pdf");
        std::fs::write(&source, b"report")?;
        let (_, _, path) = send_unprocessed(&user, chat_id, AttachmentFile::owned(&source)).await?;

        assert_eq!(user.outgoing_source_paths().await?, [path]);
        Ok(())
    }
}
