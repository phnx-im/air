// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:io';

import 'package:flutter/services.dart';
import 'package:logging/logging.dart';

/// The built-in updater of the Windows direct download (WinSparkle).
const _channel = MethodChannel('ms.air/updater');

final _log = Logger('Updater');

Future<bool>? _available;

/// Whether this build updates itself.
Future<bool> updaterAvailable() => _available ??= _queryAvailable();

Future<bool> _queryAvailable() async {
  if (!Platform.isWindows) return false;
  try {
    return await _channel.invokeMethod<bool>('isAvailable') ?? false;
  } on MissingPluginException {
    return false;
  } on PlatformException catch (e) {
    _log.severe('Failed to query the updater: $e', e);
    return false;
  }
}

/// Looks for a newer version and shows the updater's own dialog with the
/// result.
Future<void> checkForUpdates() async {
  try {
    await _channel.invokeMethod<void>('checkForUpdates');
  } on PlatformException catch (e) {
    _log.severe('Failed to check for updates: $e', e);
  }
}
