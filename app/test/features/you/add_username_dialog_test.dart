// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:io';

import 'package:air/core/core.dart';
import 'package:air/ds/components/button/button.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/you/add_username_dialog.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:air/l10n/app_localizations.dart';
import 'package:air/l10n/l10n.dart';
import 'package:mocktail/mocktail.dart';

import '../../helpers.dart';
import '../../mocks.dart';

void main() {
  group('AddUsernameDialogTest', () {
    final loc = lookupAppLocalizations(const Locale('en'));

    late MockUserCubit userCubit;

    setUp(() {
      userCubit = MockUserCubit();
      when(() => userCubit.state).thenReturn(MockUiUser(id: 1));
    });

    Widget buildSubject({bool inProgress = false}) =>
        BlocProvider<UserCubit>.value(
          value: userCubit,
          child: Builder(
            builder: (context) {
              return MaterialApp(
                debugShowCheckedModeBanner: false,
                theme: testThemeData(MediaQuery.platformBrightnessOf(context)),
                localizationsDelegates: appLocalizationsDelegates,
                home: AddUsernameDialog(inProgress: inProgress),
              );
            },
          ),
        );

    testWidgets('asks for a first username', (tester) async {
      await tester.pumpWidget(buildSubject());

      expect(find.text(loc.usernameScreen_inputHint_first), findsOneWidget);
      expect(find.text(loc.usernameScreen_inputHint_another), findsNothing);
    });

    testWidgets('asks for another username', (tester) async {
      when(() => userCubit.state).thenReturn(
        MockUiUser(id: 1, usernames: const [UiUsername(plaintext: 'ellie')]),
      );

      await tester.pumpWidget(buildSubject());

      expect(find.text(loc.usernameScreen_inputHint_another), findsOneWidget);
      expect(find.text(loc.usernameScreen_inputHint_first), findsNothing);
    });

    testWidgets('renders correctly', (tester) async {
      await tester.pumpWidget(buildSubject());

      final buttonFinder = find.byType(Button);
      expect(buttonFinder, findsNWidgets(2));

      final Size size1 = tester.getSize(buttonFinder.first);
      final Size size2 = tester.getSize(buttonFinder.last);
      expect(size1, size2);

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/add_username_dialog.png'),
      );
    });

    testWidgets('renders correctly (adding)', (tester) async {
      await tester.pumpWidget(buildSubject(inProgress: true));

      final buttonFinder = find.byType(Button);
      expect(buttonFinder, findsNWidgets(2));

      final Size size1 = tester.getSize(buttonFinder.first);
      final Size size2 = tester.getSize(buttonFinder.last);
      // FIXME: Windows is off by one pixel
      expect(size1, size2, skip: Platform.isWindows);

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/add_username_dialog_adding.png'),
      );
    });
  });
}
