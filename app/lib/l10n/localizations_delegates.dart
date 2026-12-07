// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/l10n/app_localizations.dart';
import 'package:cupertino_ui/cupertino_ui.dart'
    show CupertinoLocalizations, GlobalCupertinoLocalizations;
import 'package:flutter/widgets.dart';
import 'package:flutter_localizations/flutter_localizations.dart'
    show GlobalWidgetsLocalizations;
import 'package:material_ui/material_ui.dart'
    show GlobalMaterialLocalizations, MaterialLocalizations;

/// Localization delegates for the app, including Material and Cupertino.
///
/// Use this instead of [AppLocalizations.localizationsDelegates]: gen-l10n
/// still emits the framework's Material and Cupertino delegates, which the
/// `material_ui` and `cupertino_ui` widgets don't look up.
///
/// Flutter has no Luxembourgish strings, so `lb` gets the German ones.
const List<LocalizationsDelegate<dynamic>> appLocalizationsDelegates = [
  AppLocalizations.delegate,
  ...GlobalMaterialLocalizations.delegates,
  _GermanForLuxembourgish<CupertinoLocalizations>(
    GlobalCupertinoLocalizations.delegate,
  ),
  _GermanForLuxembourgish<MaterialLocalizations>(
    GlobalMaterialLocalizations.delegate,
  ),
  _GermanForLuxembourgish<WidgetsLocalizations>(
    GlobalWidgetsLocalizations.delegate,
  ),
];

/// Loads the German localizations of [_delegate] for Luxembourgish.
///
/// The type argument is spelled out at each use, since inference from the
/// list's element type would make it `dynamic` and [Localizations] finds a
/// delegate by that type.
class _GermanForLuxembourgish<T> extends LocalizationsDelegate<T> {
  const _GermanForLuxembourgish(this._delegate);

  final LocalizationsDelegate<T> _delegate;

  @override
  bool isSupported(Locale locale) => locale.languageCode == 'lb';

  @override
  Future<T> load(Locale locale) => _delegate.load(const Locale('de'));

  @override
  bool shouldReload(_GermanForLuxembourgish<T> old) => false;
}
