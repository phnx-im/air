// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/features/user/user_settings_cubit.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:provider/provider.dart';

/// Applies the theme picked in the [UserSettingsCubit] to the child.
///
/// Both the material theme and the semantic palette follow the platform
/// brightness of the media query, so that is the one value to override.
class ThemeOverride extends StatelessWidget {
  const ThemeOverride({required this.child, super.key});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    final themeMode = context.select(
      (UserSettingsCubit cubit) => cubit.state.themeMode,
    );
    final mediaQuery = MediaQuery.of(context);
    final Brightness brightness = switch (themeMode) {
      .system => mediaQuery.platformBrightness,
      .light => .light,
      .dark => .dark,
    };
    final Brightness iconBrightness = brightness == .dark ? .light : .dark;

    // The tree has the same shape in every mode. Otherwise, switching the mode
    // would drop the state of the whole app.
    return AnnotatedRegion<SystemUiOverlayStyle>(
      // The system bars are transparent and their icons follow the system
      // theme, which would make them unreadable on the opposite theme.
      value: SystemUiOverlayStyle(
        statusBarBrightness: brightness,
        statusBarIconBrightness: iconBrightness,
        systemNavigationBarIconBrightness: iconBrightness,
      ),
      child: MediaQuery(
        data: mediaQuery.copyWith(platformBrightness: brightness),
        child: child,
      ),
    );
  }
}
