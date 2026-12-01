// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:typed_data';

import 'package:air/core/api/markdown.dart';
import 'package:air/core/core.dart';
import 'package:air/l10n/app_localizations.dart';
import 'package:air/platform/method_channel.dart';
import 'package:uuid/uuid.dart';

extension UiChatDetailsExtension on UiChatDetails {
  /// ClientId of the chat (for group it is null)
  UiUserId? get userId => switch (chatType) {
    UiChatType_HandleConnection() => null,
    UiChatType_Connection(field0: final profile) ||
    UiChatType_TargetedMessageConnection(
      field0: final profile,
    ) => profile.userId,
    UiChatType_Group() => null,
    UiChatType_PendingConnection(field0: final profile) => profile.userId,
  };

  /// Title of the chat (hardcoded if self-chat)
  String title(AppLocalizations loc) => isSelfChat
      ? loc.selfChatTitle
      : switch (chatType) {
          UiChatType_HandleConnection(field0: final handle) =>
            "⏳ ${handle.plaintext}",
          UiChatType_Connection(field0: final profile) => profile.displayName,
          UiChatType_TargetedMessageConnection(field0: final profile) =>
            "⏳ ${profile.displayName}",
          UiChatType_Group(field0: final attributes) => attributes.title,
          UiChatType_PendingConnection(field0: final profile) =>
            "⏳ ${profile.displayName}",
        };

  /// Display name of the user if this is a 1:1 chat
  String? get displayName => switch (chatType) {
    UiChatType_PendingConnection(field0: final profile) ||
    UiChatType_TargetedMessageConnection(field0: final profile) ||
    UiChatType_Connection(field0: final profile) => profile.displayName,
    _ => null,
  };

  /// Picture of the chat
  ///
  /// The picture is either the one from the chat attributes (when this is a group
  /// chat) or the one from the user profile (when this is a 1:1 chat).
  PictureRef? get picture => switch (chatType) {
    UiChatType_Connection(field0: final profile) ||
    UiChatType_TargetedMessageConnection(
      field0: final profile,
    ) => profile.profilePicture,
    UiChatType_HandleConnection() => null,
    UiChatType_Group(field0: final attributes) => attributes.picture,
    UiChatType_PendingConnection(field0: final profile) =>
      profile.profilePicture,
  };

  bool get isConfirmed => switch (chatType) {
    UiChatType_Connection() || UiChatType_Group() => true,
    UiChatType_TargetedMessageConnection() ||
    UiChatType_HandleConnection() ||
    UiChatType_PendingConnection() => false,
  };

  /// Whether the user is no longer a member, e.g. after leaving the chat.
  bool get isInactive => status is UiChatStatus_Inactive;

  /// Where the contact request behind this chat stands, or `null` if the chat
  /// is not a contact request.
  ContactRequestState? get requestState {
    final closed = isInactive;
    return switch (chatType) {
      UiChatType_PendingConnection() =>
        closed ? ContactRequestState.closed : ContactRequestState.incoming,
      UiChatType_HandleConnection() || UiChatType_TargetedMessageConnection() =>
        closed ? ContactRequestState.closed : ContactRequestState.outgoing,
      UiChatType_Connection() || UiChatType_Group() => null,
    };
  }

  bool get isOpenRequest => switch (requestState) {
    ContactRequestState.incoming || ContactRequestState.outgoing => true,
    ContactRequestState.closed || null => false,
  };

  bool get isMuted => mutedUntil.isMuted;

  /// Whether the chat takes shared content, i.e. the user can send into it.
  bool get canShareInto => status == const UiChatStatus.active() && isConfirmed;
}

/// Where a contact request stands, see [UiChatDetailsExtension.requestState].
enum ContactRequestState {
  /// Someone asked to connect, and the user has not answered yet.
  incoming,

  /// The user asked to connect, and the recipient has not answered yet.
  outgoing,

  /// The request ended without a connection, for example because its sender
  /// retracted it before the user could accept.
  closed,
}

