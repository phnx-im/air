// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:io';

import 'package:dbus/dbus.dart';
import 'package:flutter/services.dart';
import 'package:logging/logging.dart';
import 'package:air/core/core.dart';
import 'package:air/core/api/utils.dart' as rust_utils;
import 'package:air/platform/background_connection.dart';
import 'package:air/platform/notifications.dart';
import 'package:air/share/pending_share.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';
import 'package:url_launcher/url_launcher.dart';
import 'package:uuid/uuid.dart';

const platform = MethodChannel('ms.air/channel');

final _log = Logger('Platform');

void initMethodChannel(
  StreamSink<ChatId> openedNotificationSink,
  StreamSink<ShareHandoff> shareHandoffSink,
  StreamSink<String> openedLinkSink,
) {
  platform.setMethodCallHandler(
    (call) => _handleMethod(
      call,
      openedNotificationSink,
      shareHandoffSink,
      openedLinkSink,
    ),
  );
}

Future<void> _handleMethod(
  MethodCall call,
  StreamSink<ChatId> openedNotificationSink,
  StreamSink<ShareHandoff> shareHandoffSink,
  StreamSink<String> openedLinkSink,
) async {
  _log.info('Handling method call: ${call.method}');
  switch (call.method) {
    case 'receivedNotification':
      // Handle notification data
      final String? identifier = call.arguments["identifier"];
      final String? chatIdStr = call.arguments["chatId"];
      _log.info(
        'Received notification: identifier = $identifier, chatId = $chatIdStr',
      );
      // Do something with the data
      break;
    case 'openedNotification':
      dispatchOpenedNotification(
        call.arguments as Map<Object?, Object?>,
        openedNotificationSink,
      );
      break;
    case 'sharedIntoChat':
      dispatchSharedIntoChat(
        call.arguments as Map<Object?, Object?>,
        shareHandoffSink,
      );
      break;
    case 'openedLink':
      if (call.arguments case final String url) {
        openedLinkSink.add(url);
      }
      break;
    case 'backgroundTaskExpired':
      final taskId = call.arguments['taskId'];
      _log.warning('Background task expired (taskId=$taskId)');
      break;
    case 'backgroundWake':
      await onWake?.call(Wake.check);
      break;
    case 'reconnectQueue':
      await onWake?.call(Wake.networkChanged);
      break;
    case 'processStoreNotifications':
      CoreClient().maybeUser?.signalPendingStoreNotifications();
      break;
    case 'receivedAdmissionChallenge':
      final delivered = _parseChallenge(call.arguments);
      if (delivered != null) {
        _admissionChallenges.add(delivered);
      }
      break;
    case 'pastedImage':
      final image = _parseClipboardImage(call.arguments);
      if (image != null) {
        _pastedImages.add(image);
      } else {
        _log.severe('Pasted image without bytes or mime type');
      }
      break;
    default:
      _log.severe('Unknown method called: ${call.method}');
  }
}

/// Fetches the links that opened the app before Dart listened.
Future<void> consumeInitialLink(StreamSink<String> openedLinkSink) async {
  if (!Platform.isAndroid && !Platform.isIOS && !Platform.isMacOS) return;
  try {
    final url = await platform.invokeMethod<String>('getInitialLink');
    if (url != null) openedLinkSink.add(url);
  } on PlatformException catch (e, stacktrace) {
    _log.severe("Failed to get initial link: '${e.message}'", e, stacktrace);
  }
}

typedef DeliveredChallenge = ({String sessionId, String challenge});

final _admissionChallenges = StreamController<DeliveredChallenge>.broadcast();

DeliveredChallenge? _parseChallenge(Object? arguments) {
  if (arguments is! Map) return null;
  final sessionId = arguments['sessionId'];
  final challenge = arguments['challenge'];
  if (sessionId is! String || challenge is! String) return null;
  return (sessionId: sessionId, challenge: challenge);
}

/// The challenge that arrived before anything was listening. Reading it clears
/// it.
Future<DeliveredChallenge?> takePendingAdmissionChallenge() async {
  if (!Platform.isAndroid && !Platform.isIOS) {
    return null;
  }
  try {
    return _parseChallenge(
      await platform.invokeMethod('getPendingAdmissionChallenge'),
    );
  } on PlatformException catch (e, stacktrace) {
    _log.warning(
      "Failed to read the pending challenge: '${e.message}'.",
      e,
      stacktrace,
    );
    return null;
  }
}

