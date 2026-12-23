// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/core/core.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/util/theme_override.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:mocktail/mocktail.dart';

import '../mocks.dart';

void main() {
  group('ThemeOverride', () {
    Future<(Brightness, Brightness)> pumpSubject(
      WidgetTester tester, {
      required Brightness system,
      required AppThemeMode themeMode,
    }) async {
      tester.platformDispatcher.platformBrightnessTestValue = system;
      addTearDown(tester.platformDispatcher.clearPlatformBrightnessTestValue);
      final userSettingsCubit = MockUserSettingsCubit();
      when(() => userSettingsCubit.state)
          .thenReturn(UserSettings(themeMode: themeMode));

      late Brightness mediaQuery;
      late Brightness material;
      await tester.pumpWidget(
        BlocProvider<UserSettingsCubit>.value(
          value: userSettingsCubit,
          child: ThemeOverride(
            child: MaterialApp(
              theme: ThemeData.light(),
              darkTheme: ThemeData.dark(),
              home: Builder(
                builder: (context) {
                  mediaQuery = MediaQuery.platformBrightnessOf(context);
                  material = Theme.of(context).brightness;
                  return const SizedBox.shrink();
                },
              ),
            ),
          ),
        ),
      );
      return (mediaQuery, material);
    }

    for (final system in Brightness.values) {
      for (final (themeMode, expected) in [
        (AppThemeMode.system, system),
        (AppThemeMode.light, Brightness.light),
        (AppThemeMode.dark, Brightness.dark),
      ]) {
        testWidgets('${themeMode.name} on a ${system.name} system', (
          tester,
        ) async {
          expect(
            await pumpSubject(tester, system: system, themeMode: themeMode),
            (expected, expected),
          );
        });
      }
    }
  });
}
