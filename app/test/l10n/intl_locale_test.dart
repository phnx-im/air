// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/l10n/app_localizations.dart';
import 'package:air/l10n/intl_locale.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:intl/intl.dart';

void main() {
  setUpAll(initializeIntlData);

  const traditional = Locale.fromSubtags(
    languageCode: 'zh',
    scriptCode: 'Hant',
  );
  final monday = DateTime(2026, 3, 9, 14, 5);

  test('formats Traditional Chinese with the Taiwan symbols', () {
    expect(intlLocaleName(traditional), 'zh_TW');
    expect(
      DateFormat.EEEE(intlLocaleName(traditional))
          .format(DateTime(2023, 12, 11)),
      '星期一',
    );
  });

  test('keeps every other locale under its own name', () {
    expect(intlLocaleName(const Locale('de')), 'de');
    expect(intlLocaleName(const Locale('en', 'US')), 'en_US');
    expect(intlLocaleName(const Locale('pt', 'PT')), 'pt_PT');
  });

  test('formats Luxembourgish dates with the CLDR names', () {
    final lb = intlLocaleName(const Locale('lb'));
    expect(DateFormat.EEEE(lb).format(monday), 'Méindeg');
    expect(DateFormat.yMMMMd(lb).format(monday), '9. Mäerz 2026');
    expect(DateFormat.MMMEd(lb).format(monday), 'Méi., 9. Mäe.');
    expect(DateFormat.jm(lb).format(monday), '14:05');
  });

  test('formats a Luxembourgish region through the language', () {
    final lu = intlLocaleName(const Locale('lb', 'LU'));
    expect(DateFormat.EEEE(lu).format(monday), 'Méindeg');
  });

  test('keeps the date names of the locales intl ships', () {
    String weekday(Locale locale) =>
        DateFormat.EEEE(intlLocaleName(locale)).format(monday);
    expect(weekday(const Locale('de')), 'Montag');
    expect(weekday(const Locale('ga')), 'Dé Luain');
    expect(weekday(traditional), '星期一');
  });

  test('formats numbers per locale, Luxembourgish with a decimal comma', () {
    String size(String locale) => NumberFormat.decimalPatternDigits(
      locale: locale,
      decimalDigits: 2,
    ).format(1234.5);
    expect(size('lb'), '1.234,50');
    expect(size('de'), '1.234,50');
    expect(size('ga'), '1,234.50');
    expect(size('zh_Hant'), '1,234.50');
  });

  test('every supported locale has date symbols', () {
    for (final locale in AppLocalizations.supportedLocales) {
      expect(
        DateFormat.localeExists(intlLocaleName(locale)),
        isTrue,
        reason: locale.toString(),
      );
    }
  });

  test('every supported locale formats an attachment size', () {
    for (final locale in AppLocalizations.supportedLocales) {
      final localizations = lookupAppLocalizations(locale);
      expect(
        () => localizations.attachmentSize(1234.5, 'KB'),
        returnsNormally,
        reason: locale.toString(),
      );
    }
  });

  test('writes a Luxembourgish attachment size with a decimal comma', () {
    final localizations = lookupAppLocalizations(const Locale('lb'));
    expect(localizations.attachmentSize(1234.5, 'KB'), contains('1.234,50'));
  });
}
