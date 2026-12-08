// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:typed_data';

import 'package:air/core/core.dart';
import 'package:air/features/attachments/still_picture.dart';
import 'package:logging/logging.dart';
import 'package:flutter_bloc/flutter_bloc.dart';

/// Backs the share UI hosted by the iOS share extension, which runs in its
/// own engine with no user cubit and no navigation. Android takes the other
/// route: its share activity hands the content to the main app, which carries
/// it as navigation state.
final _log = Logger('IOSShareCubit');

class IOSShareCubit implements StateStreamableSource<ShareState> {
  IOSShareCubit({required String dbPath})
    : _impl = ShareCubitBase(dbPath: dbPath);

  final ShareCubitBase _impl;

  /// Done when the shared attachments are staged.
  Future<void> _staging = Future<void>.value();

  @override
  FutureOr<void> close() {
    _impl.close();
  }

  @override
  bool get isClosed => _impl.isClosed;

  @override
  ShareState get state => _impl.state;

  @override
  Stream<ShareState> get stream => _impl.stream();

  ChatId? chatIdForShareTarget(String identifier) =>
      _impl.chatIdForShareTarget(identifier);

  void resetSendStatus() => _impl.resetSendStatus();

  Future<void> updateLinkPreviews(String text) =>
      _impl.updateLinkPreviews(text: text);

  void dismissLinkPreview(String url) => _impl.dismissLinkPreview(url: url);

  Future<Uint8List?> linkPreviewImage(String url) =>
      _impl.linkPreviewImage(url: url);

  /// Stages the shared attachments for [send], in their order.
  ///
  /// The pictures are decoded for their thumbnails, one at a time. A picture
  /// that does not decode is sent as any other file.
  void stageAttachments(List<UiSharedAttachment> attachments) {
    _staging = _staging.then((_) async {
      for (final attachment in attachments) {
        if (isClosed) return;
        final pixels = await _decodePicture(attachment);
        try {
          await _impl.stageAttachment(attachment: attachment, pixels: pixels);
        } catch (error, stackTrace) {
          _log.warning('Failed to stage shared picture', error, stackTrace);
          await _impl.stageAttachment(attachment: attachment);
        }
      }
    });
  }

  Future<UiImagePixels?> _decodePicture(UiSharedAttachment attachment) async {
    if (!(attachment.mimeType?.startsWith('image/') ?? false)) return null;
    return decodePictureToAttach(attachment.path, sequential: true);
  }

  /// Sends the staged attachments and the message to the chats.
  Future<void> send({required List<ChatId> chatIds, String? message}) async {
    await _staging;
    await _impl.send(chatIds: chatIds, message: message);
  }
}