/// Waits for a challenge of `sessionId` to arrive over the push service, or
/// null when none arrives in time.
///
/// Challenges for other sessions are dropped, so one that outlived its attempt
/// cannot be paired with the next.
Future<String?> awaitAdmissionChallenge(
  UuidValue sessionId,
  Duration timeout,
) async {
  final expected = sessionId.uuid.toLowerCase();
  bool matches(DeliveredChallenge delivered) =>
      delivered.sessionId.toLowerCase() == expected;

  final arrived = Completer<String>();
  // Subscribed before the mailbox is read, so a challenge that lands in between
  // is not missed.
  void ignore(DeliveredChallenge delivered) => _log.info(
    "Ignoring challenge for session ${delivered.sessionId}, "
    "waiting for $expected",
  );

  final subscription = _admissionChallenges.stream.listen((delivered) {
    if (!matches(delivered)) {
      ignore(delivered);
    } else if (!arrived.isCompleted) {
      arrived.complete(delivered.challenge);
    }
  });
  try {
    final pending = await takePendingAdmissionChallenge();
    if (pending != null) {
      if (matches(pending)) return pending.challenge;
      ignore(pending);
    }
    return await arrived.future.timeout(timeout);
  } on TimeoutException {
    return null;
  } finally {
    await subscription.cancel();
  }
}

Future<String?> getDeviceToken() async {
  if (Platform.isAndroid || Platform.isIOS) {
    try {
      return await platform.invokeMethod('getDeviceToken');
    } on PlatformException catch (e, stacktrace) {
      _log.severe("Failed to get device token: '${e.message}'.", e, stacktrace);
    }
  }
  return null;
}

/// The push token for this device, or null if this platform has no push
/// service or the device token could not be obtained.
Future<PlatformPushToken?> getPushToken() async {
  final deviceToken = await getDeviceToken();
  if (deviceToken == null) {
    return null;
  }
  if (Platform.isAndroid) {
    return PlatformPushToken.google(deviceToken);
  }
  if (Platform.isIOS) {
    return PlatformPushToken.apple(deviceToken);
  }
  return null;
}

Future<String> getDatabaseDirectoryMobile() async {
  if (Platform.isAndroid || Platform.isIOS) {
    try {
      return await platform.invokeMethod('getDatabasesDirectory');
    } on PlatformException catch (e, stacktrace) {
      _log.severe(
        "Failed to get database directory: '${e.message}'",
        e,
        stacktrace,
      );
      throw PlatformException(code: 'failed_to_get_database_directory');
    }
  }
  return '';
}

/// Copies the file at [path] to the appropriate public directory on Android,
/// as [fileName].
///
/// Throws a [PlatformException] if the file could not be saved.
Future<void> saveFileAndroid({
  required String path,
  required String fileName,
  required String mimeType,
}) async {
  if (!Platform.isAndroid) {
    throw PlatformException(code: 'unsupported_platform');
  }
  await platform.invokeMethod('saveFile', {
    'path': path,
    'fileName': fileName,
    'mimeType': mimeType,
  });
}

/// Adds the photo or video at [path] to Photos on iOS.
///
/// Throws a [PlatformException] if it could not be added, also when the user
/// denied the permission.
Future<void> saveToPhotosIos({
  required String path,
  required bool isVideo,
}) async {
  if (!Platform.isIOS) {
    throw PlatformException(code: 'unsupported_platform');
  }
  await platform.invokeMethod('saveToPhotos', {
    'path': path,
    'isVideo': isVideo,
  });
}

/// Opens the Files save picker on iOS for the files at [paths].
///
/// Returns whether the user saved them, false if they cancelled.
Future<bool> exportFilesIos(List<String> paths) async {
  if (!Platform.isIOS) {
    throw PlatformException(code: 'unsupported_platform');
  }
  final exported = await platform.invokeMethod<bool>('exportFiles', {
    'paths': paths,
  });
  return exported ?? false;
}

/// Shows the file at [path] in Quick Look on iOS, or in the share sheet if
/// Quick Look can't preview it.
///
/// Completes once the user dismissed it.
Future<void> previewFileIos(String path) async {
  if (!Platform.isIOS) {
    throw PlatformException(code: 'unsupported_platform');
  }
  await platform.invokeMethod('previewFile', {'path': path});
}

/// Opens the file at [path] in its default app on Android.
///
/// Returns false if no app can open it.
Future<bool> openFileAndroid({
  required String path,
  required String mimeType,
}) async {
  if (!Platform.isAndroid) {
    throw PlatformException(code: 'unsupported_platform');
  }
  final opened = await platform.invokeMethod<bool>('openFile', {
    'path': path,
    'mimeType': mimeType,
  });
  return opened ?? false;
}

