// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/platform/updater.dart';
import 'package:flutter/foundation.dart';
import 'package:logging/logging.dart';
import 'package:url_launcher/url_launcher.dart';

/// Whether this is the Android build without Google Play Services
const bool isFossBuild = bool.fromEnvironment('AIR_FOSS');

final _log = Logger('Distribution');

/// Where a build for [platform] gets its updates from.
///
/// Store links omit the region, so each store opens the user's own
/// storefront.
Uri updateSourceUrl(TargetPlatform platform, {required bool foss}) =>
    Uri.parse(switch (platform) {
      .iOS => 'https://apps.apple.com/app/id6749467927',
      // The https link would open the listing in the browser.
      .macOS => 'macappstore://apps.apple.com/app/id6749467927',
      .android when foss => 'https://air.ms/download/android-apk',
      .android => 'https://play.google.com/store/apps/details?id=ms.air',
      .windows => 'https://air.ms/download/windows',
      .linux => 'https://air.ms/download/linux',
      .fuchsia => 'https://air.ms/download',
    });

/// Opens where this build gets its updates from.
///
/// A Windows build with the built-in updater checks for an update in place.
Future<void> openUpdateSource() async {
  if (await updaterAvailable()) {
    await checkForUpdates();
    return;
  }
  final url = updateSourceUrl(defaultTargetPlatform, foss: isFossBuild);
  if (!await launchUrl(url, mode: LaunchMode.externalApplication)) {
    _log.warning('No app opens the update source $url');
  }
}
