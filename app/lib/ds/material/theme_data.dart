// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/material/cupertino_scrim_transition.dart';
import 'package:air/ds/material/text_theme.dart';

ThemeData darkTheme = themeData(.dark);
ThemeData lightTheme = themeData(.light);

ThemeData themeData(Brightness brightness) {
  final palette = switch (brightness) {
    .dark => darkSemanticPalette,
    .light => lightSemanticPalette,
  };

  final base = ThemeData(
    colorScheme: ColorScheme(
      brightness: brightness,
      primary: palette.text.primary,
      onPrimary: palette.backgroundBase.primary,
      secondary: palette.text.secondary,
      onSecondary: palette.backgroundBase.primary,
      surface: palette.backgroundBase.primary,
      onSurface: palette.text.primary,
      error: palette.function.danger,
      onError: palette.text.primary,
    ),
    appBarTheme: AppBarTheme(
      backgroundColor: palette.backgroundBase.primary,
      elevation: 0,
      iconTheme: IconThemeData(color: palette.text.primary),
      centerTitle: true,
      systemOverlayStyle: brightness == .light
          ? SystemUiOverlayStyle.dark
          : SystemUiOverlayStyle.light,
    ),
    scaffoldBackgroundColor: palette.backgroundBase.primary,
    textTheme: customTextScheme,
    splashColor: Colors.transparent,
    highlightColor: Colors.transparent,
    hoverColor: Colors.transparent,
    textSelectionTheme: TextSelectionThemeData(
      cursorColor: palette.function.link,
    ),
    pageTransitionsTheme: PageTransitionsTheme(
      // We want a scrim for iOS and macOS to visually separate the new page
      // from the old one during the transition
      builders: {
        ...const PageTransitionsTheme().builders,
        // Disabling snapshotting allows loading of content during of
        // transition, which is exactly what we want for most of our screens
        // because the content is almost never available before the transition.
        TargetPlatform.android: const PredictiveBackPageTransitionsBuilder(
          allowSnapshotting: false,
        ),
        TargetPlatform.iOS: const CupertinoScrimPageTransitionsBuilder(),
        TargetPlatform.macOS: const CupertinoScrimPageTransitionsBuilder(),
      },
    ),
  );

  final textTheme = withBundledEmojiFont(base.textTheme);

  return base.copyWith(
    textTheme: textTheme,
    primaryTextTheme: withBundledEmojiFont(base.primaryTextTheme),
    appBarTheme: base.appBarTheme.copyWith(
      titleTextStyle: textTheme.bodyLarge?.copyWith(
        color: palette.text.primary,
      ),
    ),
  );
}