/// Shows the files at [paths] in the desktop file manager, selected.
///
/// The files are expected in the same folder.
Future<void> showInFileManager(List<String> paths) async {
  if (paths.isEmpty) return;
  try {
    if (Platform.isMacOS) {
      // The app is sandboxed, so Finder is asked through NSWorkspace.
      await platform.invokeMethod('showInFileManager', {'paths': paths});
    } else if (Platform.isWindows) {
      await Process.run('explorer.exe', ['/select,', paths.first]);
    } else if (Platform.isLinux) {
      // The portal selects one file, the others are in the same folder.
      if (!await _openDirectoryLinux(paths.first)) {
        await launchUrl(Uri.directory(p.dirname(paths.first)));
      }
    }
  } catch (e, stackTrace) {
    _log.severe("Failed to show files in file manager: $e", e, stackTrace);
  }
}

/// Shows the file at [path] in the file manager, selected, through the
/// OpenURI portal.
///
/// The portal needs no sandbox hole, unlike talking to FileManager1 directly.
/// Returns false if the portal is missing or too old.
Future<bool> _openDirectoryLinux(String path) async {
  final client = DBusClient.session();
  RandomAccessFile? file;
  try {
    file = await File(path).open();
    await client.callMethod(
      destination: 'org.freedesktop.portal.Desktop',
      path: DBusObjectPath('/org/freedesktop/portal/desktop'),
      interface: 'org.freedesktop.portal.OpenURI',
      name: 'OpenDirectory',
      values: [
        const DBusString(''),
        DBusUnixFd(ResourceHandle.fromFile(file)),
        DBusDict.stringVariant({}),
      ],
      replySignature: DBusSignature('o'),
    );
    return true;
  } catch (e) {
    _log.warning("OpenURI portal failed to open directory: $e");
    return false;
  } finally {
    await file?.close();
    await client.close();
  }
}

/// Returns the directory returned by `getApplicationDocumentsDirectory` on all platforms, except for
/// iOS. On iOS, the directory returned is the `Caches` directory in a shared container of the
/// application group. The container is shared between the application and background extension.
Future<String> getCacheDirectory() async {
  return Platform.isIOS
      ? (await _getSharedCacheDirectoryIOS())!
      : (await getApplicationCacheDirectory()).path;
}

Future<String?> _getSharedCacheDirectoryIOS() async {
  if (Platform.isIOS) {
    try {
      return await platform.invokeMethod('getSharedCacheDirectory');
    } on PlatformException catch (e, stacktrace) {
      _log.severe(
        "Failed to get shared cache directory: '${e.message}'",
        e,
        stacktrace,
      );
      throw PlatformException(code: 'failed_to_get_shared_cache_directory');
    }
  }
  return null;
}

Future<bool> isImageFile(String path) async {
  try {
    return await rust_utils.isImageFile(path: path);
  } catch (e, stacktrace) {
    _log.severe("Failed to check if file is image: '$e'.", e, stacktrace);
  }
  return false;
}

Future<List<String>?> getClipboardFilePaths() async {
  if (Platform.isMacOS || Platform.isWindows || Platform.isLinux) {
    try {
      return await rust_utils.readClipboardFilePaths();
    } catch (e, stacktrace) {
      _log.severe("Failed to get clipboard file paths: '$e'.", e, stacktrace);
    }
  }
  return null;
}

typedef ClipboardImage = ({Uint8List bytes, String mimeType});

final _pastedImages = StreamController<ClipboardImage>.broadcast();

/// Images pasted through the iOS keyboard into whichever text field has focus.
Stream<ClipboardImage> get pastedImages => _pastedImages.stream;

ClipboardImage? _parseClipboardImage(Object? arguments) {
  if (arguments is! Map) return null;
  final bytes = arguments['bytes'];
  final mimeType = arguments['mimeType'];
  if (bytes is! Uint8List || bytes.isEmpty || mimeType is! String) return null;
  return (bytes: bytes, mimeType: mimeType);
}

Future<ClipboardImage?> getClipboardImage() async {
  if (Platform.isIOS || Platform.isAndroid) {
    try {
      return _parseClipboardImage(
        await platform.invokeMethod('getClipboardImage'),
      );
    } on PlatformException catch (e, stacktrace) {
      _log.severe(
        "Failed to get clipboard image: '${e.message}'.",
        e,
        stacktrace,
      );
    }
  } else if (Platform.isMacOS || Platform.isWindows || Platform.isLinux) {
    try {
      final bytes = await rust_utils.readClipboardImage();
      if (bytes == null) return null;
      // Desktop path re-encodes to PNG (lossless, alpha-preserving).
      return (bytes: bytes, mimeType: 'image/png');
    } catch (e, stacktrace) {
      _log.severe("Failed to get clipboard image: '$e'.", e, stacktrace);
    }
  }
  return null;
}

