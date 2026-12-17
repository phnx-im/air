// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:typed_data';

import 'package:air/features/chat/chats_repository.dart';
import 'package:air/features/chat_list/add_contact_dialog.dart';
import 'package:air/features/chat_list/chat_list_content.dart';
import 'package:air/core/api/markdown.dart';
import 'package:air/core/core.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/chat_list/chat_list_timestamp.dart';
import 'package:air/l10n/localizations_delegates.dart';
import 'package:air/features/navigation/navigation_cubit.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/features/user/users_cubit.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';
import 'package:system_date_time_format/system_date_time_format.dart';

import '../../helpers.dart';
import '../../mocks.dart';

final userProfiles = [
  UiUserProfile(userId: 1.userId(), displayName: 'Alice'),
  UiUserProfile(userId: 2.userId(), displayName: 'Bob'),
  UiUserProfile(userId: 3.userId(), displayName: 'Eve'),
  UiUserProfile(userId: 4.userId(), displayName: 'Charlie'),
];

final chats = [
  // A contact
  UiChatDetails(
    id: 1.chatId(),
    status: const UiChatStatus.active(),
    isApq: false,
    isSelfChat: false,
    chatType: UiChatType_Connection(userProfiles[1]),
    unreadMessages: 10,
    unreadMentions: 0,
    lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
    lastMessage: UiChatMessage(
      id: 1.messageId(),
      chatId: 1.chatId(),
      timestamp: DateTime.parse('2023-01-01T00:00:00.000Z'),
      message: UiMessage_Content(
        UiContentMessage(
          sender: 2.userId(),
          sent: true,
          edited: false,
          content: textContent('Hello Alice'),
        ),
      ),
      status: UiMessageStatus.sent,
      reactions: [
        UiReaction(emoji: '❤️', users: [1.userId(), 3.userId()]),
        UiReaction(emoji: '🫪', users: [5.userId()]),
      ],
      mentions: [],
    ),
    mutedUntil: null,
    pendingCommitFailed: false,
    resyncFailed: false,
  ),
  // Connection request
  UiChatDetails(
    id: 2.chatId(),
    status: const UiChatStatus.active(),
    isApq: false,
    isSelfChat: false,
    chatType: const UiChatType_HandleConnection(
      UiUsername(plaintext: 'eve_03'),
    ),
    unreadMessages: 0,
    unreadMentions: 0,
    lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
    lastMessage: UiChatMessage(
      id: 2.messageId(),
      chatId: 2.chatId(),
      timestamp: DateTime.parse('2023-01-01T00:00:00.000Z'),
      message: UiMessage_Content(
        UiContentMessage(
          sender: 3.userId(),
          sent: true,
          edited: true,
          content: textContent(
            'Hello Alice. This is a long message that should not be truncated but properly split into multiple lines.',
          ),
        ),
      ),
      status: UiMessageStatus.sent,
      reactions: [
        UiReaction(emoji: '❤️', users: [1.userId(), 2.userId()]),
      ],
      mentions: [],
    ),
    mutedUntil: null,
    pendingCommitFailed: false,
    resyncFailed: false,
  ),
  // Group chat
  UiChatDetails(
    id: 3.chatId(),
    status: const UiChatStatus.active(),
    isApq: false,
    isSelfChat: false,
    chatType: const UiChatType_Group(
      UiChatAttributes(title: 'Group', picture: null),
    ),
    unreadMessages: 0,
    unreadMentions: 0,
    lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
    lastMessage: UiChatMessage(
      id: 3.messageId(),
      chatId: 3.chatId(),
      timestamp: DateTime.parse('2023-01-01T00:00:00.000Z'),
      message: UiMessage_Content(
        UiContentMessage(
          sender: 4.userId(),
          sent: true,
          edited: false,
          content: textContent('Hello All'),
        ),
      ),
      status: UiMessageStatus.sent,
      reactions: [],
      mentions: [],
    ),
    mutedUntil: null,
    pendingCommitFailed: false,
    resyncFailed: false,
  ),
  // Group chat with a draft
  UiChatDetails(
    id: 4.chatId(),
    status: const UiChatStatus.active(),
    isApq: false,
    isSelfChat: false,
    chatType: const UiChatType_Group(
      UiChatAttributes(title: 'Group', picture: null),
    ),
    unreadMessages: 0,
    unreadMentions: 0,
    lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
    lastMessage: UiChatMessage(
      id: 3.messageId(),
      chatId: 3.chatId(),
      timestamp: DateTime.parse('2023-01-01T00:00:00.000Z'),
      message: UiMessage_Content(
        UiContentMessage(
          sender: 4.userId(),
          sent: true,
          edited: false,
          content: textContent('Hello All'),
        ),
      ),
      status: UiMessageStatus.sent,
      reactions: [],
      mentions: [],
    ),
    draft: UiMessageDraft(
      message: 'Some draft message',
      previewText: 'Some draft message',
      editingId: null,
      updatedAt: DateTime.now(),
      isCommitted: true,
    ),
    mutedUntil: null,
    pendingCommitFailed: false,
    resyncFailed: false,
  ),
  // A blocked contact
  UiChatDetails(
    id: 5.chatId(),
    status: const UiChatStatus.blocked(),
    isApq: false,
    isSelfChat: false,
    chatType: UiChatType_Connection(userProfiles[3]),
    unreadMessages: 0,
    unreadMentions: 0,
    lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
    lastMessage: null,
    mutedUntil: null,
    pendingCommitFailed: false,
    resyncFailed: false,
  ),
  // A muted contact, with our own reaction to the last message
  UiChatDetails(
    id: 6.chatId(),
    status: const UiChatStatus.active(),
    isApq: false,
    isSelfChat: false,
    chatType: UiChatType_Connection(userProfiles[2]),
    unreadMessages: 3,
    unreadMentions: 0,
    lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
    lastMessage: UiChatMessage(
      id: 6.messageId(),
      chatId: 6.chatId(),
      timestamp: DateTime.parse('2023-01-01T00:00:00.000Z'),
      message: UiMessage_Content(
        UiContentMessage(
          sender: 3.userId(),
          sent: true,
          edited: false,
          content: textContent("Don't forget: I muted this chat!"),
        ),
      ),
      status: UiMessageStatus.sent,
      reactions: [],
      mentions: [],
    ),
    mutedUntil: const UiChatMuted.forever(),
    lastReaction: UiLastReaction(reactor: 1.userId(), emoji: "⏰️"),
    pendingCommitFailed: false,
    resyncFailed: false,
  ),
  // Chat where I sent a picture
  UiChatDetails(
    id: 7.chatId(),
    status: const UiChatStatus.active(),
    isApq: false,
    isSelfChat: false,
    chatType: const UiChatType_Group(
      UiChatAttributes(title: 'Photographs', picture: null),
    ),
    unreadMessages: 1,
    lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
    lastMessage: UiChatMessage(
      id: 7.messageId(),
      chatId: 7.chatId(),
      timestamp: DateTime.parse('2023-01-01T00:00:00.000Z'),
      message: UiMessage_Content(
        UiContentMessage(
          sender: 3.userId(),
          sent: false,
          edited: false,
          content: UiMimiContent(
            topicId: Uint8List(0),
            attachments: [
              UiAttachment(
                attachmentId: 1.attachmentId(),
                filename: "image.webp",
                contentType: "image/webp",
                size: 1024,
              ),
            ],
            preview: const [PreviewPart.text('🖼️')],
          ),
        ),
      ),
      status: UiMessageStatus.sent,
      reactions: [],
      mentions: [],
    ),
    pendingCommitFailed: false,
    resyncFailed: false,
    unreadMentions: 0,
  ),
  // Chat where someone sent a file
  UiChatDetails(
    id: 8.chatId(),
    status: const UiChatStatus.active(),
    isApq: false,
    isSelfChat: false,
    chatType: const UiChatType_Group(
      UiChatAttributes(title: 'Archive Enthusiasts', picture: null),
    ),
    unreadMessages: 0,
    lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
    lastMessage: UiChatMessage(
      id: 8.messageId(),
      chatId: 8.chatId(),
      timestamp: DateTime.parse('2023-01-01T00:00:00.000Z'),
      message: UiMessage_Content(
        UiContentMessage(
          sender: 1.userId(),
          sent: false,
          edited: false,
          content: UiMimiContent(
            topicId: Uint8List(0),
            attachments: [
              UiAttachment(
                attachmentId: 2.attachmentId(),
                filename: "file.pdf",
                contentType: "application/pdf",
                size: 128,
              ),
            ],
            preview: const [PreviewPart.text('📎')],
          ),
        ),
      ),
      status: UiMessageStatus.sent,
      reactions: [],
      mentions: [],
    ),
    pendingCommitFailed: false,
    resyncFailed: false,
    unreadMentions: 0,
  ),
  // A muted group, with a reaction from someone to our own message
  UiChatDetails(
    id: 9.chatId(),
    status: const UiChatStatus.active(),
    isApq: false,
    isSelfChat: false,
    chatType: const UiChatType_Group(
      UiChatAttributes(title: 'Fun with Friends', picture: null),
    ),
    unreadMessages: 0,
    lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
    lastMessage: UiChatMessage(
      id: 10.messageId(),
      chatId: 10.chatId(),
      timestamp: DateTime.parse('2023-01-01T00:00:00.000Z'),
      message: UiMessage_Content(
        UiContentMessage(
          sender: 2.userId(),
          sent: true,
          edited: false,
          content: textContent("Heya!"),
        ),
      ),
      status: UiMessageStatus.sent,
      reactions: [],
      mentions: [],
    ),
    mutedUntil: const UiChatMuted.forever(),
    lastReaction: UiLastReaction(reactor: 3.userId(), emoji: "👋"),
    pendingCommitFailed: false,
    resyncFailed: false,
    unreadMentions: 0,
  ),
];