extension UiChatMutedExtension on UiChatMuted? {
  bool get isMuted => switch (this) {
    UiChatMuted_Until(:final field0) => DateTime.now().isBefore(field0),
    UiChatMuted_Forever() => true,
    null => false,
  };

  static UiChatMuted inOneHour() =>
      UiChatMuted.until(DateTime.now().add(const Duration(hours: 1)));

  static UiChatMuted inEightHours() =>
      UiChatMuted.until(DateTime.now().add(const Duration(hours: 8)));

  static UiChatMuted untilTomorrow() {
    final now = DateTime.now();
    return UiChatMuted.until(
      DateTime(now.year, now.month, now.day + 1).toUtc(),
    );
  }

  static UiChatMuted untilNextMonday() {
    final now = DateTime.now();
    final daysUntilMonday = (DateTime.monday - now.weekday + 7) % 7;
    final days = daysUntilMonday == 0 ? 7 : daysUntilMonday;
    return UiChatMuted.until(
      DateTime(now.year, now.month, now.day + days).toUtc(),
    );
  }
}

extension UiChatTypeExtension on UiChatType {
  /// Description of the chat type which can show in the UI
  String get description => switch (this) {
    UiChatType_HandleConnection() ||
    UiChatType_TargetedMessageConnection() ||
    UiChatType_PendingConnection() => "Pending connection request",
    UiChatType_Connection() => "1:1 chat",
    UiChatType_Group() => 'Group chat',
  };
}

extension DeviceTokenExtension on PlatformPushToken {
  String get token => switch (this) {
    PlatformPushToken_Apple(field0: final token) => token,
    PlatformPushToken_Google(field0: final token) => token,
  };
}

extension AttachmentsRepositoryExtension on AttachmentsRepository {
  /// Loads the attachment's bytes, `null` if it is not on the device.
  Future<Uint8List?> attachmentBytes(AttachmentId attachmentId) => withBytes(
    (sink) => loadAttachment(attachmentId: attachmentId, sink: sink),
  );

  /// Loads the image's bytes, downloading it if needed.
  Future<Uint8List> imageAttachmentBytes(
    AttachmentId attachmentId, {
    required bool retryDownloadIfFailed,
  }) async =>
      await withBytes(
        (sink) => loadImageAttachment(
          attachmentId: attachmentId,
          retryDownloadIfFailed: retryDownloadIfFailed,
          sink: sink,
        ),
      ) ??
      (throw StateError('No bytes for $attachmentId'));

  /// Loads the thumbnail's bytes, `null` if the attachment is not available.
  Future<Uint8List?> thumbnailBytes(
    AttachmentId attachmentId, {
    required bool retryDownloadIfFailed,
  }) => withBytes(
    (sink) => loadThumbnail(
      attachmentId: attachmentId,
      retryDownloadIfFailed: retryDownloadIfFailed,
      sink: sink,
    ),
  );
}

extension PicturesRepositoryExtension on PicturesRepository {
  /// Loads the current bytes of [picture]'s source, `null` if it has none.
  Future<Uint8List?> loadBytes(PictureRef picture) =>
      withBytes((sink) => load(picture: picture, sink: sink));
}

extension DartNotificationServiceExtension on DartNotificationService {
  static DartNotificationService create() => DartNotificationService(
    send: sendNotification,
    getActive: getActiveNotifications,
    cancel: cancelNotifications,
  );
}

extension ChatIdExtension on ChatId {
  static ChatId? fromString(String value) {
    try {
      final uuid = UuidValue.withValidation(value);
      return ChatId(uuid: uuid);
    } on FormatException catch (_) {
      return null;
    }
  }
}

extension NotificationIdExtension on NotificationId {
  static NotificationId? fromString(String value) {
    try {
      final uuid = UuidValue.withValidation(value);
      return NotificationId(field0: uuid);
    } on FormatException catch (_) {
      return null;
    }
  }
}

