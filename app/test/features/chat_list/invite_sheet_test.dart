// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:air/app.dart';
import 'package:air/core/core.dart';
import 'package:air/core/frb_generated.dart';
import 'package:air/ds/components/dropdown/dropdown.dart';
import 'package:air/features/chat_list/invite_sheet.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/you/add_username_dialog.dart';
import 'package:air/l10n/l10n.dart';
import 'package:bloc_test/bloc_test.dart';
import 'package:flutter/services.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:mocktail/mocktail.dart';

import '../../helpers.dart';
import '../../mocks.dart';

class _MockRustLibApi extends Mock implements RustLibApi {}

const _ellie = UiUsername(plaintext: "ellie");
const _firefly = UiUsername(plaintext: "firefly");

const _shareChannel = MethodChannel('dev.fluttercommunity.plus/share');

void main() {
  group('InviteSheet', () {
    late MockUserCubit userCubit;

    setUp(() {
      userCubit = MockUserCubit();
      when(() => userCubit.state)
          .thenReturn(MockUiUser(id: 1, usernames: [_ellie, _firefly]));

      final api = _MockRustLibApi();
      when(
        () => api.crateApiContactLinkContactLink(
          username: any(named: 'username'),
        ),
      ).thenAnswer((invocation) {
        final username = invocation.namedArguments[#username] as UiUsername;
        return "https://air.ms/u/#${username.plaintext}";
      });
      RustLib.initMock(api: api);
      addTearDown(RustLib.dispose);
    });

    setUpAll(() => registerFallbackValue(_ellie));

    Future<void> openSheet(WidgetTester tester, {Locale? locale}) async {
      await tester.pumpWidget(
        BlocProvider<UserCubit>.value(
          value: userCubit,
          child: Builder(
            builder: (context) => MaterialApp(
              debugShowCheckedModeBanner: false,
              theme: testThemeData(MediaQuery.platformBrightnessOf(context)),
              localizationsDelegates: appLocalizationsDelegates,
              supportedLocales: AppLocalizations.supportedLocales,
              locale: locale,
              scaffoldMessengerKey: scaffoldMessengerKey,
              home: Scaffold(
                body: Builder(
                  builder: (context) => Center(
                    child: TextButton(
                      onPressed: () => showInviteSheet(context),
                      child: const Text("open"),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      );
      await tester.tap(find.text("open"));
      await tester.pumpAndSettle();
    }

    /// Picks [option] from the dropdown that shows [value].
    Future<void> pick(WidgetTester tester, String value, String option) async {
      await tester.tap(find.widgetWithText(Dropdown, value));
      await tester.pumpAndSettle();
      await tester.tap(find.text(option).last);
      await tester.pumpAndSettle();
    }

    String messageText(WidgetTester tester) {
      final message = tester.widget<Text>(
        find.textContaining("https://air.ms/u/#"),
      );
      return message.textSpan!.toPlainText();
    }

    testWidgets('renders correctly', (tester) async {
      await openSheet(tester);

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/invite_sheet.png'),
      );
    });

    testWidgets('starts with the first username in the app language', (
      tester,
    ) async {
      await openSheet(tester, locale: const Locale('de'));

      expect(find.widgetWithText(Dropdown, "ellie"), findsOneWidget);
      expect(find.widgetWithText(Dropdown, "Deutsch"), findsOneWidget);
      expect(
        messageText(tester),
        "Lass uns auf Air chatten: https://air.ms/u/#ellie",
      );
    });

    testWidgets('picking a username links the message to it', (tester) async {
      await openSheet(tester);

      await pick(tester, "ellie", "firefly");

      expect(find.widgetWithText(Dropdown, "firefly"), findsOneWidget);
      expect(
        messageText(tester),
        "Let's chat on Air: https://air.ms/u/#firefly",
      );
    });

    testWidgets('picking a language translates only the message', (
      tester,
    ) async {
      await openSheet(tester);

      await pick(tester, "English", "Español");

      expect(find.widgetWithText(Dropdown, "Español"), findsOneWidget);
      expect(messageText(tester), "Chateemos en Air: https://air.ms/u/#ellie");
      expect(find.text("Display message in"), findsOneWidget);
    });

    testWidgets('a label too long for one line moves its dropdown below it', (
      tester,
    ) async {
      await openSheet(tester, locale: const Locale('hu'));

      final label = tester.getRect(
        find.text("Üzenet megjelenítése a következő nyelven"),
      );
      final dropdown = tester.getRect(find.widgetWithText(Dropdown, "Magyar"));
      expect(dropdown.top, greaterThan(label.bottom));
      expect(dropdown.left, label.left);
    });

    testWidgets('a removed username falls back to the first one', (
      tester,
    ) async {
      final states = StreamController<UiUser>();
      addTearDown(states.close);
      whenListen(
        userCubit,
        states.stream,
        initialState: MockUiUser(id: 1, usernames: [_ellie, _firefly]),
      );
      await openSheet(tester);
      await pick(tester, "ellie", "firefly");

      states.add(MockUiUser(id: 1, usernames: [_ellie]));
      await tester.pumpAndSettle();

      expect(find.widgetWithText(Dropdown, "ellie"), findsOneWidget);
      expect(messageText(tester), "Let's chat on Air: https://air.ms/u/#ellie");
    });

    testWidgets('tapping the message copies it and keeps the sheet open', (
      tester,
    ) async {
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
      await openSheet(tester);

      await tester.tap(find.text("Tap to copy"));
      await tester.pumpAndSettle();

      expect(copied, messageText(tester));
      expect(find.text("Copied to clipboard"), findsOneWidget);
      expect(find.byType(InviteView), findsOneWidget);

      scaffoldMessengerKey.currentState?.removeCurrentSnackBar();
      await tester.pumpAndSettle();
    });

    testWidgets('Share hands the message to the share sheet', (tester) async {
      Map<Object?, Object?>? shared;
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        _shareChannel,
        (call) async {
          if (call.method == 'share') {
            shared = call.arguments as Map<Object?, Object?>;
          }
          return 'dev.fluttercommunity.plus/share/unavailable';
        },
      );
      addTearDown(
        () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          _shareChannel,
          null,
        ),
      );
      await openSheet(tester);

      await tester.tap(find.text("Share"));
      await tester.pumpAndSettle();

      expect(shared?['text'], messageText(tester));
    });

    testWidgets('without a username, offers to add one', (tester) async {
      when(() => userCubit.state).thenReturn(MockUiUser(id: 1));
      await openSheet(tester);

      expect(
        find.text("You need a username to invite someone to Air."),
        findsOneWidget,
      );
      expect(find.byType(Dropdown), findsNothing);
      expect(find.text("Share"), findsNothing);

      await tester.tap(find.text("Add a username"));
      await tester.pumpAndSettle();

      expect(find.byType(AddUsernameDialog), findsOneWidget);
    });

    testWidgets('renders correctly without a username', (tester) async {
      when(() => userCubit.state).thenReturn(MockUiUser(id: 1));
      await openSheet(tester);

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/invite_sheet_no_username.png'),
      );
    });

    testWidgets('fills in once a username is added', (tester) async {
      final states = StreamController<UiUser>();
      addTearDown(states.close);
      whenListen(userCubit, states.stream, initialState: MockUiUser(id: 1));
      await openSheet(tester);
      expect(find.text("Add a username"), findsOneWidget);

      states.add(MockUiUser(id: 1, usernames: [_ellie]));
      await tester.pumpAndSettle();

      expect(messageText(tester), "Let's chat on Air: https://air.ms/u/#ellie");
    });

    testWidgets('on a computer, opens a card without Share', (tester) async {
      await openSheet(tester);

      expect(find.byType(InviteModal), findsOneWidget);
      expect(find.text("Share"), findsNothing);
      expect(find.text("Click to copy"), findsOneWidget);
    }, variant: TargetPlatformVariant.only(TargetPlatform.macOS));

    // Last in the group, since sizeView resets the view to the binding's size
    // rather than the Pixel 8 size the config sets.
    testWidgets('renders correctly on a computer', (tester) async {
      sizeView(tester, desktopViewSize);
      await openSheet(tester);

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/invite_sheet_desktop.png'),
      );
    }, variant: TargetPlatformVariant.only(TargetPlatform.macOS));
  });
}
