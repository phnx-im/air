// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:typed_data';

import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:air/core/core.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

class ChatDetailsCubit extends StateStreamableSource<ChatDetailsState> {
  ChatDetailsCubit({
    required UserCubit userCubit,
    required UserSettingsCubit userSettingsCubit,
    required AttachmentsRepository attachmentsRepository,
    required ChatId chatId,
    UiChatDetails? chat,

    /// Whether to load the chat members too.
    bool withMembers = true,
  }) : _impl = ChatDetailsCubitBase(
         userCubit: userCubit.impl,
         userSettingsCubit: userSettingsCubit.impl,
         chatId: chatId,
         chat: chat,
         attachmentsRepository: attachmentsRepository,
         withMembers: withMembers,
       );

  final ChatDetailsCubitBase _impl;

  @override
  FutureOr<void> close() {
    _impl.close();
  }

  @override
  bool get isClosed => _impl.isClosed;

  @override
  ChatDetailsState get state => _impl.state;

  @override
  Stream<ChatDetailsState> get stream => _impl.stream();

  // Cubit methods

  Future<void> setChatPicture({required Uint8List? bytes}) =>
      _impl.setChatPicture(bytes: bytes);

  Future<void> setChatTitle({required String title}) =>
      _impl.setChatTitle(title: title);

  Future<void> sendMessage(String messageText) =>
      _impl.sendMessage(messageText: messageText);

  Future<void> deleteMessage({
    required MessageId messageId,
    required DeleteMode deleteMode,
  }) => _impl.deleteMessage(messageId: messageId, deleteMode: deleteMode);

  Future<void> sendReaction({
    required MessageId messageId,
    required String emoji,
  }) => _impl.sendReaction(messageId: messageId, emoji: emoji);

  Future<void> deleteReaction({
    required MessageId messageId,
    required String emoji,
  }) => _impl.deleteReaction(messageId: messageId, emoji: emoji);

  /// Stages the file for the next message. A temp file is taken over and
  /// deleted by the cubit.
  ///
  /// A picture is attached as one only with its [pixels].
  Future<UploadAttachmentError?> stageAttachment(
    String path, {
    required bool isTempFile,
    UiImagePixels? pixels,
  }) =>
      _impl.stageAttachment(path: path, isTempFile: isTempFile, pixels: pixels);

  /// A fresh path in the outgoing store for a file to stage as owned.
  String newStagedPath(String ext) => _impl.newStagedPath(ext: ext);

  void unstageAttachment(AttachmentId attachmentId) =>
      _impl.unstageAttachment(attachmentId: attachmentId);

  /// Retries the failed uploads of a held message and queues it again.
  Future<void> retryMessage(MessageId messageId) =>
      _impl.retryMessage(messageId: messageId);

  /// Sends a held message without the attachments that failed to upload.
  Future<void> sendWithoutFailedAttachments(MessageId messageId) =>
      _impl.sendWithoutFailedAttachments(messageId: messageId);

  Future<void> markAsRead({
    required MessageId untilMessageId,
    required DateTime untilTimestamp,
  }) => _impl.markAsRead(
    untilMessageId: untilMessageId,
    untilTimestamp: untilTimestamp,
  );

  Future<void> storeDraft({
    required String draftMessage,
    required bool isCommitted,
  }) => _impl.storeDraft(draftMessage: draftMessage, isCommitted: isCommitted);

  Future<void> updateLinkPreviews(String text) =>
      _impl.updateLinkPreviews(text: text);

  Future<void> dismissLinkPreview(String url) =>
      _impl.dismissLinkPreview(url: url);

  Future<Uint8List?> composerLinkPreviewImage(String url) =>
      _impl.composerLinkPreviewImage(url: url);

  Future<void> resetDraft() => _impl.resetDraft();

  Future<void> resetDraftReply() => _impl.resetDraftReply();

  Future<void> editMessage({MessageId? messageId}) =>
      _impl.editMessage(messageId: messageId);

  Future<List<UiMessageVersion>> messageVersions({
    required MessageId messageId,
  }) => _impl.messageVersions(messageId: messageId);

  Future<void> replyToMessage({required MessageId messageId}) =>
      _impl.replyToMessage(messageId: messageId);

  @useResult
  Future<UiAcceptContactRequestResult> acceptContactRequest() =>
      _impl.acceptContactRequest();

  Future<void> muteChat({UiChatMuted? mutedUntil}) =>
      _impl.muteChat(mutedUntil: mutedUntil);

  Future<void> unmuteChat() => _impl.muteChat(mutedUntil: null);

  Future<GroupDebugInfo> chatDebugInfo() => _impl.chatDebugInfo();

  Future<void> requestResync() => _impl.requestResync();

  Future<void> updateKey() => _impl.devUpdateKey();

  Future<void> updateApqKey() => _impl.devUpdateApqKey();
}