extension NotificationHandleExtension on NotificationHandle {
  static NotificationHandle? fromMap(Map<Object?, Object?> map) {
    final NotificationId? identifier = switch (map['identifier']) {
      String s => NotificationIdExtension.fromString(s),
      _ => null,
    };
    if (identifier == null) {
      return null;
    }
    final ChatId? chatId = switch (map['chatId']) {
      String s => ChatIdExtension.fromString(s),
      _ => null,
    };
    return NotificationHandle(identifier: identifier, chatId: chatId);
  }
}

extension UiChatMessageExtension on UiChatMessage {
  UiUserId? get sender => switch (message) {
    UiMessage_Content(field0: final content) => content.sender,
    UiMessage_Display() => null,
  };
}

extension UiEventMessageExtension on UiEventMessage {
  /// Specifies whether the event message is deletable.
  bool isDeletable({required bool openRequest}) => switch (this) {
    UiEventMessage_System(field0: final message) => switch (message) {
      UiSystemMessage_Add(field0: final actor) ||
      UiSystemMessage_Remove(field0: final actor) => actor != null,
      UiSystemMessage_DeviceLinked() ||
      UiSystemMessage_DeviceUnlinked() ||
      UiSystemMessage_SelfChatCreated() => false,
      UiSystemMessage_ReceivedHandleConnectionRequest() ||
      UiSystemMessage_ReceivedDirectConnectionRequest() ||
      UiSystemMessage_ReceivedAdditionalUsernameConnectionRequest() ||
      UiSystemMessage_ReceivedAdditionalDirectConnectionRequest() ||
      UiSystemMessage_NewHandleConnectionChat() ||
      UiSystemMessage_NewDirectConnectionChat() ||
      UiSystemMessage_SentDirectConnectionRequest() => !openRequest,
      UiSystemMessage_ChangeTitle() ||
      UiSystemMessage_ChangePicture() ||
      UiSystemMessage_AcceptedConnectionRequest() ||
      UiSystemMessage_ReceivedConnectionConfirmation() ||
      UiSystemMessage_CreateGroup() ||
      UiSystemMessage_DeleteGroup() ||
      UiSystemMessage_Onboarded() ||
      UiSystemMessage_ConnectionRequestUnavailable() ||
      UiSystemMessage_ConnectionRequestExpired() ||
      UiSystemMessage_SentConnectionRequestExpired() ||
      UiSystemMessage_SentConnectionRequestAlreadyConnected() ||
      UiSystemMessage_ContactVerified() ||
      UiSystemMessage_ContactUnverified() => true,
    },
    UiEventMessage_Error() => true,
  };
}

extension UiAttachmentExtension on UiAttachment {
  bool get isImage => imageMetadata != null;
}

extension UiMimiContentExtension on UiMimiContent {
  /// Single-line preview of the message.
  ///
  /// A mention of a user in [mentions] shows `@` and the name from [nameOf],
  /// like the mention pill in the message bubble. Any other user link shows
  /// the sender's hint.
  String? plaintextPreview({
    required List<UiUserId> mentions,
    required String Function(UiUserId userId) nameOf,
  }) {
    final parts = preview;
    if (parts == null) return null;
    final text = parts
        .map(
          (part) => switch (part) {
            PreviewPart_Text(:final field0) => field0,
            PreviewPart_Mention(:final userId, :final hint) =>
              mentions.contains(userId) ? '@${nameOf(userId)}' : hint,
          },
        )
        .join();
    return _singleLine(text);
  }

  bool get isDeleted => replaces != null && content == null;
}

extension UiMessageDraftExtension on UiMessageDraft {
  String get plaintextPreview => _singleLine(previewText);
}

/// Previews put each block on its own line. The chat list and quotes show
/// them as running text.
String _singleLine(String text) => text.replaceAll(RegExp(r'\n+'), ' ');

extension AirFeaturesExtension on AirFeatures {
  bool isSupported({required bool isApq}) {
    return encryptedGroupProfiles && (!isApq || pqGroups);
  }
}

extension ContactExtension on UiContact {
  // Returns true if the contact can be added to group chats.
  bool isSupported({required bool isApq}) {
    return supportedFeatures?.isSupported(isApq: isApq) ?? false;
  }
}
