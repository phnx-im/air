// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/l10n/intl_data_lb.dart';
import 'package:flutter/widgets.dart';
import 'package:intl/date_symbol_data_custom.dart';
import 'package:intl/date_symbol_data_local.dart';
import 'package:intl/number_symbols_data.dart';

/// Loads the date symbols `intl` ships and adds the Luxembourgish date and
/// number symbols it lacks.
///
/// Every engine calls this once before it formats a date or a number.
Future<void> initializeIntlData() async {
  await initializeDateFormatting();
  // The custom initializer adds lb to the maps loaded above. Called first, it
  // would install empty maps that initializeDateFormatting then keeps.
  initializeDateFormattingCustom(
    locale: 'lb',
    symbols: lbDateSymbols,
    patterns: lbDatePatterns,
  );
  // intl has no API to add a number locale, but NumberFormat looks every
  // locale up in this public map, including the one gen-l10n passes.
  numberFormatSymbols['lb'] = lbNumberSymbols;
}

/// The locale name to format dates and numbers with through `intl`.
///
/// `intl` ships symbols for `zh`, `zh_CN`, `zh_HK` and `zh_TW` and none for
/// the script-only `zh_Hant`, which it would resolve to the Simplified `zh`
/// data and write weekdays as 周一 rather than 週一. Every other supported
/// locale has symbols under its own name, `lb` once [initializeIntlData] has
/// registered them.
String intlLocaleName(Locale locale) {
  if (locale.languageCode == 'zh' && locale.scriptCode == 'Hant') {
    return 'zh_TW';
  }
  return locale.toString();
}
