// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:typed_data';

import 'package:bloc_test/bloc_test.dart';
import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';
import 'package:air/ds/components/button_icon/button_icon.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/contact_request_card/contact_request_card.dart';
import 'package:air/features/chat/chat_details_cubit.dart';
import 'package:air/features/chat/chat_screen.dart';
import 'package:air/core/core.dart';
import 'package:air/features/chat/share_target_publisher.dart';
import 'package:air/core/lib.dart' show U8Array32;
import 'package:air/l10n/l10n.dart';
import 'package:air/features/message_list/message_list_cubit.dart';
import 'package:air/features/message_list/message_list_view.dart';
import 'package:air/features/navigation/navigation_cubit.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/features/user/users_cubit.dart';

import '../chat_list/chat_list_content_test.dart';
import '../../helpers.dart';
import '../message_list/message_list_test.dart';
import '../../mocks.dart';

final _chat = chats[2]; // Group chat, isConfirmed = true

final members = [1.userId(), 2.userId(), 3.userId()];

final _navState = NavigationState.home(
  home: HomeNavigationState(chatId: _chat.id),
);

/// One message per [id], spaced far enough apart that each row stands on its
/// own rather than joining its neighbor's group.
UiChatMessage _msg(
  int id,
  String text, {
  UiUserId? sender,
  int editsLeft = 0,
}) => UiChatMessage(
  id: id.messageId(),
  chatId: _chat.id,
  timestamp: DateTime.parse('2023-01-01T00:00:00.000Z')
      .add(Duration(minutes: id * 6)),
  message: UiMessage_Content(
    UiContentMessage(
      sender: sender ?? 2.userId(),
      sent: true,
      edited: false,
      content: UiMimiContent(
        plainBody: text,
        topicId: Uint8List(0),
        content: simpleMessage(text),
        attachments: [],
      ),
      editsLeft: editsLeft,
    ),
  ),
  status: UiMessageStatus.sent,
  reactions: [],
  mentions: [],
);

UiChatDetails _chatWithUnread(int unreadMessages) => UiChatDetails(
  id: _chat.id,
  status: _chat.status,
  chatType: _chat.chatType,
  lastUsed: _chat.lastUsed,
  unreadMessages: unreadMessages,
  lastMessage: _chat.lastMessage,
  draft: _chat.draft,
  isApq: _chat.isApq,
  isSelfChat: _chat.isSelfChat,
  mutedUntil: _chat.mutedUntil,
  pendingCommitFailed: false,
  resyncFailed: false,
  unreadMentions: 0,
);

UiChatDetails _chatWithDraft(UiMessageDraft draft) => UiChatDetails(
  id: _chat.id,
  status: _chat.status,
  chatType: _chat.chatType,
  lastUsed: _chat.lastUsed,
  unreadMessages: _chat.unreadMessages,
  unreadMentions: _chat.unreadMentions,
  lastMessage: _chat.lastMessage,
  draft: draft,
  isApq: _chat.isApq,
  isSelfChat: _chat.isSelfChat,
  mutedUntil: _chat.mutedUntil,
  pendingCommitFailed: false,
  resyncFailed: false,
);

/// System message [id] of the chat [chatId], spaced like [_msg].
UiChatMessage _systemMsg(int id, ChatId chatId, UiSystemMessage message) =>
    UiChatMessage(
      id: id.messageId(),
      chatId: chatId,
      timestamp: DateTime.parse('2023-01-01T00:00:00.000Z')
          .add(Duration(minutes: id * 6)),
      message: UiMessage_Display(UiEventMessage.system(message)),
      status: UiMessageStatus.sent,
      reactions: [],
      mentions: [],
    );

/// The chat of a contact request whose sender retracted it before the user
/// could accept.
final _unavailableRequest = UiChatDetails(
  id: 9.chatId(),
  status: const UiChatStatus.inactive(UiInactiveChat(pastMembers: [])),
  chatType: UiChatType_PendingConnection(userProfiles[1]),
  lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
  unreadMessages: 0,
  isApq: false,
  isSelfChat: false,
  pendingCommitFailed: false,
  resyncFailed: false,
  unreadMentions: 0,
);

