// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
// SPDX-FileCopyrightText: 2015-2024 Unicode, Inc.
//
// SPDX-License-Identifier: AGPL-3.0-or-later AND Unicode-3.0

/// Luxembourgish date and number symbols, which `intl` does not ship.
///
/// The data comes from CLDR 49 (cldr-json 49.0.0), namely
/// `main/lb/ca-gregorian.json`, `main/lb/numbers.json` and the week, time and
/// currency data of Luxembourg in `supplemental/`. The fields follow the `de`
/// entries of `intl`'s generated data.
library;

import 'package:intl/date_symbols.dart';
import 'package:intl/number_symbols.dart';

/// Names and formats `DateFormat` writes Luxembourgish dates with.
final lbDateSymbols = DateSymbols(
  NAME: 'lb',
  ERAS: const ['v. Chr.', 'n. Chr.'],
  ERANAMES: const ['v. Chr.', 'n. Chr.'],
  NARROWMONTHS: const [
    'J',
    'F',
    'M',
    'A',
    'M',
    'J',
    'J',
    'A',
    'S',
    'O',
    'N',
    'D',
  ],
  STANDALONENARROWMONTHS: const [
    'J',
    'F',
    'M',
    'A',
    'M',
    'J',
    'J',
    'A',
    'S',
    'O',
    'N',
    'D',
  ],
  MONTHS: const [
    'Januar',
    'Februar',
    'Mäerz',
    'Abrëll',
    'Mee',
    'Juni',
    'Juli',
    'August',
    'September',
    'Oktober',
    'November',
    'Dezember',
  ],
  STANDALONEMONTHS: const [
    'Januar',
    'Februar',
    'Mäerz',
    'Abrëll',
    'Mee',
    'Juni',
    'Juli',
    'August',
    'September',
    'Oktober',
    'November',
    'Dezember',
  ],
  SHORTMONTHS: const [
    'Jan.',
    'Feb.',
    'Mäe.',
    'Abr.',
    'Mee',
    'Juni',
    'Juli',
    'Aug.',
    'Sep.',
    'Okt.',
    'Nov.',
    'Dez.',
  ],
  STANDALONESHORTMONTHS: const [
    'Jan',
    'Feb',
    'Mäe',
    'Abr',
    'Mee',
    'Jun',
    'Jul',
    'Aug',
    'Sep',
    'Okt',
    'Nov',
    'Dez',
  ],
  WEEKDAYS: const [
    'Sonndeg',
    'Méindeg',
    'Dënschdeg',
    'Mëttwoch',
    'Donneschdeg',
    'Freideg',
    'Samschdeg',
  ],
  STANDALONEWEEKDAYS: const [
    'Sonndeg',
    'Méindeg',
    'Dënschdeg',
    'Mëttwoch',
    'Donneschdeg',
    'Freideg',
    'Samschdeg',
  ],
  SHORTWEEKDAYS: const ['Son.', 'Méi.', 'Dën.', 'Mët.', 'Don.', 'Fre.', 'Sam.'],
  STANDALONESHORTWEEKDAYS: const [
    'Son',
    'Méi',
    'Dën',
    'Mët',
    'Don',
    'Fre',
    'Sam',
  ],
  NARROWWEEKDAYS: const ['S', 'M', 'D', 'M', 'D', 'F', 'S'],
  STANDALONENARROWWEEKDAYS: const ['S', 'M', 'D', 'M', 'D', 'F', 'S'],
  SHORTQUARTERS: const ['Q1', 'Q2', 'Q3', 'Q4'],
  QUARTERS: const ['1. Quartal', '2. Quartal', '3. Quartal', '4. Quartal'],
  AMPMS: const ['moies', 'nomëttes'],
  DATEFORMATS: const ['EEEE, d. MMMM y', 'd. MMMM y', 'd. MMM y', 'dd.MM.yy'],
  TIMEFORMATS: const ['HH:mm:ss zzzz', 'HH:mm:ss z', 'HH:mm:ss', 'HH:mm'],
  DATETIMEFORMATS: const ['{1} {0}', '{1} {0}', '{1} {0}', '{1} {0}'],
  // Weeks start on Monday, and the first week of a year holds its first
  // Thursday. intl counts days from Monday as 0.
  FIRSTDAYOFWEEK: 0,
  WEEKENDRANGE: const [5, 6],
  FIRSTWEEKCUTOFFDAY: 3,
);

/// The pattern `DateFormat` uses for each of `intl`'s skeletons in
/// Luxembourgish.
///
/// Each entry is the closest `availableFormats` pattern of CLDR, with its
/// fields widened where the skeleton asks for a longer form, as `intl`
/// derives its own data. Luxembourg uses the 24-hour clock, which turns the
/// `j` skeletons into `H` ones.
const lbDatePatterns = <String, String>{
  'd': 'd',
  'E': 'ccc',
  'EEEE': 'cccc',
  'LLL': 'LLL',
  'LLLL': 'LLLL',
  'M': 'L',
  'Md': 'd.M.',
  'MEd': 'EEE, d.M.',
  'MMM': 'LLL',
  'MMMd': 'd. MMM',
  'MMMEd': 'EEE, d. MMM',
  'MMMM': 'LLLL',
  'MMMMd': 'd. MMMM',
  // CLDR has no MMMMEd of its own for lb, only the root pattern `MMMM d, E`
  // in English order. We widen lb's own MMMEd instead, which is what ICU 78
  // writes with CLDR 48, before root gained that pattern.
  'MMMMEEEEd': 'EEEE, d. MMMM',
  'QQQ': 'QQQ',
  'QQQQ': 'QQQQ',
  'y': 'y',
  'yM': 'M.y',
  'yMd': 'd.M.y',
  'yMEd': 'EEE, d.M.y',
  'yMMM': 'MMM y',
  'yMMMd': 'd. MMM y',
  'yMMMEd': 'EEE, d. MMM y',
  'yMMMM': 'MMMM y',
  'yMMMMd': 'd. MMMM y',
  'yMMMMEEEEd': 'EEEE, d. MMMM y',
  'yQQQ': 'QQQ y',
  'yQQQQ': 'QQQQ y',
  'H': "HH 'Auer'",
  'Hm': 'HH:mm',
  'Hms': 'HH:mm:ss',
  'j': "HH 'Auer'",
  'jm': 'HH:mm',
  'jms': 'HH:mm:ss',
  'jmv': 'HH:mm v',
  'jmz': 'HH:mm z',
  'jz': 'HH z',
  'm': 'm',
  'ms': 'mm:ss',
  's': 's',
  'v': 'v',
  'z': 'z',
  'zzzz': 'zzzz',
  'ZZZZ': 'ZZZZ',
};

/// Separators and patterns `NumberFormat` writes Luxembourgish numbers with.
const lbNumberSymbols = NumberSymbols(
  NAME: 'lb',
  DECIMAL_SEP: ',',
  GROUP_SEP: '.',
  PERCENT: '%',
  ZERO_DIGIT: '0',
  PLUS_SIGN: '+',
  MINUS_SIGN: '-',
  EXP_SYMBOL: 'E',
  PERMILL: '‰',
  INFINITY: '∞',
  NAN: 'NaN',
  DECIMAL_PATTERN: '#,##0.###',
  SCIENTIFIC_PATTERN: '#E0',
  PERCENT_PATTERN: '#,##0\u00A0%',
  CURRENCY_PATTERN: '#,##0.00\u00A0¤',
  DEF_CURRENCY_CODE: 'EUR',
);