final chatIds = chats.map((chat) => chat.id).toList();

/// A message whose markdown [body] has no markup, which makes the body its own
/// preview.
UiMimiContent textContent(String body) => UiMimiContent(
  plainBody: body,
  preview: [PreviewPart.text(body)],
  topicId: Uint8List(0),
  content: simpleMessage(body),
  attachments: [],
);

MessageContent simpleMessage(String msg) {
  return MessageContent(
    elements: [
      RangedBlockElement(
        start: 0,
        end: msg.length,
        element: BlockElement_Paragraph([
          RangedInlineElement(
            start: 0,
            end: msg.length,
            element: InlineElement_Text(msg),
          ),
        ]),
      ),
    ],
  );
}

void main() {
  group('ChatListContent', () {
    late MockNavigationCubit navigationCubit;
    late MockUserCubit userCubit;
    late MockUsersCubit usersCubit;
    late MockUserSettingsCubit userSettingsCubit;

    setUp(() async {
      navigationCubit = MockNavigationCubit();
      userCubit = MockUserCubit();
      usersCubit = MockUsersCubit();
      userSettingsCubit = MockUserSettingsCubit();

      when(() => navigationCubit.state)
          .thenReturn(const NavigationState.home());
      when(() => userCubit.state).thenReturn(MockUiUser(id: 1));
      when(() => usersCubit.state)
          .thenReturn(MockUsersState(profiles: userProfiles));
      when(() => userSettingsCubit.state)
          .thenReturn(const UserSettings(experimentalFeatures: false));
    });

    Widget buildSubject({
      List<UiChatDetails> chats = const [],
      FakeChatsRepository? repository,
      bool shareMode = false,
    }) {
      final routerConfig = homeRouterConfig(
        Scaffold(body: ChatListContent(shareMode: shareMode)),
      );
      return RepositoryProvider<ChatsRepository>.value(
        value: repository ?? FakeChatsRepository(chats),
        child: MultiBlocProvider(
          providers: [
            BlocProvider<NavigationCubit>.value(value: navigationCubit),
            BlocProvider<UserCubit>.value(value: userCubit),
            BlocProvider<UsersCubit>.value(value: usersCubit),
            BlocProvider<UserSettingsCubit>.value(value: userSettingsCubit),
          ],
          child: SDTFScope(
            child: Builder(
              builder: (context) {
                return MaterialApp.router(
                  debugShowCheckedModeBanner: false,
                  theme: testThemeData(
                    MediaQuery.platformBrightnessOf(context),
                  ),
                  localizationsDelegates: appLocalizationsDelegates,
                  routerConfig: routerConfig,
                );
              },
            ),
          ),
        ),
      );
    }

    testWidgets('renders correctly when there are no chats', (tester) async {
      await tester.pumpWidget(buildSubject(chats: []));

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/chat_list_content_empty.png'),
      );
    });

    testWidgets('an empty list offers to add a contact', (tester) async {
      await tester.pumpWidget(buildSubject(chats: []));

      await tester.tap(find.text('Add contact'));
      await tester.pumpAndSettle();

      expect(find.byType(AddContactDialog), findsOneWidget);
    });

    testWidgets('an empty list leaves inviting to the compose menu', (
      tester,
    ) async {
      await tester.pumpWidget(buildSubject(chats: []));

      expect(find.text('Invite to Air'), findsNothing);
    });

    testWidgets('an empty list of share destinations offers no actions', (
      tester,
    ) async {
      await tester.pumpWidget(buildSubject(chats: [], shareMode: true));

      expect(find.text('Add contact'), findsNothing);
      expect(find.text('Invite to Air'), findsNothing);
    });

    testWidgets('renders correctly', (tester) async {
      when(() => navigationCubit.state).thenReturn(
        NavigationState.home(
          home: HomeNavigationState(chatOpen: true, chatId: chats[1].id),
        ),
      );

      final testChats = List.generate(
        20,
        (index) => chats[index % chats.length],
      );
      await tester.pumpWidget(buildSubject(chats: testChats));

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/chat_list_content.png'),
      );
    });

    for (final (brightness, suffix) in [
      (Brightness.light, ''),
      (Brightness.dark, ' (dark mode)'),
    ]) {
      testWidgets('renders mention badge correctly$suffix', (tester) async {
        tester.platformDispatcher.platformBrightnessTestValue = brightness;
        addTearDown(tester.platformDispatcher.clearPlatformBrightnessTestValue);

        // An unmuted chat with unread mentions
        final mentionChat = UiChatDetails(
          id: 7.chatId(),
          status: const UiChatStatus.active(),
          isApq: false,
          isSelfChat: false,
          chatType: UiChatType_Connection(userProfiles[1]),
          unreadMessages: 5,
          unreadMentions: 2,
          lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
          lastMessage: chats[0].lastMessage,
          mutedUntil: null,
          pendingCommitFailed: false,
          resyncFailed: false,
        );
        // A muted chat with unread mentions
        final mutedMentionChat = UiChatDetails(
          id: 8.chatId(),
          status: const UiChatStatus.active(),
          isApq: false,
          isSelfChat: false,
          chatType: UiChatType_Connection(userProfiles[2]),
          unreadMessages: 3,
          unreadMentions: 1,
          lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
          lastMessage: chats[5].lastMessage,
          mutedUntil: const UiChatMuted.forever(),
          pendingCommitFailed: false,
          resyncFailed: false,
        );

        await tester.pumpWidget(
          buildSubject(chats: [mentionChat, mutedMentionChat, chats[0]]),
        );

        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile(
            brightness == .dark
                ? 'goldens/chat_list_content_mentions_dark_mode.png'
                : 'goldens/chat_list_content_mentions.png',
          ),
        );
      });
    }

    group('update reminder', () {
      final expiresAt = DateTime.utc(2026, 8, 1, 12);
      final reminderTitle = find.text('Tap to update Air');

      setUp(() {
        when(() => userCubit.state).thenReturn(
          MockUiUser(id: 1, versionStatus: VersionStatus.expiresAt(expiresAt)),
        );
        when(
          () => userSettingsCubit.setDismissedVersionExpiry(
            value: any(named: 'value'),
          ),
        ).thenAnswer((_) async {});
      });

      testWidgets('is hidden when the version is supported', (tester) async {
        when(() => userCubit.state).thenReturn(MockUiUser(id: 1));

        await tester.pumpWidget(buildSubject(chats: chats));

        expect(reminderTitle, findsNothing);
      });

      testWidgets('is shown when the version expires and dismisses', (
        tester,
      ) async {
        await tester.pumpWidget(buildSubject(chats: chats));

        expect(reminderTitle, findsOneWidget);

        await tester.tap(
          find.byWidgetPredicate(
            (widget) => widget is AppIcon && widget.type == AppIconType.x,
          ),
        );
        await tester.pump();

        verify(
          () => userSettingsCubit.setDismissedVersionExpiry(value: expiresAt),
        ).called(1);
      });

      testWidgets('is hidden when dismissed for the announced expiry', (
        tester,
      ) async {
        when(() => userSettingsCubit.state).thenReturn(
          UserSettings(
            experimentalFeatures: false,
            dismissedVersionExpiry: expiresAt,
          ),
        );

        await tester.pumpWidget(buildSubject(chats: chats));

        expect(reminderTitle, findsNothing);
      });

      testWidgets('is shown when dismissed for an earlier expiry', (
        tester,
      ) async {
        when(() => userSettingsCubit.state).thenReturn(
          UserSettings(
            experimentalFeatures: false,
            dismissedVersionExpiry: expiresAt.subtract(const Duration(days: 7)),
          ),
        );

        await tester.pumpWidget(buildSubject(chats: chats));

        expect(reminderTitle, findsOneWidget);
      });

      testWidgets('is hidden in share mode', (tester) async {
        await tester.pumpWidget(buildSubject(chats: chats, shareMode: true));

        expect(reminderTitle, findsNothing);
      });

      testWidgets('says click on desktop', (tester) async {
        await tester.pumpWidget(buildSubject(chats: chats));

        expect(find.text('Click to update Air'), findsOneWidget);
        expect(reminderTitle, findsNothing);
      }, variant: desktopPlatform);
    });

    // The draft chat, whose preview is the draft whatever navigation does.
    final draftChat = chats[3];

    Future<void> pumpDraftChat(
      WidgetTester tester, {
      required HomeNavigationState home,
    }) async {
      when(() => navigationCubit.state)
          .thenReturn(NavigationState.home(home: home));

      await tester.pumpWidget(buildSubject(chats: [draftChat]));
    }

    testWidgets('shows no time for a chat without messages', (tester) async {
      final emptyChat = UiChatDetails(
        id: 9.chatId(),
        status: const UiChatStatus.active(),
        isApq: false,
        isSelfChat: false,
        chatType: UiChatType_Connection(userProfiles[3]),
        unreadMessages: 0,
        mutedUntil: null,
        pendingCommitFailed: false,
        resyncFailed: false,
        unreadMentions: 0,
      );

      await tester.pumpWidget(buildSubject(chats: [emptyChat, chats[0]]));

      expect(find.text('Charlie'), findsOneWidget);
      expect(
        find.byType(ChatListTimestamp),
        findsOneWidget,
        reason: 'only the chat with messages has a time',
      );
    });

    testWidgets('shows the draft of a closed chat', (tester) async {
      await pumpDraftChat(
        tester,
        home: HomeNavigationState(chatOpen: false, chatId: draftChat.id),
      );

      expect(find.textContaining('Some draft message'), findsOne);
    });

    testWidgets('keeps the draft of the open chat', (tester) async {
      await pumpDraftChat(
        tester,
        home: HomeNavigationState(chatOpen: true, chatId: draftChat.id),
      );

      expect(find.textContaining('Some draft message'), findsOne);
    });

    Future<void> pumpChat(WidgetTester tester, UiChatDetails chat) async {
      sizeView(tester, const Size(400, 120));
      await tester.pumpWidget(buildSubject(chats: [chat]));
    }

    testWidgets('reports a reaction on the last message', (tester) async {
      await pumpChat(
        tester,
        reactedChat(
          reaction: UiLastReaction(reactor: 2.userId(), emoji: '👍'),
        ),
      );

      expect(find.text('Bob reacted 👍 to "Hello Alice"'), findsOne);
    });

    testWidgets('names the reader as the reactor', (tester) async {
      await pumpChat(
        tester,
        reactedChat(
          reaction: UiLastReaction(reactor: 1.userId(), emoji: '👍'),
        ),
      );

      expect(find.text('You reacted 👍 to "Hello Alice"'), findsOne);
    });

    testWidgets('keeps the draft over a reaction', (tester) async {
      await pumpChat(
        tester,
        reactedChat(
          reaction: UiLastReaction(reactor: 2.userId(), emoji: '👍'),
          draft: UiMessageDraft(
            message: 'Some draft message',
            previewText: 'Some draft message',
            editingId: null,
            updatedAt: DateTime.now(),
            isCommitted: true,
          ),
        ),
      );

      expect(find.textContaining('Some draft message'), findsOne);
      expect(find.textContaining('reacted'), findsNothing);
    });

    testWidgets('names the group chat of a request once it syncs', (
      tester,
    ) async {
      final repository = FakeChatsRepository([requestChat(99.chatId())]);
      sizeView(tester, const Size(400, 120));
      await tester.pumpWidget(buildSubject(repository: repository));
      // Takes the replayed order, so only the group chat can rebuild the row.
      await tester.pumpAndSettle();

      expect(
        find.text(
          'Bob sent you a contact request through a mutual group chat.',
        ),
        findsOne,
      );

      repository.upsert(groupChat(99.chatId(), 'Book Club'));
      await tester.pumpAndSettle();

      expect(
        find.text(
          'Bob sent you a contact request through the group chat Book Club.',
        ),
        findsOne,
      );
    });

    testWidgets('stands in for a picture with an emoji', (tester) async {
      await pumpChat(tester, attachmentChat(pictureAttachment));

      expect(find.text('You: 🖼️'), findsOne);
    });

    testWidgets('stands in for a file with an emoji', (tester) async {
      await pumpChat(tester, attachmentChat(fileAttachment));

      expect(find.text('You: 📎'), findsOne);
    });

    // A chat with a single contact names no sender, so the emoji stands alone.
    testWidgets('stands in for a picture from the contact', (tester) async {
      await pumpChat(
        tester,
        attachmentChat(pictureAttachment, sender: userProfiles[1].userId),
      );

      expect(find.text('🖼️'), findsOne);
    });

    testWidgets('stands in for a file from the contact', (tester) async {
      await pumpChat(
        tester,
        attachmentChat(fileAttachment, sender: userProfiles[1].userId),
      );

      expect(find.text('📎'), findsOne);
    });

    testWidgets('shows a message without its markdown', (tester) async {
      await pumpChat(
        tester,
        contentChat(linkContent, sender: userProfiles[1].userId),
      );

      expect(find.text("I've written up an introduction to MLS"), findsOne);
    });

    testWidgets('runs the lines of a preview together', (tester) async {
      await pumpChat(
        tester,
        contentChat(
          UiMimiContent(
            plainBody: '- one\n- two',
            preview: const [PreviewPart.text('one\ntwo')],
            topicId: Uint8List(0),
            attachments: [],
          ),
          sender: userProfiles[1].userId,
        ),
      );

      expect(find.text('one two'), findsOne);
    });

    testWidgets('names a mention of a member by the local display name', (
      tester,
    ) async {
      await pumpChat(
        tester,
        contentChat(
          UiMimiContent(
            topicId: Uint8List(0),
            attachments: [],
            preview: [
              const PreviewPart.text('Hi '),
              PreviewPart.mention(userId: 3.userId(), hint: '@Mallory'),
              const PreviewPart.text(' and '),
              PreviewPart.mention(userId: 9.userId(), hint: '@Carol'),
            ],
          ),
          sender: userProfiles[1].userId,
          mentions: [3.userId()],
        ),
      );

      expect(find.text('Hi @Eve and @Carol'), findsOne);
    });

    testWidgets('shows a draft without its markdown', (tester) async {
      await pumpChat(
        tester,
        contentChat(
          linkContent,
          sender: userProfiles[1].userId,
          draft: UiMessageDraft(
            message: '**Bold**\nplans',
            previewText: 'Bold\nplans',
            updatedAt: DateTime.parse('2023-01-01T00:00:00.000Z'),
            isCommitted: true,
          ),
        ),
      );

      expect(find.text('Draft: Bold plans'), findsOne);
    });
  });
}

