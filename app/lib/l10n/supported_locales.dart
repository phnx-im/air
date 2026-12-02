// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:io';

import 'package:flutter/widgets.dart';

/// Returns a locale list with fallback forced to the front, if it is contained
/// in the list.
List<Locale> supportedLocalesWithFallback(
  List<Locale> locales,
  Locale fallback,
) {
  bool isFallback(Locale locale) => locale == fallback;

  bool isBareFallback(Locale locale) =>
      locale.languageCode == fallback.languageCode &&
      (locale.countryCode == null || locale.countryCode!.isEmpty);

  final mutableLocales = locales.toList(growable: true);
  final hasFallback = mutableLocales.any(
    (locale) => locale.languageCode == fallback.languageCode,
  );
  if (!hasFallback) {
    return mutableLocales;
  }

  mutableLocales.retainWhere(
    (locale) => !isFallback(locale) && !isBareFallback(locale),
  );
  mutableLocales.insert(0, fallback);

  return mutableLocales;
}

/// Resolves the device's preferred locales against [supported] the way
/// [WidgetsApp] does on its own, after restoring the script of a Chinese or
/// Serbian locale that arrived without one.
///
/// iOS and Android report Chinese with its script, as in `zh_Hant_TW`, and
/// the default resolution matches that on language and script. The Linux
/// embedder never reports a script and Windows does not always, so the same
/// device arrives as `zh_TW`, which would otherwise fall through to the bare
/// `zh` entry and show Simplified Chinese to a Traditional reader.
///
/// Linux names Serbian in Latin script `sr_RS@latin`, and the embedder drops
/// the modifier, so that reader would see Cyrillic. [environment] holds the
/// variables the locale came from and defaults to the process environment on
/// Linux.
Locale resolveLocaleList(
  List<Locale>? preferred,
  Iterable<Locale> supported, {
  Map<String, String>? environment,
}) {
  final latinRegions = latinSerbianRegions(environment ?? _linuxEnvironment());
  final withScripts = preferred
      ?.map(_withChineseScript)
      .map((locale) => _withSerbianScript(locale, latinRegions))
      .toList();
  return basicLocaleListResolution(withScripts, supported);
}

/// Regions that write Chinese in the Traditional script.
const _traditionalChineseRegions = {'TW', 'HK', 'MO'};

Locale _withChineseScript(Locale locale) {
  if (locale.languageCode != 'zh' || locale.scriptCode != null) {
    return locale;
  }
  if (!_traditionalChineseRegions.contains(locale.countryCode)) {
    return locale;
  }
  return Locale.fromSubtags(
    languageCode: 'zh',
    scriptCode: 'Hant',
    countryCode: locale.countryCode,
  );
}

Map<String, String> _linuxEnvironment() =>
    Platform.isLinux ? Platform.environment : const {};

/// Regions whose Serbian locale the Linux environment marks `@latin`.
///
/// The embedder reads the message locale from the first set variable among
/// `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and `LANG`, and `LANGUAGE` may list
/// several locales separated by colons. We skip an entry without a region.
/// It reaches the app as a bare `sr`, which looks the same as Cyrillic picked
/// in the app, and we never override that choice.
@visibleForTesting
Set<String> latinSerbianRegions(Map<String, String> environment) {
  final value = ['LANGUAGE', 'LC_ALL', 'LC_MESSAGES', 'LANG']
      .map((name) => environment[name] ?? '')
      .firstWhere((value) => value.isNotEmpty, orElse: () => '');
  final pattern = RegExp(r'^sr_([A-Z]{2})(\.[^@]*)?@latin$');
  return {
    for (final entry in value.split(':'))
      if (pattern.firstMatch(entry.trim()) case final match?) match.group(1)!,
  };
}

Locale _withSerbianScript(Locale locale, Set<String> latinRegions) {
  if (locale.languageCode != 'sr' || locale.scriptCode != null) {
    return locale;
  }
  if (!latinRegions.contains(locale.countryCode)) {
    return locale;
  }
  return Locale.fromSubtags(
    languageCode: 'sr',
    scriptCode: 'Latn',
    countryCode: locale.countryCode,
  );
}
