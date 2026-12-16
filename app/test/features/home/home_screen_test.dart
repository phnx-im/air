// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:bloc_test/bloc_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';
import 'package:air/features/chat/chat_details_cubit.dart';
import 'package:air/features/chat/chat_screen.dart';
import 'package:air/features/chat/share_target_publisher.dart';
import 'package:air/features/chat/chats_repository.dart' as chats_repository;
import 'package:air/features/chat_list/chat_list_view.dart';
import 'package:air/core/core.dart';
import 'package:air/ds/foundations/breakpoint.dart';
import 'package:air/features/home/home_screen.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/features/message_list/message_list_cubit.dart';
import 'package:air/features/navigation/app_sidebar.dart';
import 'package:air/features/navigation/app_tab_bar.dart';
import 'package:air/features/navigation/navigation_cubit.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/you/you_pane.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/features/user/users_cubit.dart';
import 'package:system_date_time_format/system_date_time_format.dart';

import '../chat/chat_screen_view_test.dart';
import '../chat_list/chat_list_content_test.dart';
import '../../helpers.dart';
import '../message_list/message_list_test.dart';
import '../../mocks.dart';

void main() {
  setUpAll(() {
    registerFallbackValue(0.messageId());
    registerFallbackValue(0.userId());
  });

  group('HomeScreen', () {
    late MockNavigationCubit navigationCubit;
    late MockUserCubit userCubit;
    late MockUsersCubit usersCubit;
    late MockChatDetailsCubit chatDetailsCubit;
    late MockMessageListCubit messageListCubit;
    late MockUserSettingsCubit userSettingsCubit;

    setUp(() async {
      navigationCubit = MockNavigationCubit();
      userCubit = MockUserCubit();
      usersCubit = MockUsersCubit();
      chatDetailsCubit = MockChatDetailsCubit();
      messageListCubit = MockMessageListCubit();
      userSettingsCubit = MockUserSettingsCubit();

      when(() => userCubit.state).thenReturn(MockUiUser(id: 1));
      when(() => usersCubit.state)
          .thenReturn(MockUsersState(profiles: userProfiles));
      when(
        () => chatDetailsCubit.markAsRead(
          untilMessageId: any(named: "untilMessageId"),
          untilTimestamp: any(named: "untilTimestamp"),
        ),
      ).thenAnswer((_) => Future.value());
      when(
        () => chatDetailsCubit.storeDraft(
          draftMessage: any(named: "draftMessage"),
          isCommitted: any(named: "isCommitted"),
        ),
      ).thenAnswer((_) async => Future.value());
      when(() => userSettingsCubit.state).thenReturn(const UserSettings());
    });

    Widget buildSubject({
      required List<UiChatDetails> chats,
      Widget home = const HomeScreenDesktopLayout(
        chatList: ChatListView(),
        chat: ChatScreenView(createMessageCubit: createMockMessageCubit),
      ),
    }) => MultiRepositoryProvider(
      providers: [
        RepositoryProvider<AttachmentsRepository>.value(
          value: MockAttachmentsRepository(),
        ),
        RepositoryProvider<chats_repository.ChatsRepository>.value(
          value: FakeChatsRepository(chats),
        ),
      ],
      child: MultiBlocProvider(
        providers: [
          BlocProvider<NavigationCubit>.value(value: navigationCubit),
          BlocProvider<UserCubit>.value(value: userCubit),
          BlocProvider<UsersCubit>.value(value: usersCubit),
          BlocProvider<ChatDetailsCubit>.value(value: chatDetailsCubit),
          BlocProvider<MessageListCubit>.value(value: messageListCubit),
          BlocProvider<UserSettingsCubit>.value(value: userSettingsCubit),
          RepositoryProvider<ShareTargetPublisher>.value(
            value: MockShareTargetPublisher(),
          ),
        ],
        child: SDTFScope(
          child: Builder(
            builder: (context) {
              return MaterialApp(
                debugShowCheckedModeBanner: false,
                theme: testThemeData(MediaQuery.platformBrightnessOf(context)),
                localizationsDelegates: appLocalizationsDelegates,
                home: home,
              );
            },
          ),
        ),
      ),
    );

    testWidgets('tapping the active tab scrolls the chat list to the top', (
      tester,
    ) async {
      when(() => navigationCubit.state)
          .thenReturn(const NavigationState.home());
      when(() => navigationCubit.switchTab(HomeTab.chats))
          .thenAnswer((_) async {});

      await tester.pumpWidget(
        buildSubject(
          chats: List.generate(30, (index) => chats[index % chats.length]),
          home: const HomeScreen(),
        ),
      );
      await tester.pumpAndSettle();

      final position = tester
          .state<ScrollableState>(
            find.descendant(
              of: find.byType(ChatListView),
              matching: find.byType(Scrollable),
            ),
          )
          .position;

      await tester.drag(find.byType(ChatListView), const Offset(0, -600));
      await tester.pumpAndSettle();
      expect(position.pixels, greaterThan(0));

      await tester.tap(
        find.descendant(
          of: find.byType(AppTabBar),
          matching: find.text('Chats'),
        ),
      );
      await tester.pumpAndSettle();

      expect(position.pixels, 0);
    });

    testWidgets('a quick tab round trip leaves the lists scrollable', (
      tester,
    ) async {
      const chatsState = NavigationState.home();
      const profileState = NavigationState.home(
        home: HomeNavigationState(activeTab: HomeTab.profile),
      );
      final states = StreamController<NavigationState>();
      whenListen(navigationCubit, states.stream, initialState: chatsState);

      await tester.pumpWidget(
        buildSubject(
          chats: List.generate(30, (index) => chats[index % chats.length]),
          home: const HomeScreen(),
        ),
      );
      await tester.pumpAndSettle();

      states.add(profileState);
      await tester.pump(const Duration(milliseconds: 50));
      states.add(chatsState);
      await tester.pump(const Duration(milliseconds: 50));
      expect(find.byType(ChatListView), findsNWidgets(2));

      await tester.drag(
        find.byType(ChatListView).last,
        const Offset(0, -200),
        warnIfMissed: false,
      );
      await tester.pumpAndSettle();
      await states.close();
    });

    testWidgets('desktop layout empty', (tester) async {
      final binding = TestWidgetsFlutterBinding.ensureInitialized();
      binding.platformDispatcher.views.first.physicalSize = const Size(
        3840,
        2160,
      );
      addTearDown(() {
        binding.platformDispatcher.views.first.resetPhysicalSize();
      });

      when(() => navigationCubit.state)
          .thenReturn(const NavigationState.home());
      when(() => chatDetailsCubit.state)
          .thenReturn(ChatDetailsState(chat: chats[2], members: members));
      messageListCubit.setState(const []);

      await tester.pumpWidget(buildSubject(chats: []));

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/home_screen_desktop_empty.png'),
      );
    }, variant: desktopPlatform);

    testWidgets('desktop layout no chat', (tester) async {
      final binding = TestWidgetsFlutterBinding.ensureInitialized();
      binding.platformDispatcher.views.first.physicalSize = const Size(
        3840,
        2160,
      );
      addTearDown(() {
        binding.platformDispatcher.views.first.resetPhysicalSize();
      });

      when(() => navigationCubit.state)
          .thenReturn(const NavigationState.home());
      when(() => chatDetailsCubit.state)
          .thenReturn(ChatDetailsState(chat: chats[2], members: members));
      messageListCubit.setState(messages);

      await tester.pumpWidget(buildSubject(chats: chats));

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/home_screen_desktop_no_chat.png'),
      );
    }, variant: desktopPlatform);

    testWidgets('desktop layout update reminder', (tester) async {
      final binding = TestWidgetsFlutterBinding.ensureInitialized();
      binding.platformDispatcher.views.first.physicalSize = const Size(
        3840,
        2160,
      );
      addTearDown(() {
        binding.platformDispatcher.views.first.resetPhysicalSize();
      });

      when(() => userCubit.state).thenReturn(
        MockUiUser(
          id: 1,
          versionStatus: VersionStatus.expiresAt(DateTime.utc(2026, 8, 1, 12)),
        ),
      );
      when(() => navigationCubit.state)
          .thenReturn(const NavigationState.home());
      when(() => chatDetailsCubit.state)
          .thenReturn(ChatDetailsState(chat: chats[2], members: members));
      messageListCubit.setState(messages);

      await tester.pumpWidget(buildSubject(chats: chats));

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/home_screen_desktop_update_reminder.png'),
      );
    }, variant: desktopPlatform);

    testWidgets('desktop layout selected chat', (tester) async {
      final binding = TestWidgetsFlutterBinding.ensureInitialized();
      binding.platformDispatcher.views.first.physicalSize = const Size(
        3840,
        2160,
      );
      addTearDown(() {
        binding.platformDispatcher.views.first.resetPhysicalSize();
      });

      when(() => navigationCubit.state).thenReturn(
        NavigationState.home(
          home: HomeNavigationState(chatOpen: true, chatId: chats[2].id),
        ),
      );
      when(() => chatDetailsCubit.state)
          .thenReturn(ChatDetailsState(chat: chats[2], members: members));
      messageListCubit.setState(messages);

      await tester.pumpWidget(buildSubject(chats: chats));
      await tester.pump();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/home_screen_desktop.png'),
      );
    }, variant: desktopPlatform);

    testWidgets('desktop layout selected blocked contact', (tester) async {
      final binding = TestWidgetsFlutterBinding.ensureInitialized();
      binding.platformDispatcher.views.first.physicalSize = const Size(
        3840,
        2160,
      );
      addTearDown(() {
        binding.platformDispatcher.views.first.resetPhysicalSize();
      });

      when(() => navigationCubit.state).thenReturn(
        NavigationState.home(
          home: HomeNavigationState(chatOpen: true, chatId: chats[4].id),
        ),
      );
      when(() => chatDetailsCubit.state)
          .thenReturn(ChatDetailsState(chat: chats[4], members: members));
      messageListCubit.setState(messages);

      await tester.pumpWidget(buildSubject(chats: chats));
      await tester.pump();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/home_screen_desktop_blocked.png'),
      );
    }, variant: desktopPlatform);

    testWidgets('desktop layout profile tab', (tester) async {
      final binding = TestWidgetsFlutterBinding.ensureInitialized();
      binding.platformDispatcher.views.first.physicalSize = const Size(
        3840,
        2160,
      );
      addTearDown(() {
        binding.platformDispatcher.views.first.resetPhysicalSize();
      });

      when(() => navigationCubit.state).thenReturn(
        const NavigationState.home(
          home: HomeNavigationState(activeTab: HomeTab.profile),
        ),
      );

      await tester.pumpWidget(buildSubject(chats: chats));
      await tester.pump();

      // The tab takes over both panes: the sections in the list panel and the
      // open one beside it. The rail stays.
      expect(find.byType(YouMenuPane), findsOneWidget);
      expect(find.byType(YouDetailPane), findsOneWidget);
      expect(find.byType(AppSidebar), findsOneWidget);
      expect(find.byType(ChatListView), findsNothing);

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/home_screen_desktop_you.png'),
      );
    }, variant: desktopPlatform);

    // The narrowest width that still gets the desktop layout, and the minimum
    // window width the desktop runners enforce.
    for (final width in [Breakpoint.smallMaxWidth, 768.0]) {
      testWidgets('keeps the chat wide enough to lay out at $width', (
        tester,
      ) async {
        tester.view.physicalSize = Size(width, 800);
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.reset);

        when(() => userSettingsCubit.state)
            .thenReturn(const UserSettings(sidebarWidth: 600));
        when(() => navigationCubit.state).thenReturn(
          NavigationState.home(
            home: HomeNavigationState(chatOpen: true, chatId: chats[2].id),
          ),
        );
        when(() => chatDetailsCubit.state)
            .thenReturn(ChatDetailsState(chat: chats[2], members: members));
        messageListCubit.setState(messages);

        await tester.pumpWidget(buildSubject(chats: chats));
        await tester.pump();

        expect(tester.takeException(), isNull);
        expect(
          tester.getSize(find.byType(ChatScreenView)).width,
          greaterThanOrEqualTo(400),
        );
      }, variant: desktopPlatform);
    }
  });
}
