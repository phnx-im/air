// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:io';

import 'package:air/platform/method_channel.dart';
import 'package:flutter/services.dart';
import 'package:logging/logging.dart';

final _log = Logger('AppSettings');

/// Opens the system settings of Air on Android and iOS, where the user grants
/// the permissions Air asked for.
Future<void> openAppSettings() async {
  if (!Platform.isIOS && !Platform.isAndroid) {
    return;
  }
  try {
    await platform.invokeMethod<void>('openAppSettings');
  } on PlatformException catch (e, stackTrace) {
    _log.severe(
      "Failed to open the app settings: '${e.message}'",
      e,
      stackTrace,
    );
  }
}
