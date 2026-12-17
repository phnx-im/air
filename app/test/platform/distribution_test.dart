// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/platform/distribution.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('updateSourceUrl', () {
    test('sends store builds to their store listing', () {
      expect(
        updateSourceUrl(.iOS, foss: false),
        Uri.parse('https://apps.apple.com/app/id6749467927'),
      );
      expect(
        updateSourceUrl(.macOS, foss: false),
        Uri.parse('macappstore://apps.apple.com/app/id6749467927'),
      );
      expect(
        updateSourceUrl(.android, foss: false),
        Uri.parse('https://play.google.com/store/apps/details?id=ms.air'),
      );
    });

    test('sends FOSS builds to the APK page, not Google Play', () {
      expect(
        updateSourceUrl(.android, foss: true),
        Uri.parse('https://air.ms/download/android-apk'),
      );
    });

    test('sends direct downloads to their download page', () {
      expect(
        updateSourceUrl(.windows, foss: false),
        Uri.parse('https://air.ms/download/windows'),
      );
      expect(
        updateSourceUrl(.linux, foss: false),
        Uri.parse('https://air.ms/download/linux'),
      );
    });

    test('sends an unknown platform to the download overview', () {
      expect(
        updateSourceUrl(.fuchsia, foss: false),
        Uri.parse('https://air.ms/download'),
      );
    });
  });
}
