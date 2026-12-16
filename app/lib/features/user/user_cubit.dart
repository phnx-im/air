// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:io';

import 'package:air/platform/background_connection.dart';
import 'package:air/core/core.dart';
import 'package:air/features/navigation/navigation_cubit.dart';
import 'package:air/platform/method_channel.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:logging/logging.dart';

final _log = Logger('UserCubit');

/// Wrapper of the [UserCubitBase] that implements a [StateStreamableSource]
///
// See <https://github.com/phnx-im/air/issues/248>
class UserCubit implements StateStreamableSource<UiUser> {
  UserCubit({
    required User user,
    required NavigationCubit navigationCubit,
    required Stream<AppState> appStateStream,
  }) : _impl = UserCubitBase(
         user: user,
         notificationContext: navigationCubit.notificationContext,
       ) {
    _appStateSubscription = appStateStream.listen((appState) {
      _appState.value = appState;
      _impl.setAppState(appState: appState);
    });
    onWake = _wake;
    if (Platform.isIOS || Platform.isMacOS) {
      _badgeCountSubscription = _impl.badgeCountStream().listen(
        setBadgeCount,
        onError: (Object error, StackTrace stackTrace) {
          _log.severe('Badge count stream failed: $error', error, stackTrace);
        },
      );
    }
  }

  final UserCubitBase _impl;
  late final StreamSubscription<AppState> _appStateSubscription;
  StreamSubscription<int>? _badgeCountSubscription;
  final ValueNotifier<AppState> _appState = ValueNotifier(AppState.foreground);

  UserCubitBase get impl => _impl;
  AppState get appState => _appState.value;
  ValueListenable<AppState> get appStateListenable => _appState;

  Future<void> _wake(Wake wake) => _impl.onWake(wake: wake);

  @override
  FutureOr<void> close() {
    _appStateSubscription.cancel();
    _appState.dispose();
    // Another user's cubit may own the hook after an account switch
    if (onWake == _wake) {
      onWake = null;
    }
    if (_badgeCountSubscription case final subscription?) {
      subscription.cancel();
      unawaited(setBadgeCount(0));
    }
    _impl.close();
  }

  @override
  bool get isClosed => _impl.isClosed;

  @override
  UiUser get state => _impl.state;

  @override
  Stream<UiUser> get stream => _impl.stream();

  // Cubit methods

  Future<void> setProfile({String? displayName, Uint8List? profilePicture}) =>
      _impl.setProfile(
        displayName: displayName,
        profilePicture: profilePicture,
      );

  /// Adds the given users to the chat.
  ///
  /// Users whose client is not compatible with the group are left out and
  /// returned.
  @useResult
  Future<List<UiUserId>> addUserToChat(ChatId chatId, List<UiUserId> userIds) =>
      _impl.addUsersToChat(chatId, userIds);

  Future<void> removeUserFromChat(ChatId chatId, UiUserId userId) =>
      _impl.removeUserFromChat(chatId, userId);

  Future<void> leaveChat(ChatId chatId) => _impl.leaveChat(chatId);

  Future<void> deleteChat(ChatId chatId) => _impl.deleteChat(chatId);

  Future<void> retractContactRequest(ChatId chatId) =>
      _impl.retractContactRequest(chatId);

  Future<void> declineContactRequest(ChatId chatId) =>
      _impl.declineContactRequest(chatId);

  Future<void> devEraseChat(ChatId chatId) => _impl.devEraseChat(chatId);

  Future<List<UiContact>> get contacts => _impl.contacts;

  Future<bool> addUsername(UiUsername username) =>
      _impl.addUsername(username: username);

  Future<void> removeUsername(UiUsername username) =>
      _impl.removeUsername(username: username);

  Future<List<UiContact>> addableContacts(ChatId chatId) =>
      _impl.addableContacts(chatId: chatId);

  Future<void> blockContact(UiUserId userId) =>
      _impl.blockContact(userId: userId);

  Future<void> unblockContact(UiUserId userId) =>
      _impl.unblockContact(userId: userId);

  Future<void> setContactVerified(UiUserId userId, bool verified) =>
      _impl.setContactVerified(userId: userId, verified: verified);

  Future<void> reportSpam(UiUserId spammerId) =>
      _impl.reportSpam(spammerId: spammerId);

  Future<UiAccountDeletionStatus> deleteAccount({
    required String confirmationText,
  }) => _impl.deleteAccount(confirmationText: confirmationText);

  Future<void> accountDeletionAbortReported() =>
      _impl.accountDeletionAbortReported();

  Future<UiContact?> contact({required UiUserId userId}) =>
      _impl.contact(userId: userId);

  Future<ChatId> addContactFromGroup({
    required ChatId chatId,
    required UiUserId userId,
  }) => _impl.addContactFromGroup(chatId: chatId, userId: userId);

  Future<UsernameHash?> checkUsernameExists({required UiUsername username}) =>
      _impl.checkUsernameExists(username: username);

  /// Whether a contact request to [username] is pending.
  Future<bool> hasPendingContactRequest({required UiUsername username}) =>
      _impl.hasPendingContactRequest(username: username);

  Future<intArray12> safetyCodes(UiUserId userId) =>
      _impl.safetyCodes(otherUserId: userId);

  Future<String> uploadLogs() async {
    final cacheDir = await getCacheDirectory();
    return _impl.uploadLogs(cacheDir: cacheDir);
  }

  /// Drives the acceptor side of linking. Connects to the relay, emits
  /// [MultiDeviceLinkEvent_AwaitingConfirmation] once connected, then completes
  /// the handshake after the user approves via [confirmation].
  Stream<MultiDeviceLinkEvent> linkDevice(
    String code,
    MultiDeviceLinkConfirmation confirmation,
  ) => multiDeviceLinkClient(
    userCubit: _impl,
    code: code,
    confirmation: confirmation,
  );

  /// Decodes the QR codes in a camera [frame] and returns a linking code.
  ///
  /// Returns null if the frame holds no QR code with a linking URL for this
  /// user's home server.
  Future<String?> decodeLinkingQr(LumaFrame frame) =>
      _impl.decodeMultiDeviceLinkingQr(frame: frame);
}