/// The chat of an open contact request from Bob.
final _receivedRequest = UiChatDetails(
  id: 10.chatId(),
  status: const UiChatStatus.active(),
  chatType: UiChatType_PendingConnection(userProfiles[1]),
  lastUsed: DateTime.parse('2023-01-01T00:00:00.000Z'),
  unreadMessages: 0,
  isApq: false,
  isSelfChat: false,
  pendingCommitFailed: false,
  resyncFailed: false,
  unreadMentions: 0,
);

void main() {
  setUpAll(() {
    registerFallbackValue(0.messageId());
    registerFallbackValue(0.userId());
    registerFallbackValue(0.chatId());
  });

  group('ChatScreenView', () {
    late MockNavigationCubit navigationCubit;
    late MockUserCubit userCubit;
    late MockUsersCubit contactsCubit;
    late MockChatDetailsCubit chatDetailsCubit;
    late MockMessageListCubit messageListCubit;
    late MockUserSettingsCubit userSettingsCubit;

    setUp(() async {
      navigationCubit = MockNavigationCubit();
      userCubit = MockUserCubit();
      contactsCubit = MockUsersCubit();
      chatDetailsCubit = MockChatDetailsCubit();
      messageListCubit = MockMessageListCubit();
      userSettingsCubit = MockUserSettingsCubit();

      when(() => userCubit.state).thenReturn(MockUiUser(id: 1));
      when(() => contactsCubit.state)
          .thenReturn(MockUsersState(profiles: userProfiles));
      when(() => chatDetailsCubit.state)
          .thenReturn(ChatDetailsState(chat: _chat, members: members));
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
      when(() => chatDetailsCubit.updateLinkPreviews(any()))
          .thenAnswer((_) async {});
      when(() => userSettingsCubit.state).thenReturn(const UserSettings());
      when(() => navigationCubit.state).thenReturn(_navState);
    });

    Widget buildSubject() => MultiBlocProvider(
      providers: [
        BlocProvider<NavigationCubit>.value(value: navigationCubit),
        BlocProvider<UserCubit>.value(value: userCubit),
        BlocProvider<UsersCubit>.value(value: contactsCubit),
        BlocProvider<ChatDetailsCubit>.value(value: chatDetailsCubit),
        BlocProvider<MessageListCubit>.value(value: messageListCubit),
        BlocProvider<UserSettingsCubit>.value(value: userSettingsCubit),
        RepositoryProvider<ShareTargetPublisher>.value(
          value: MockShareTargetPublisher(),
        ),
      ],
      child: Builder(
        builder: (context) {
          return MaterialApp(
            debugShowCheckedModeBanner: false,
            theme: testThemeData(MediaQuery.platformBrightnessOf(context)),
            localizationsDelegates: appLocalizationsDelegates,
            home: Scaffold(
              body: ChatScreenView(
                createMessageCubit: createMockMessageCubit,
                textEditingController: TextEditingController(),
              ),
            ),
          );
        },
      ),
    );

    testWidgets('renders correctly when empty', (tester) async {
      when(() => navigationCubit.state)
          .thenReturn(const NavigationState.home());
      messageListCubit.setState(const []);

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/chat_screen_empty.png'),
      );
    });

    group('composer states', () {
      // State 1: Empty composer — plus button on the left, no right button.
      testWidgets('empty', (tester) async {
        messageListCubit.setState([
          _msg(1, 'Composer is empty. No text has been entered yet.'),
          _msg(2, 'Only the plus button is visible on the left.'),
        ]);

        await tester.pumpWidget(buildSubject());
        await tester.pump();

        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/composer_empty.png'),
        );
      });

      // State 2: Empty composer, scrolled back — plus on the left,
      // scroll-to-bottom chevron on the right.
      testWidgets('empty scrolled back', (tester) async {
        messageListCubit.setState([
          // Reversed list: index 0 = bottom (newest).
          for (int i = 1; i <= 4; i++) _msg(i, 'Old message $i'),
          _msg(5, 'Composer is empty and the user has scrolled up.'),
          _msg(6, 'A scroll-to-bottom button appears on the right.'),
          // Long message near the top — after scrolling it lands
          // right at the composer and gets partially clipped.
          _msg(
            7,
            'This is a long message that should be partially '
            'hidden behind the composer to show that the user '
            'has scrolled back in the conversation history.',
          ),
          for (int i = 8; i <= 12; i++) _msg(i, 'Old message $i'),
        ], hasNewer: true);

        await tester.pumpWidget(buildSubject());
        await tester.pump();
        // Scroll so the explanatory messages are visible and the long
        // message at the bottom is partially hidden by the composer.
        await tester.drag(find.byType(CustomScrollView), const Offset(0, 640));
        await tester.pump(kDoubleTapTimeout);

        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/composer_empty_scrolled_back.png'),
        );
      });

      // State 3: Unsent text — plus on the left, send arrow on the right.
      testWidgets('unsent', (tester) async {
        messageListCubit.setState([
          _msg(1, 'The user has typed a message but not sent it.'),
          _msg(2, 'A send button appears on the right.'),
        ]);

        await tester.pumpWidget(buildSubject());
        await tester.pump();
        // Enter text and flush the 1-second draft debounce timer.
        await tester.enterText(
          find.byType(TextField),
          'This message has not been sent yet',
        );
        await tester.pump(const Duration(seconds: 1));

        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/composer_unsent.png'),
        );
      });

      // State 4: Unsent text, scrolled back — plus on the left,
      // scroll-to-bottom chevron on the right (not send).
      testWidgets('unsent scrolled back', (tester) async {
        messageListCubit.setState([
          for (int i = 1; i <= 4; i++) _msg(i, 'Old message $i'),
          _msg(5, 'The user typed a message and scrolled up.'),
          _msg(6, 'Scroll-to-bottom takes priority over send.'),
          _msg(
            7,
            'This is a long message that should be partially '
            'hidden behind the composer to show that the user '
            'has scrolled back in the conversation history.',
          ),
          for (int i = 8; i <= 12; i++) _msg(i, 'Old message $i'),
        ], hasNewer: true);

        await tester.pumpWidget(buildSubject());
        await tester.pump();
        // Scroll so the explanatory messages are visible and the long
        // message at the bottom fades out through the gradient.
        await tester.drag(find.byType(CustomScrollView), const Offset(0, 640));
        await tester.pump();
        // Enter text and flush the 1-second draft debounce timer.
        await tester.enterText(find.byType(TextField), 'Unsent message');
        await tester.pump(const Duration(seconds: 1));
        // Extra pump so the fade resizes after the composer height change.
        await tester.pump();

        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/composer_unsent_scrolled_back.png'),
        );
      });

      void stageEdit() {
        when(() => chatDetailsCubit.state).thenReturn(
          ChatDetailsState(
            chat: _chatWithDraft(
              UiMessageDraft(
                message: 'Corrected message text',
                previewText: 'Corrected message text',
                editingId: 1.messageId(),
                updatedAt: DateTime.parse('2023-01-01T00:00:00.000Z'),
                isCommitted: true,
              ),
            ),
            members: members,
          ),
        );
      }

      // State 5: Editing — cancel (X) on the left, confirm (check) on the
      // right. The plus button is replaced by the cancel button.
      testWidgets('editing', (tester) async {
        stageEdit();
        messageListCubit.setState([
          _msg(1, 'The user is editing one of their own messages.'),
          _msg(2, 'Cancel on the left, confirm on the right. No plus button.'),
        ]);

        await tester.pumpWidget(buildSubject());
        await tester.pump();
        // Enter text and flush the 1-second draft debounce timer.
        await tester.enterText(
          find.byType(TextField),
          'Corrected message text',
        );
        await tester.pump(const Duration(seconds: 1));

        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/composer_editing.png'),
        );
      });

      group('edit limits', () {
        for (final (editsLeft, hint) in [
          (3, '3 edits left'),
          (2, '2 edits left'),
          (1, 'Last edit'),
        ]) {
          testWidgets('banner shows $hint', (tester) async {
            stageEdit();
            messageListCubit.setState([
              _msg(1, 'Original', sender: 1.userId(), editsLeft: editsLeft),
            ]);

            await tester.pumpWidget(buildSubject());
            await tester.pump();

            expect(
              find.textContaining('Edit message · $hint', findRichText: true),
              findsOneWidget,
            );
          });
        }

        testWidgets('banner leaves out the count while many edits are left', (
          tester,
        ) async {
          stageEdit();
          messageListCubit.setState([
            _msg(1, 'Original', sender: 1.userId(), editsLeft: 4),
          ]);

          await tester.pumpWidget(buildSubject());
          await tester.pump();

          expect(
            find.textContaining('Edit message', findRichText: true),
            findsOneWidget,
          );
          expect(find.textContaining(' · ', findRichText: true), findsNothing);
        });
      });

      // State 6: Quote (reply) — plus on the left, send arrow on the right.
      // A reply bubble is shown inside the input field.
      testWidgets('quote', (tester) async {
        final replyContent = textContent(
          'This is the original message being replied to.',
        );
        when(() => chatDetailsCubit.state).thenReturn(
          ChatDetailsState(
            chat: _chatWithDraft(
              UiMessageDraft(
                message: 'Replying to the message above',
                previewText: 'Replying to the message above',
                inReplyTo: (
                  UiMimiId(field0: U8Array32(Uint8List(32))),
                  UiInReplyToMessage.resolved(
                    messageId: 1.messageId(),
                    sender: 2.userId(),
                    mimiContent: replyContent,
                    mentions: const [],
                  ),
                ),
                updatedAt: DateTime.parse('2023-01-01T00:00:00.000Z'),
                isCommitted: true,
              ),
            ),
            members: members,
          ),
        );
        messageListCubit.setState([
          _msg(1, 'The user is replying to another message.'),
          _msg(2, 'A reply bubble appears inside the input field.'),
        ]);

        await tester.pumpWidget(buildSubject());
        await tester.pump();
        // Enter text and flush the 1-second draft debounce timer.
        await tester.enterText(
          find.byType(TextField),
          'Replying to the message above',
        );
        await tester.pump(const Duration(seconds: 1));

        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/composer_quote.png'),
        );
      });

      // State 7: Emoji autocomplete -- the suggestion overlay sits above the
      // caret, anchored inside the viewport.
      testWidgets('emoji autocomplete', (tester) async {
        messageListCubit.setState([
          _msg(1, 'The user typed a colon shortcode.'),
          _msg(2, 'Emoji suggestions open above the composer.'),
        ]);

        await tester.pumpWidget(buildSubject());
        await tester.pump();
        await tester.enterText(find.byType(TextField), ':smi');
        // Flush the draft debounce, then let the overlay animate in.
        await tester.pump(const Duration(seconds: 1));
        await tester.pumpAndSettle();

        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/composer_emoji_autocomplete.png'),
        );
      });
    });

    group('scroll-back button', () {
      Finder buttonWith(AppIconType icon) =>
          find.byWidgetPredicate((w) => w is ButtonIcon && w.icon == icon);

      /// The unread dot, found by the shape and fill it is the only wearer of.
      final dot = find.byWidgetPredicate((w) {
        if (w is! Container) return false;
        final decoration = w.decoration;
        return decoration is BoxDecoration &&
            decoration.shape == .circle &&
            decoration.color ==
                lightSemanticPalette.function.neutral.toggleBlack;
      });

      /// Opens the chat with [unread] messages below the read watermark, on a
      /// phone-sized viewport, and lets the jump to the first unread settle.
      Future<void> openWithUnread(WidgetTester tester, int unread) async {
        tester.view.physicalSize = const Size(1170, 2532);
        tester.view.devicePixelRatio = 3.0;
        addTearDown(() {
          tester.view.resetPhysicalSize();
          tester.view.resetDevicePixelRatio();
        });
        when(() => chatDetailsCubit.state).thenReturn(
          ChatDetailsState(chat: _chatWithUnread(unread), members: members),
        );
        messageListCubit.setState(
          messages,
          firstUnreadIndex: messages.length - unread,
        );

        await tester.pumpWidget(buildSubject());
        await tester.pumpAndSettle();
      }

      testWidgets('hides once the initial unread jump settles on the newest '
          'message', (tester) async {
        // Four unread messages overshoot the viewport just enough that the
        // jump parks the list above the bottom, with the newest message still
        // in view and therefore already marked as read.
        await openWithUnread(tester, 4);

        verify(
          () => chatDetailsCubit.markAsRead(
            untilMessageId: messages.last.id,
            untilTimestamp: any(named: 'untilTimestamp'),
          ),
        ).called(greaterThanOrEqualTo(1));
        expect(buttonWith(AppIconType.chevronDown), findsNothing);
      });

      testWidgets('stays up while unread messages sit below the fold', (
        tester,
      ) async {
        await openWithUnread(tester, 6);

        verifyNever(
          () => chatDetailsCubit.markAsRead(
            untilMessageId: messages.last.id,
            untilTimestamp: any(named: 'untilTimestamp'),
          ),
        );
        expect(buttonWith(AppIconType.chevronDown), findsOneWidget);
      });

      testWidgets('drops its dot when the chat is marked as read', (
        tester,
      ) async {
        final details = StreamController<ChatDetailsState>();
        addTearDown(details.close);
        whenListen(
          chatDetailsCubit,
          details.stream,
          initialState: ChatDetailsState(
            chat: _chatWithUnread(3),
            members: members,
          ),
        );
        // hasNewer keeps the button up so only the dot is under test.
        messageListCubit.setState(messages, hasNewer: true);

        await tester.pumpWidget(buildSubject());
        await tester.pumpAndSettle();

        expect(buttonWith(AppIconType.chevronDown), findsOneWidget);
        expect(dot, findsOneWidget);

        details.add(
          ChatDetailsState(chat: _chatWithUnread(0), members: members),
        );
        await tester.pumpAndSettle();

        expect(buttonWith(AppIconType.chevronDown), findsOneWidget);
        expect(dot, findsNothing);
      });
    });

    testWidgets('keeps the message list when a draft is stored', (
      tester,
    ) async {
      final details = StreamController<ChatDetailsState>();
      addTearDown(details.close);
      whenListen(
        chatDetailsCubit,
        details.stream,
        initialState: ChatDetailsState(chat: _chat, members: members),
      );
      messageListCubit.setState(messages);

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();
      final list = tester.widget(find.byType(MessageListView));

      details.add(
        ChatDetailsState(
          chat: _chatWithDraft(
            UiMessageDraft(
              message: 'Typing',
              previewText: 'Typing',
              updatedAt: DateTime.parse('2023-01-01T00:00:00.000Z'),
              isCommitted: false,
            ),
          ),
          members: List.of(members),
        ),
      );
      await tester.pumpAndSettle();

      expect(
        identical(tester.widget(find.byType(MessageListView)), list),
        isTrue,
      );
    });

    group('sent request', () {
      final sentRequest = chats[1]; // Handle connection, not yet answered

      setUp(() {
        when(() => navigationCubit.state).thenReturn(
          NavigationState.home(
            home: HomeNavigationState(chatId: sentRequest.id),
          ),
        );
        when(() => chatDetailsCubit.state)
            .thenReturn(ChatDetailsState(chat: sentRequest, members: const []));
        when(() => userCubit.retractContactRequest(any()))
            .thenAnswer((_) async {});
        messageListCubit.setState([
          _systemMsg(
            1,
            sentRequest.id,
            const UiSystemMessage.newHandleConnectionChat(
              UiUsername(plaintext: 'eve_03'),
            ),
          ),
        ]);
      });

      testWidgets('retracts the request from its card once confirmed', (
        tester,
      ) async {
        await tester.pumpWidget(buildSubject());
        await tester.pump();

        final retract = find.descendant(
          of: find.byType(ContactRequestCard),
          matching: find.text('Retract request'),
        );
        expect(retract, findsOneWidget);
        await tester.tap(retract);
        await tester.pumpAndSettle();
        expect(find.text('Retract contact request?'), findsOneWidget);
        await tester.tap(find.text('Retract'));
        await tester.pumpAndSettle();

        verify(() => userCubit.retractContactRequest(sentRequest.id)).called(1);
        verify(() => navigationCubit.closeChat()).called(1);
      });

      testWidgets('keeps the chat open when the retraction fails', (
        tester,
      ) async {
        when(() => userCubit.retractContactRequest(any()))
            .thenAnswer((_) async => throw Exception('offline'));
        await tester.pumpWidget(buildSubject());
        await tester.pump();

        await tester.tap(find.text('Retract request'));
        await tester.pumpAndSettle();
        await tester.tap(find.text('Retract'));
        await tester.pumpAndSettle();

        verify(() => userCubit.retractContactRequest(sentRequest.id)).called(1);
        verifyNever(() => navigationCubit.closeChat());
      });

      testWidgets('keeps the request when the dialog is cancelled', (
        tester,
      ) async {
        await tester.pumpWidget(buildSubject());
        await tester.pump();

        await tester.tap(find.text('Retract request'));
        await tester.pumpAndSettle();
        await tester.tap(find.text('Cancel'));
        await tester.pumpAndSettle();

        verifyNever(() => userCubit.retractContactRequest(any()));
        verifyNever(() => navigationCubit.closeChat());
      });
    });

    group('received request', () {
      final receivedRequest = _receivedRequest;

      setUp(() {
        when(() => navigationCubit.state).thenReturn(
          NavigationState.home(
            home: HomeNavigationState(chatId: receivedRequest.id),
          ),
        );
        when(() => chatDetailsCubit.state).thenReturn(
          ChatDetailsState(chat: receivedRequest, members: const []),
        );
        when(() => userCubit.declineContactRequest(any()))
            .thenAnswer((_) async {});
        when(() => userCubit.blockContact(any())).thenAnswer((_) async {});
        messageListCubit.setState([
          _systemMsg(
            1,
            receivedRequest.id,
            UiSystemMessage.receivedHandleConnectionRequest(
              sender: userProfiles[1].userId,
              username: const UiUsername(plaintext: 'eve_03'),
            ),
          ),
        ]);
      });

      Finder onCard(String text) => find.descendant(
        of: find.byType(ContactRequestCard),
        matching: find.text(text),
      );

      testWidgets('declines the request from its card without asking', (
        tester,
      ) async {
        await tester.pumpWidget(buildSubject());
        await tester.pump();

        expect(onCard('Later'), findsNothing);
        await tester.tap(onCard('Decline'));
        await tester.pumpAndSettle();

        verify(() => userCubit.declineContactRequest(receivedRequest.id))
            .called(1);
        verify(() => navigationCubit.closeChat()).called(1);
      });

      testWidgets('keeps the chat open when declining fails', (tester) async {
        when(() => userCubit.declineContactRequest(any()))
            .thenAnswer((_) async => throw Exception('database'));
        await tester.pumpWidget(buildSubject());
        await tester.pump();

        await tester.tap(onCard('Decline'));
        await tester.pumpAndSettle();

        verify(() => userCubit.declineContactRequest(receivedRequest.id))
            .called(1);
        verifyNever(() => navigationCubit.closeChat());
      });

      testWidgets('blocks the sender once confirmed', (tester) async {
        await tester.pumpWidget(buildSubject());
        await tester.pump();

        await tester.tap(onCard('Block'));
        await tester.pumpAndSettle();
        expect(find.text('Block Bob?'), findsOneWidget);
        // The dialog's confirm button sits above the card's button.
        await tester.tap(find.text('Block').last);
        await tester.pumpAndSettle();

        verify(() => userCubit.blockContact(userProfiles[1].userId)).called(1);
        verifyNever(() => userCubit.declineContactRequest(any()));
        verify(() => navigationCubit.closeChat()).called(1);
      });

      testWidgets('keeps the request when blocking is cancelled', (
        tester,
      ) async {
        await tester.pumpWidget(buildSubject());
        await tester.pump();

        await tester.tap(onCard('Block'));
        await tester.pumpAndSettle();
        await tester.tap(find.text('Cancel'));
        await tester.pumpAndSettle();

        verifyNever(() => userCubit.blockContact(any()));
        verifyNever(() => navigationCubit.closeChat());
      });
    });

    group('closed request', () {
      final closedRequest = _unavailableRequest;

      setUp(() {
        when(() => navigationCubit.state).thenReturn(
          NavigationState.home(
            home: HomeNavigationState(chatId: closedRequest.id),
          ),
        );
        when(
          () => chatDetailsCubit.state,
        ).thenReturn(ChatDetailsState(chat: closedRequest, members: const []));
        when(() => userCubit.deleteChat(any())).thenAnswer((_) async {});
        messageListCubit.setState([
          _systemMsg(
            1,
            closedRequest.id,
            UiSystemMessage.receivedHandleConnectionRequest(
              sender: userProfiles[1].userId,
              username: const UiUsername(plaintext: 'eve_03'),
            ),
          ),
          _systemMsg(
            2,
            closedRequest.id,
            const UiSystemMessage.connectionRequestUnavailable(),
          ),
        ]);
      });

      testWidgets('offers no answer', (tester) async {
        await tester.pumpWidget(buildSubject());
        await tester.pump();

        expect(find.byType(ContactRequestCard), findsNothing);
        expect(find.text('Accept'), findsNothing);
      });

      testWidgets('deletes the chat once confirmed', (tester) async {
        await tester.pumpWidget(buildSubject());
        await tester.pump();

        await tester.tap(find.text('Delete'));
        await tester.pumpAndSettle();
        expect(find.text('Delete chat?'), findsOneWidget);
        expect(
          find.text(
            'This contact request will be deleted from your chats list.',
          ),
          findsOneWidget,
        );
        // The dialog's confirm button sits above the footer's button.
        await tester.tap(find.text('Delete').last);
        await tester.pumpAndSettle();

        verify(() => navigationCubit.closeChat()).called(1);
        verify(() => userCubit.deleteChat(closedRequest.id)).called(1);
      });

      testWidgets('keeps the chat when the dialog is cancelled', (
        tester,
      ) async {
        await tester.pumpWidget(buildSubject());
        await tester.pump();

        await tester.tap(find.text('Delete'));
        await tester.pumpAndSettle();
        await tester.tap(find.text('Cancel'));
        await tester.pumpAndSettle();

        verifyNever(() => userCubit.deleteChat(any()));
        verifyNever(() => navigationCubit.closeChat());
      });
    });

    testWidgets('renders correctly', (tester) async {
      messageListCubit.setState(messages);

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/chat_screen.png'),
      );
    });

    testWidgets('renders correctly (dark mode)', (tester) async {
      tester.platformDispatcher.platformBrightnessTestValue = .dark;
      addTearDown(() {
        tester.platformDispatcher.clearPlatformBrightnessTestValue();
      });

      messageListCubit.setState(messages);

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/chat_screen_dark.png'),
      );
    });

    group('header of a 1:1 chat', () {
      final contactChat = chats[0];
      final contactId = userProfiles[1].userId;

      setUp(() {
        when(() => chatDetailsCubit.state).thenReturn(
          ChatDetailsState(chat: contactChat, members: [1.userId(), contactId]),
        );
        when(() => navigationCubit.state).thenReturn(
          NavigationState.home(
            home: HomeNavigationState(chatId: contactChat.id),
          ),
        );
        messageListCubit.setState(const []);
      });

      testWidgets('renders correctly (verified contact)', (tester) async {
        when(() => contactsCubit.state).thenReturn(
          MockUsersState(profiles: userProfiles, verified: {contactId}),
        );

        await tester.pumpWidget(buildSubject());
        await tester.pump();

        expect(find.text('Verified'), findsOneWidget);
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/chat_screen_verified_contact.png'),
        );
      });

      testWidgets('leaves out an unverified contact', (tester) async {
        await tester.pumpWidget(buildSubject());
        await tester.pump();

        expect(find.text('Verified'), findsNothing);
        expect(find.text('Unverified'), findsNothing);
      });
    });
  });
}