Future<void> setBadgeCount(int count) async {
  // Make sure we are on iOS or macOS
  if (!Platform.isIOS && !Platform.isMacOS) {
    return;
  }
  try {
    await platform.invokeMethod('setBadgeCount', {'count': count});
  } on PlatformException catch (e, stacktrace) {
    _log.severe("Failed to set badge count: '${e.message}'.", e, stacktrace);
  }
}

/// Lets the native Android splash screen close, once we know whether the app
/// is landing on Home or the intro screen.
Future<void> dismissSplashScreen() async {
  if (!Platform.isAndroid) return;
  try {
    await platform.invokeMethod('dismissSplashScreen');
  } on PlatformException catch (e, stacktrace) {
    _log.severe(
      "Failed to dismiss splash screen: '${e.message}'.",
      e,
      stacktrace,
    );
  }
}

Future<int?> beginBackgroundTask() async {
  if (!Platform.isIOS) return null;
  try {
    final result = await platform.invokeMethod('beginBackgroundTask');
    if (result is int) return result;
  } on PlatformException catch (e, stacktrace) {
    _log.severe(
      "Failed to begin background task: '${e.message}'.",
      e,
      stacktrace,
    );
  }
  return null;
}

Future<void> endBackgroundTask(int? taskId) async {
  if (!Platform.isIOS || taskId == null) return;
  try {
    await platform.invokeMethod('endBackgroundTask', {'taskId': taskId});
  } on PlatformException catch (e, stacktrace) {
    _log.severe(
      "Failed to end background task: '${e.message}'.",
      e,
      stacktrace,
    );
  }
}

FutureOr<void> sendNotification(NotificationContent content) async {
  try {
    final conversation = content.conversation;
    final arguments = <String, dynamic>{
      'identifier': content.identifier.field0.toString(),
      'title': content.title,
      'body': content.body,
      'chatId': content.chatId.uuid.toString(),
      if (conversation != null) 'conversation': _conversationMap(conversation),
    };
    await platform.invokeMethod('sendNotification', arguments);
  } on PlatformException catch (e, stacktrace) {
    _log.severe("Failed to send notifications: '${e.message}'", e, stacktrace);
  }
}

Map<String, dynamic> _conversationMap(ConversationNotification conversation) {
  return <String, dynamic>{
    'chatTitle': conversation.chatTitle,
    'isGroup': conversation.isGroup,
    'ownDisplayName': conversation.ownDisplayName,
    'participants': conversation.participants.map(_participantMap).toList(),
    'messages': conversation.messages.map(_messageMap).toList(),
    'alert': conversation.alert,
    'newestTimestamp': conversation.newestTimestamp,
    if (conversation.chatAvatar != null) 'chatAvatar': conversation.chatAvatar,
  };
}

Map<String, dynamic> _participantMap(ConversationParticipant participant) {
  return <String, dynamic>{
    'uuid': participant.uuid.toString(),
    'displayName': participant.displayName,
    if (participant.avatar != null) 'avatar': participant.avatar,
  };
}

Map<String, dynamic> _messageMap(ConversationMessage message) {
  return <String, dynamic>{
    if (message.senderUuid != null) 'senderUuid': message.senderUuid.toString(),
    'text': message.text,
    'isReaction': message.isReaction,
    'timestamp': message.timestamp.toInt(),
  };
}

FutureOr<List<NotificationHandle>> getActiveNotifications() async {
  try {
    List<Map<Object?, Object?>> res =
        await platform.invokeListMethod('getActiveNotifications') ?? [];
    return res.map(NotificationHandleExtension.fromMap).nonNulls.toList();
  } on PlatformException catch (e, stacktrace) {
    _log.severe(
      "Failed to get active notifications: '${e.message}'",
      e,
      stacktrace,
    );
  }
  return [];
}

FutureOr<void> cancelNotifications(List<NotificationId> identifiers) async {
  if (identifiers.isEmpty) {
    return;
  }
  try {
    final arguments = <String, dynamic>{
      'identifiers': identifiers.map((id) => id.field0.toString()).toList(),
    };
    await platform.invokeMethod('cancelNotifications', arguments);
  } on PlatformException catch (e, stacktrace) {
    _log.severe(
      "Failed to cancel notifications: '${e.message}'",
      e,
      stacktrace,
    );
  }
}

extension TargetPlatformExtension on TargetPlatform {
  String get name => switch (this) {
    TargetPlatform.android => "Android",
    TargetPlatform.iOS => "iOS",
    TargetPlatform.linux => "Linux",
    TargetPlatform.macOS => "macOS",
    TargetPlatform.windows => "Windows",
    TargetPlatform.fuchsia => "Fuchsia",
  };
}
