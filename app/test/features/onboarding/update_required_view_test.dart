// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/features/onboarding/update_required_view.dart';
import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:air/l10n/app_localizations.dart' show lookupAppLocalizations;
import 'package:air/l10n/l10n.dart';

import '../../helpers.dart';

void main() {
  group('UpdateRequiredView', () {
    Widget buildSubject(TargetPlatform platform, {bool foss = false}) =>
        Builder(
          builder: (context) {
            return MaterialApp(
              debugShowCheckedModeBanner: false,
              theme: testThemeData(MediaQuery.platformBrightnessOf(context)),
              localizationsDelegates: appLocalizationsDelegates,
              home: UpdateRequiredView(platform: platform, foss: foss),
            );
          },
        );

    testWidgets(
      'renders correctly on phone',
      (tester) async {
        await tester.pumpWidget(buildSubject(defaultTargetPlatform));
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/update_required_view.png'),
        );
      },
      variant: const TargetPlatformVariant({
        TargetPlatform.android,
        TargetPlatform.iOS,
      }),
    );

    testWidgets('does not send FOSS builds to Google Play', (tester) async {
      await tester.pumpWidget(buildSubject(.android, foss: true));
      final loc = lookupAppLocalizations(const Locale('en'));
      expect(find.text(loc.appOutdatedScreen_descriptionGeneric), findsOne);
      expect(
        find.text(loc.appOutdatedScreen_descriptionGooglePlay),
        findsNothing,
      );
      expect(find.text(loc.appOutdatedScreen_action), findsOne);
    });

    testWidgets('tells Windows users to download the update', (tester) async {
      await tester.pumpWidget(buildSubject(.windows));
      final loc = lookupAppLocalizations(const Locale('en'));
      expect(
        find.text(loc.appOutdatedScreen_descriptionDirectDownload),
        findsOne,
      );
      expect(find.text(loc.appOutdatedScreen_action), findsOne);
    });

    // Only the host's own desktop platform can be pinned, so the other desktop
    // platforms render on it with their own text.
    for (final platform in [
      TargetPlatform.macOS,
      TargetPlatform.windows,
      TargetPlatform.linux,
    ]) {
      testWidgets('renders correctly on ${platform.name}', (tester) async {
        sizeView(tester, desktopViewSize);
        await tester.pumpWidget(buildSubject(platform));
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile(
            'goldens/update_required_view_${platform.name.toLowerCase()}.png',
          ),
        );
      }, variant: desktopPlatform);
    }
  });
}
