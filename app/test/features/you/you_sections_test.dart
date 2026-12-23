// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:bloc_test/bloc_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';
import 'package:air/core/core.dart';
import 'package:air/core/frb_generated.dart';
import 'package:air/ds/components/button_icon/button_icon.dart';
import 'package:air/ds/components/menu/menu.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/features/navigation/navigation_state.dart';
import 'package:air/features/you/invitation_codes_cubit.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/features/you/remove_username_dialog.dart';
import 'package:air/features/you/you_fields.dart';
import 'package:air/features/you/you_screen.dart';
import 'package:air/features/user/users_cubit.dart';

import '../../helpers.dart';
import '../../mocks.dart';
import 'invitation_codes_modal_test.dart';

class _MockRustLibApi extends Mock implements RustLibApi {}

void main() {
  group('YouSection', () {
    late MockUserCubit userCubit;
    late MockUsersCubit usersCubit;
    late MockUserSettingsCubit userSettingsCubit;
    late MockInvitationCodesCubit invitationCodesCubit;

    setUp(() async {
      userCubit = MockUserCubit();
      usersCubit = MockUsersCubit();
      userSettingsCubit = MockUserSettingsCubit();
      invitationCodesCubit = MockInvitationCodesCubit();

      when(() => usersCubit.state).thenReturn(
        MockUsersState(
          profiles: [UiUserProfile(userId: 1.userId(), displayName: "ellie")],
        ),
      );
      when(() => userCubit.state).thenReturn(MockUiUser(id: 1, usernames: []));
      when(() => userSettingsCubit.state).thenReturn(const UserSettings());
      when(() => invitationCodesCubit.state).thenReturn(
        InvitationCodesState(
          codes: [
            code('ABCD-EFGH-IJKL'),
            token(1),
            code('MNOP-QRST-UVWX', copied: true),
            token(2),
          ],
        ),
      );
    });

    Widget buildSubject(YouSection section) => MultiBlocProvider(
      providers: [
        BlocProvider<AppLocaleCubit>(create: (_) => AppLocaleCubit()),
        BlocProvider<UserCubit>.value(value: userCubit),
        BlocProvider<UsersCubit>.value(value: usersCubit),
        BlocProvider<UserSettingsCubit>.value(value: userSettingsCubit),
        BlocProvider<InvitationCodesCubit>.value(value: invitationCodesCubit),
      ],
      child: Builder(
        builder: (context) {
          return MaterialApp(
            debugShowCheckedModeBanner: false,
            theme: testThemeData(MediaQuery.platformBrightnessOf(context)),
            localizationsDelegates: appLocalizationsDelegates,
            builder: (context, child) => RootScaffold(child: child!),
            home: YouSectionView(section: section),
          );
        },
      ),
    );

    Future<void> pumpSection(WidgetTester tester, YouSection section) async {
      await tester.pumpWidget(buildSubject(section));
    }

    group('profile', () {
      testWidgets('renders correctly (no usernames)', (tester) async {
        await pumpSection(tester, YouSection.profile);

        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/you_profile_no_usernames.png'),
        );
      });

      testWidgets('renders correctly (some usernames)', (tester) async {
        when(() => userCubit.state).thenReturn(
          MockUiUser(
            id: 1,
            usernames: [
              const UiUsername(plaintext: "ellie"),
              const UiUsername(plaintext: "firefly"),
            ],
          ),
        );

        await pumpSection(tester, YouSection.profile);

        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/you_profile_some_usernames.png'),
        );
      });

      testWidgets('renders correctly (all usernames)', (tester) async {
        when(() => userCubit.state).thenReturn(
          MockUiUser(
            id: 1,
            usernames: [
              const UiUsername(plaintext: "ellie"),
              const UiUsername(plaintext: "firefly"),
              const UiUsername(plaintext: "kiddo"),
              const UiUsername(plaintext: "ells"),
              const UiUsername(plaintext: "wolf"),
            ],
          ),
        );

        await pumpSection(tester, YouSection.profile);

        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/you_profile_all_usernames.png'),
        );
      });

      Finder inUsernameRow(String username, Finder finder) => find.descendant(
        of: find.ancestor(
          of: find.text(username),
          matching: find.byType(FieldContainer),
        ),
        matching: finder,
      );

      testWidgets('Copy link copies the link of its username', (tester) async {
        clearSnackBarStandalone();
        when(() => userCubit.state).thenReturn(
          MockUiUser(
            id: 1,
            usernames: [
              const UiUsername(plaintext: "ellie"),
              const UiUsername(plaintext: "firefly"),
            ],
          ),
        );
        final api = _MockRustLibApi();
        when(
          () => api.crateApiContactLinkContactLink(
            username: const UiUsername(plaintext: "firefly"),
          ),
        ).thenReturn("https://air.ms/u/#firefly");
        RustLib.initMock(api: api);
        addTearDown(RustLib.dispose);

        String? copied;
        tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          SystemChannels.platform,
          (call) async {
            if (call.method == 'Clipboard.setData') {
              copied = (call.arguments as Map)['text'] as String;
            }
            return null;
          },
        );
        addTearDown(
          () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
            SystemChannels.platform,
            null,
          ),
        );

        await pumpSection(tester, YouSection.profile);
        await tester.tap(inUsernameRow("firefly", find.text("Copy link")));
        await tester.pumpAndSettle();

        expect(copied, "https://air.ms/u/#firefly");
        expect(find.text("Copied to clipboard"), findsOneWidget);

        clearSnackBarStandalone();
        await tester.pumpAndSettle();
      });

      testWidgets('the remove button asks before removing its username', (
        tester,
      ) async {
        when(() => userCubit.state).thenReturn(
          MockUiUser(
            id: 1,
            usernames: [
              const UiUsername(plaintext: "ellie"),
              const UiUsername(plaintext: "firefly"),
            ],
          ),
        );

        await pumpSection(tester, YouSection.profile);
        await tester.tap(inUsernameRow("firefly", find.byType(ButtonIcon)));
        await tester.pumpAndSettle();

        final dialog = tester.widget<RemoveUsernameDialog>(
          find.byType(RemoveUsernameDialog),
        );
        expect(dialog.username, const UiUsername(plaintext: "firefly"));
        verifyNever(
          () =>
              userCubit.removeUsername(const UiUsername(plaintext: "firefly")),
        );
      });

      testWidgets('a username of the maximum length fits its row', (
        tester,
      ) async {
        final longest = "a" * 63;
        when(() => userCubit.state).thenReturn(
          MockUiUser(id: 1, usernames: [UiUsername(plaintext: longest)]),
        );

        await pumpSection(tester, YouSection.profile);

        expect(tester.takeException(), isNull);
        expect(inUsernameRow(longest, find.text("Copy link")), findsOneWidget);
      });
    });

    group('account', () {
      testWidgets('renders invite codes and account deletion', (tester) async {
        await pumpSection(tester, YouSection.account);

        expect(find.text('Invite codes'), findsOneWidget);
        expect(find.text('Delete Air account'), findsOneWidget);
      });
    });

    group('preferences', () {
      testWidgets('renders correctly', (tester) async {
        await pumpSection(tester, YouSection.preferences);

        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/you_preferences.png'),
        );
      });

      testWidgets('the theme menu submits the choice', (tester) async {
        when(() => userSettingsCubit.setThemeMode(value: AppThemeMode.dark))
            .thenAnswer((_) async {});

        await pumpSection(tester, YouSection.preferences);
        await tester.tap(find.text('Theme'));
        await tester.pumpAndSettle();

        // The menu opens under the current value at the end of the row.
        final row = tester.getRect(
          find.ancestor(
            of: find.text('Theme'),
            matching: find.byType(FieldContainer),
          ),
        );
        final menu = tester.getRect(find.byType(Menu));
        expect(menu.right, moreOrLessEquals(row.right));
        expect(menu.top, greaterThanOrEqualTo(row.bottom));

        await tester.tap(find.text('Dark'));
        await tester.pumpAndSettle();

        verify(() => userSettingsCubit.setThemeMode(value: AppThemeMode.dark))
            .called(1);
      });

      testWidgets('read receipts toggle debounces into one submit', (
        tester,
      ) async {
        when(
          () => userSettingsCubit.setReadReceipts(value: any(named: 'value')),
        ).thenAnswer((_) async {});

        await pumpSection(tester, YouSection.preferences);

        // Three quick taps: the switch follows each tap right away, but nothing
        // is submitted while the taps keep coming.
        final toggle = find.text('Read receipts');
        await tester.tap(toggle);
        await tester.pump(const Duration(milliseconds: 100));
        await tester.tap(toggle);
        await tester.pump(const Duration(milliseconds: 100));
        await tester.tap(toggle);
        verifyNever(
          () => userSettingsCubit.setReadReceipts(value: any(named: 'value')),
        );

        // The quiet period elapses: exactly one submit, with the final position
        // (on -> off -> on -> off).
        await tester.pump(const Duration(milliseconds: 500));
        verify(() => userSettingsCubit.setReadReceipts(value: false)).called(1);
        verifyNever(() => userSettingsCubit.setReadReceipts(value: true));
      });

      testWidgets('the expired contact requests toggle submits the choice', (
        tester,
      ) async {
        when(
          () => userSettingsCubit.setDeleteExpiredContactRequests(
            value: any(named: 'value'),
          ),
        ).thenAnswer((_) async {});

        await pumpSection(tester, YouSection.preferences);
        await tester.tap(find.text('Delete expired contact requests'));
        await tester.pump(const Duration(milliseconds: 500));

        verify(
          () => userSettingsCubit.setDeleteExpiredContactRequests(value: true),
        ).called(1);
        verifyNever(
          () => userSettingsCubit.setReadReceipts(value: any(named: 'value')),
        );
      });

      testWidgets('the link previews toggle submits the choice', (
        tester,
      ) async {
        when(
          () => userSettingsCubit.setGenerateLinkPreviews(
            value: any(named: 'value'),
          ),
        ).thenAnswer((_) async {});

        await pumpSection(tester, YouSection.preferences);
        await tester.tap(find.text('Generate link previews'));
        await tester.pump(const Duration(milliseconds: 500));

        verify(() => userSettingsCubit.setGenerateLinkPreviews(value: false))
            .called(1);
      });

      testWidgets('pending toggle is submitted when the screen closes', (
        tester,
      ) async {
        when(
          () => userSettingsCubit.setReadReceipts(value: any(named: 'value')),
        ).thenAnswer((_) async {});

        await pumpSection(tester, YouSection.preferences);
        await tester.tap(find.text('Read receipts'));

        // The screen goes away before the debounce delay elapses. The pending
        // submit is flushed, not dropped.
        await tester.pumpWidget(const SizedBox());
        verify(() => userSettingsCubit.setReadReceipts(value: false)).called(1);
      });

      testWidgets('a submit failing after the screen closed is not an error', (
        tester,
      ) async {
        when(
          () => userSettingsCubit.setReadReceipts(value: any(named: 'value')),
        ).thenAnswer(
          (_) => Future<void>.delayed(
            const Duration(milliseconds: 100),
            () => throw Exception('failed to set read receipts'),
          ),
        );

        await pumpSection(tester, YouSection.preferences);
        await tester.tap(find.text('Read receipts'));

        // Closing the screen flushes the pending submit, so the failure arrives
        // after the switch state is gone. There is nothing left to revert, and
        // trying to revert it anyway would throw.
        await tester.pumpWidget(const SizedBox());
        verify(() => userSettingsCubit.setReadReceipts(value: false)).called(1);

        await tester.pump(const Duration(milliseconds: 200));
        expect(tester.takeException(), isNull);
      });

      testWidgets('a settings state update does not feed back into a submit', (
        tester,
      ) async {
        // A sibling device turns read receipts off after the first build.
        whenListen(
          userSettingsCubit,
          Stream.fromIterable([const UserSettings(readReceipts: false)]),
          initialState: const UserSettings(),
        );

        await pumpSection(tester, YouSection.preferences);
        // Deliver the update and wait out the debounce window: the switch
        // converges onto the new state without submitting anything.
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 600));
        verifyNever(
          () => userSettingsCubit.setReadReceipts(value: any(named: 'value')),
        );
      });

      testWidgets('a settings update does not replace a pending user choice', (
        tester,
      ) async {
        when(
          () => userSettingsCubit.setReadReceipts(value: any(named: 'value')),
        ).thenAnswer((_) async {});
        final settings = StreamController<UserSettings>();
        addTearDown(settings.close);
        whenListen(
          userSettingsCubit,
          settings.stream,
          initialState: const UserSettings(),
        );

        await pumpSection(tester, YouSection.preferences);

        // The user turns the setting off and then back on. Before the debounce
        // delay elapses, a sibling update moves the displayed switch to off.
        final toggle = find.text('Read receipts');
        await tester.tap(toggle);
        await tester.pump(const Duration(milliseconds: 100));
        await tester.tap(toggle);
        settings.add(const UserSettings(readReceipts: false));
        await tester.pump();

        // The pending submit still carries the user's final choice from the
        // second tap, rather than the later programmatic switch value.
        await tester.pump(const Duration(milliseconds: 500));
        verify(() => userSettingsCubit.setReadReceipts(value: true)).called(1);
        verifyNever(() => userSettingsCubit.setReadReceipts(value: false));
      });
    });
  });
}
