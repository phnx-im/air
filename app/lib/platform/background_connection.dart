// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:io';

import 'package:air/core/core.dart';
import 'package:air/platform/app_store.dart';
import 'package:air/platform/method_channel.dart';
import 'package:flutter/services.dart';
import 'package:logging/logging.dart';

final _log = Logger('BackgroundConnection');

/// Whether this build keeps listening to the queue in the background, in
/// place of push notifications.
///
/// A foreground service keeps the app alive meanwhile, see
/// `BackgroundConnectionService.kt`.
bool get backgroundConnectionSupported => Platform.isAndroid && isFossBuild;

/// Whether the background connection is turned on, read once from Android.
bool backgroundConnectionEnabled = false;

/// Hook of the user cubit, called when the foreground service wakes the app.
Future<void> Function(Wake wake)? onWake;

Future<T?> _invoke<T>(String method, [Map<String, Object?>? arguments]) async {
  if (!backgroundConnectionSupported) return null;
  try {
    return await platform.invokeMethod<T>(method, arguments);
  } on PlatformException catch (e, stacktrace) {
    _log.severe("Failed to call $method: '${e.message}'", e, stacktrace);
    return null;
  }
}

/// Reads [backgroundConnectionEnabled].
Future<void> loadBackgroundConnectionEnabled() async {
  backgroundConnectionEnabled = await _invoke<bool>('bgConnIsEnabled') ?? false;
}

/// Starts the connection when a user is loaded, stops it otherwise.
Future<void> setBackgroundConnectionUser({required bool hasUser}) =>
    _invoke<void>('bgConnUserChanged', {'hasUser': hasUser});
