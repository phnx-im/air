// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/l10n/app_localizations.dart';
import 'package:air/l10n/intl_locale.dart';
import 'package:air/l10n/localizations_delegates.dart';
import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoLocalizations;
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialLocalizations;

typedef _FlutterStrings = ({String material, String cupertino, String widgets});

void main() {
  setUpAll(initializeIntlData);

  Future<BuildContext> pumpLocalized(WidgetTester tester, Locale locale) async {
    await tester.pumpWidget(
      Localizations(
        locale: locale,
        delegates: appLocalizationsDelegates,
        child: const SizedBox(),
      ),
    );
    return tester.element(find.byType(SizedBox));
  }

  _FlutterStrings flutterStrings(BuildContext context) => (
    material: MaterialLocalizations.of(context).selectAllButtonLabel,
    cupertino: CupertinoLocalizations.of(context)
        .searchTextFieldPlaceholderLabel,
    widgets: WidgetsLocalizations.of(context).cutButtonLabel,
  );

  // spellchecker:off
  const german = (
    material: 'Alle auswählen',
    cupertino: 'Suche',
    widgets: 'Ausschneiden',
  );
  // spellchecker:on

  testWidgets('Luxembourgish shows the German Flutter strings', (tester) async {
    final context = await pumpLocalized(tester, const Locale('lb'));

    expect(flutterStrings(context), german);
    expect(Directionality.of(context), TextDirection.ltr);
    expect(
      MaterialLocalizations.of(context).formatMediumDate(DateTime(2026, 3, 9)),
      'Mo., 9. März',
    );
  });

  final ownStrings = <Locale, _FlutterStrings>{
    const Locale('de'): german,
    const Locale('ga'): (
      material: 'Roghnaigh gach rud',
      cupertino: 'Cuardaigh',
      widgets: 'Gearr',
    ),
    const Locale.fromSubtags(languageCode: 'zh', scriptCode: 'Hant'): (
      material: '全部選取',
      cupertino: '搜尋',
      widgets: '剪下',
    ),
  };
  for (final MapEntry(key: locale, value: expected) in ownStrings.entries) {
    testWidgets('$locale keeps its own Flutter strings', (tester) async {
      final context = await pumpLocalized(tester, locale);
      expect(flutterStrings(context), expected);
    });
  }

  testWidgets('every supported locale has Material, Cupertino and Widgets '
      'strings', (tester) async {
    for (final locale in AppLocalizations.supportedLocales) {
      final context = await pumpLocalized(tester, locale);
      expect(
        () => flutterStrings(context),
        returnsNormally,
        reason: locale.toString(),
      );
    }
  });
}
