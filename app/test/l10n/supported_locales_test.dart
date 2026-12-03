// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/l10n/supported_locales.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('supportedLocalesWithFallback', () {
    const fallback = Locale('en', 'US');
    test('moves English (US) to the front and removes bare English', () {
      final locales = <Locale>[
        const Locale('de'),
        const Locale('en'),
        const Locale('fr'),
      ];

      final result = supportedLocalesWithFallback(locales, fallback);

      expect(
        result,
        orderedEquals(<Locale>[
          const Locale('en', 'US'),
          const Locale('de'),
          const Locale('fr'),
        ]),
      );
    });

    test('keeps order of non-English locales and avoids duplicates', () {
      final locales = <Locale>[
        const Locale('de'),
        const Locale('en'),
        const Locale('fr'),
      ];

      final result = supportedLocalesWithFallback(locales, fallback);

      expect(
        result,
        orderedEquals(<Locale>[
          const Locale('en', 'US'),
          const Locale('de'),
          const Locale('fr'),
        ]),
      );
    });

    test('returns original list when English is not supported', () {
      final locales = <Locale>[const Locale('de'), const Locale('fr')];

      final result = supportedLocalesWithFallback(locales, fallback);

      expect(
        result,
        orderedEquals(<Locale>[const Locale('de'), const Locale('fr')]),
      );
    });
  });

  group('resolveLocaleList', () {
    const simplified = Locale('zh');
    const traditional = Locale.fromSubtags(
      languageCode: 'zh',
      scriptCode: 'Hant',
    );
    const supported = <Locale>[Locale('en'), simplified, traditional];

    test('matches a scripted Chinese locale on its script', () {
      expect(
        resolveLocaleList(const [
          Locale.fromSubtags(
            languageCode: 'zh',
            scriptCode: 'Hant',
            countryCode: 'TW',
          ),
        ], supported),
        traditional,
      );
      expect(
        resolveLocaleList(const [
          Locale.fromSubtags(
            languageCode: 'zh',
            scriptCode: 'Hans',
            countryCode: 'CN',
          ),
        ], supported),
        simplified,
      );
    });

    test('restores the script of a Chinese locale reported without one', () {
      for (final region in ['TW', 'HK', 'MO']) {
        expect(
          resolveLocaleList([Locale('zh', region)], supported),
          traditional,
          reason: region,
        );
      }
    });

    test('leaves Simplified Chinese regions on the base locale', () {
      expect(
        resolveLocaleList(const [Locale('zh', 'CN')], supported),
        simplified,
      );
      expect(
        resolveLocaleList(const [Locale('zh', 'SG')], supported),
        simplified,
      );
      expect(resolveLocaleList(const [Locale('zh')], supported), simplified);
    });

    test('walks the preferred list in order', () {
      expect(
        resolveLocaleList(const [Locale('ja'), Locale('zh', 'TW')], supported),
        traditional,
      );
    });

    test('falls back to the first supported locale', () {
      expect(
        resolveLocaleList(const [Locale('ja')], supported),
        const Locale('en'),
      );
      expect(resolveLocaleList(null, supported), const Locale('en'));
    });
  });

  group('resolveLocaleList for Serbian', () {
    const cyrillic = Locale('sr');
    const latin = Locale.fromSubtags(languageCode: 'sr', scriptCode: 'Latn');
    const supported = <Locale>[Locale('en'), cyrillic, latin];
    const latinLinux = {'LANG': 'sr_RS.UTF-8@latin'};

    Locale resolve(Locale locale, Map<String, String> environment) =>
        resolveLocaleList([locale], supported, environment: environment);

    test('matches a scripted Serbian locale on its script', () {
      const scripted = Locale.fromSubtags(
        languageCode: 'sr',
        scriptCode: 'Latn',
        countryCode: 'RS',
      );
      expect(resolve(scripted, const {}), latin);
      expect(resolve(const Locale('sr', 'RS'), const {}), cyrillic);
    });

    test('restores Latin from the @latin modifier Linux drops', () {
      expect(resolve(const Locale('sr', 'RS'), latinLinux), latin);
      expect(
        resolve(const Locale('sr', 'ME'), const {'LANG': 'sr_ME@latin'}),
        latin,
      );
    });

    test('keeps Cyrillic without the modifier or in another region', () {
      expect(
        resolve(const Locale('sr', 'RS'), const {'LANG': 'sr_RS.UTF-8'}),
        cyrillic,
      );
      expect(resolve(const Locale('sr', 'ME'), latinLinux), cyrillic);
    });

    test('keeps a bare Serbian locale, which the app picker stores', () {
      expect(resolve(cyrillic, latinLinux), cyrillic);
      expect(resolve(cyrillic, const {'LANGUAGE': 'sr@latin'}), cyrillic);
    });

    test('reads the variable the Linux embedder reads', () {
      expect(
        resolve(const Locale('sr', 'RS'), const {
          'LANGUAGE': 'sr_RS@latin:en_US',
          'LANG': 'sr_RS.UTF-8',
        }),
        latin,
      );
      expect(
        resolve(const Locale('sr', 'RS'), const {
          'LC_ALL': 'sr_RS.UTF-8',
          'LANG': 'sr_RS.UTF-8@latin',
        }),
        cyrillic,
      );
      expect(
        resolve(const Locale('sr', 'RS'), const {
          'LANGUAGE': '',
          'LANG': 'sr_RS.UTF-8@latin',
        }),
        latin,
      );
    });
  });
}
