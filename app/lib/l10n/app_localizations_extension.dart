// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/l10n/app_localizations.dart';

extension AppLocalizationsExtension on AppLocalizations {
  /// Formats a size like devices do: decimal units and at most one decimal.
  ///
  /// The size is rounded up, so a file just over a limit never shows as the
  /// limit itself.
  String bytesToHumanReadable(int bytes) {
    final List<String> byteUnits = [
      byteUnit_B,
      byteUnit_KB,
      byteUnit_MB,
      byteUnit_GB,
      byteUnit_TB,
      byteUnit_PB,
      byteUnit_EB,
      byteUnit_ZB,
      byteUnit_YB,
    ];

    // Tenths of the unit, rounded up. Rounding may carry into the next unit.
    var unit = 0;
    var divisor = 1;
    var tenths = bytes * 10;
    while (unit < byteUnits.length - 1 && tenths >= 10000) {
      unit++;
      divisor *= 1000;
      tenths = (bytes * 10 + divisor - 1) ~/ divisor;
    }

    return attachmentSize(tenths / 10, byteUnits[unit]);
  }
}
