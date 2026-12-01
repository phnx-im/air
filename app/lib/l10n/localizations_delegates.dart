// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/l10n/app_localizations.dart';
import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;

/// Localization delegates for the app, including Material and Cupertino.
///
/// Use this instead of [AppLocalizations.localizationsDelegates]: gen-l10n
/// still emits the framework's Material and Cupertino delegates, which the
/// `material_ui` and `cupertino_ui` widgets don't look up.
const List<LocalizationsDelegate<dynamic>> appLocalizationsDelegates = [
  AppLocalizations.delegate,
  ...GlobalMaterialLocalizations.delegates,
];