final linkContent = UiMimiContent(
  plainBody:
      "I've written up an [introduction to MLS](https://ratchet.ing/mls-intro)",
  preview: const [PreviewPart.text("I've written up an introduction to MLS")],
  topicId: Uint8List(0),
  attachments: [],
);

final pictureAttachment = UiAttachment(
  attachmentId: 1.attachmentId(),
  filename: 'image.png',
  contentType: 'image/png',
  size: 1024,
  imageMetadata: const UiImageMetadata(
    blurhash: 'LEHLk~WB2yk8pyo0adR*.7kCMdnj',
    width: 100,
    height: 50,
  ),
);

final fileAttachment = UiAttachment(
  attachmentId: 2.attachmentId(),
  filename: 'notes.pdf',
  contentType: 'application/pdf',
  size: 1024,
  imageMetadata: null,
);

/// A contact chat whose last message is [attachment], sent by [sender] (the
/// reader by default) with nothing written alongside it.
UiChatDetails attachmentChat(UiAttachment attachment, {UiUserId? sender}) =>
    contentChat(
      UiMimiContent(
        topicId: Uint8List(0),
        attachments: [attachment],
        preview: [PreviewPart.text(attachment.isImage ? '🖼️' : '📎')],
      ),
      sender: sender,
    );

/// A contact chat whose last message has [content], sent by [sender] (the
/// reader by default) and possibly carrying [reaction] and [mentions].
UiChatDetails contentChat(
  UiMimiContent content, {
  UiUserId? sender,
  UiLastReaction? reaction,
  UiMessageDraft? draft,
  List<UiUserId> mentions = const [],
}) => UiChatDetails(
  id: 8.chatId(),
  status: const UiChatStatus.active(),
  isApq: false,
  isSelfChat: false,
  chatType: UiChatType_Connection(userProfiles[1]),
  unreadMessages: 0,
  lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
  lastMessage: UiChatMessage(
    id: 8.messageId(),
    chatId: 8.chatId(),
    timestamp: DateTime.parse('2023-01-01T00:00:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: sender ?? 1.userId(),
        sent: true,
        edited: false,
        content: content,
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [
      if (reaction != null)
        UiReaction(emoji: reaction.emoji, users: [reaction.reactor]),
    ],
    mentions: mentions,
  ),
  lastReaction: reaction,
  draft: draft,
  mutedUntil: null,
  pendingCommitFailed: false,
  resyncFailed: false,
  unreadMentions: 0,
);

/// A contact chat whose last message, "Hello Alice", carries [reaction].
UiChatDetails reactedChat({
  required UiLastReaction reaction,
  UiMessageDraft? draft,
}) => contentChat(textContent('Hello Alice'), reaction: reaction, draft: draft);

/// A group chat titled [title], with no messages.
UiChatDetails groupChat(ChatId id, String title) => UiChatDetails(
  id: id,
  status: const UiChatStatus.active(),
  chatType: UiChatType_Group(UiChatAttributes(title: title, picture: null)),
  lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
  unreadMessages: 0,
  isApq: false,
  isSelfChat: false,
  pendingCommitFailed: false,
  resyncFailed: false,
  unreadMentions: 0,
);

/// The chat of Bob's pending contact request through the group chat
/// [groupChatId].
UiChatDetails requestChat(ChatId groupChatId) => UiChatDetails(
  id: 9.chatId(),
  status: const UiChatStatus.active(),
  isApq: false,
  isSelfChat: false,
  chatType: UiChatType_PendingConnection(userProfiles[1]),
  unreadMessages: 0,
  lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
  lastMessage: UiChatMessage(
    id: 9.messageId(),
    chatId: 9.chatId(),
    timestamp: DateTime.parse('2023-01-01T00:00:00.000Z'),
    message: UiMessage_Display(
      UiEventMessage_System(
        UiSystemMessage.receivedDirectConnectionRequest(
          sender: userProfiles[1].userId,
          groupChat: UiRequestGroupChat.chat(groupChatId),
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  pendingCommitFailed: false,
  resyncFailed: false,
  unreadMentions: 0,
);
