// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:logging/logging.dart';
import 'package:material_ui/material_ui.dart';

final _log = Logger('EmojiFont');

/// The family the bundled emoji font is registered under.
const bundledEmojiFontFamily = 'Noto Color Emoji';

// Only bundled on Linux, see the `platforms` key in `pubspec.yaml`.
const _fontAssetPath = 'assets/fonts/Noto-COLRv1.ttf';
const _licenseAssetPath = 'assets/fonts/Noto-COLRv1.ttf.license';

var _loaded = false;

/// Registers the bundled color emoji font on Linux only.
///
/// Doing it first in Flutter lets us control what happens before
/// falling back to fontconfig, which often resolves emojis to the first font
/// that provides them (for example, Symbola has black & white emojis).
Future<void> loadBundledEmojiFont() async {
  if (!Platform.isLinux) return;
  try {
    final loader = FontLoader(bundledEmojiFontFamily)
      ..addFont(rootBundle.load(_fontAssetPath));
    await loader.load();
    _loaded = true;
    LicenseRegistry.addLicense(_license);
  } catch (e) {
    _log.warning('Failed to load bundled emoji font: $e');
  }
}

Stream<LicenseEntry> _license() async* {
  final text = await rootBundle.loadString(_licenseAssetPath, cache: false);
  yield LicenseEntryWithLineBreaks(const [bundledEmojiFontFamily], text);
}

/// Makes the bundled emoji font the primary family of [style], for text that
/// is only emojis.
TextStyle emojiOnlyTextStyle(TextStyle style) {
  if (!_loaded) return style;
  return style.copyWith(fontFamily: bundledEmojiFontFamily);
}

/// Appends the bundled emoji font to every style's fallback families.
TextTheme withBundledEmojiFont(TextTheme textTheme) {
  if (!_loaded) return textTheme;
  return textTheme.apply(
    fontFamilyFallback: [
      ...?textTheme.bodyMedium?.fontFamilyFallback,
      bundledEmojiFontFamily,
    ],
  );
}
