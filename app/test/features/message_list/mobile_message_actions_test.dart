// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';
import 'package:flutter/gestures.dart' show kSecondaryButton;
import 'package:flutter/services.dart' show SystemChannels;
import 'package:air/core/api/markdown.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';
import 'package:air/features/chat/chat_details_cubit.dart';
import 'package:air/core/core.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/features/message_list/message_details.dart';
import 'package:air/features/message_list/message_list_view.dart';
import 'package:air/features/message_list/message_list_cubit.dart';
import 'package:air/features/message_list/message_cubit.dart';
import 'package:air/features/message_list/widgets/user_mention_pill.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/features/user/users_cubit.dart';

import '../chat_list/chat_list_content_test.dart';
import '../../helpers.dart';
import '../../mocks.dart';
import 'message_list_test.dart' show mentionMessages;

const Size _testSize = Size(1080, 2800);

final _chatId = 1.chatId();

final _mobileMessages = [
  UiChatMessage(
    id: 1.messageId(),
    chatId: _chatId,
    timestamp: DateTime.parse('2023-01-01T00:00:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: "Hello Alice, it's Bob",
          topicId: Uint8List(0),
          content: simpleMessage("Hello Alice, it's Bob"),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 2.messageId(),
    chatId: _chatId,
    timestamp: DateTime.parse('2023-01-01T00:01:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 3.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: 'Hey Bob, are you around later today?',
          topicId: Uint8List(0),
          content: simpleMessage('Hey Bob, are you around later today?'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 3.messageId(),
    chatId: _chatId,
    timestamp: DateTime.parse('2023-01-01T00:02:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: true,
        content: UiMimiContent(
          plainBody: 'Hello Bob and Eve',
          topicId: Uint8List(0),
          content: simpleMessage('Hello Bob and Eve'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 4.messageId(),
    chatId: _chatId,
    timestamp: DateTime.parse('2023-01-01T00:03:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: 'How are you doing?',
          topicId: Uint8List(0),
          content: simpleMessage('How are you doing?'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 5.messageId(),
    chatId: _chatId,
    timestamp: DateTime.parse('2023-01-01T00:03:30.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 1.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: "Following up with a quick summary of today's meeting.",
          topicId: Uint8List(0),
          content: simpleMessage(
            "Following up with a quick summary of today's meeting.",
          ),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.delivered,
    reactions: [],
    mentions: [],
  ),
  UiChatMessage(
    id: 6.messageId(),
    chatId: _chatId,
    timestamp: DateTime.parse('2023-01-01T00:04:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: 'Thanks everyone! Talk to you tomorrow.',
          topicId: Uint8List(0),
          content: simpleMessage('Thanks everyone! Talk to you tomorrow.'),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.read,
    reactions: [],
    mentions: [],
  ),
];

/// The own message 4, which its sender can edit until [editableUntil].
UiChatMessage _ownMessage({required DateTime? editableUntil}) {
  final message = _mobileMessages[3];
  final content = (message.message as UiMessage_Content).field0;
  return message.copyWith(
    message: UiMessage_Content(content.copyWith(editableUntil: editableUntil)),
  );
}

/// A received message with a caption and two file attachments.
final _attachmentMessage = UiChatMessage(
  id: 8.messageId(),
  chatId: _chatId,
  timestamp: DateTime.parse('2023-01-01T00:05:00.000Z'),
  message: UiMessage_Content(
    UiContentMessage(
      sender: 2.userId(),
      sent: true,
      edited: false,
      content: UiMimiContent(
        plainBody: 'The slides from today',
        topicId: Uint8List(0),
        content: simpleMessage('The slides from today'),
        attachments: [
          for (final id in [1, 2])
            UiAttachment(
              attachmentId: id.attachmentId(),
              filename: 'slides$id.pdf',
              contentType: 'application/pdf',
              size: 1024,
            ),
        ],
      ),
    ),
  ),
  status: UiMessageStatus.read,
  reactions: [],
  mentions: [],
);

MessageCubit _createMockMessageCubit({
  required UserCubit userCubit,
  required MessageState initialState,
}) => MockMessageCubit(initialState: initialState);

void main() {
  setUpAll(() {
    registerFallbackValue(0.messageId());
    registerFallbackValue(0.userId());
    registerFallbackValue(0.attachmentId());
  });

  group('Mobile message actions', () {
    late MockUserCubit userCubit;
    late MockUsersCubit contactsCubit;
    late MockChatDetailsCubit chatDetailsCubit;
    late MockMessageListCubit messageListCubit;
    late MockAttachmentsRepository attachmentsRepository;
    late MockUserSettingsCubit userSettingsCubit;

    setUp(() {
      userCubit = MockUserCubit();
      contactsCubit = MockUsersCubit();
      chatDetailsCubit = MockChatDetailsCubit();
      messageListCubit = MockMessageListCubit();
      attachmentsRepository = MockAttachmentsRepository();
      userSettingsCubit = MockUserSettingsCubit();

      when(() => userCubit.state).thenReturn(MockUiUser(id: 1));
      when(() => contactsCubit.state)
          .thenReturn(MockUsersState(profiles: userProfiles));
      when(
        () => chatDetailsCubit.markAsRead(
          untilMessageId: any(named: 'untilMessageId'),
          untilTimestamp: any(named: 'untilTimestamp'),
        ),
      ).thenAnswer((_) async {});
      when(() => userSettingsCubit.state).thenReturn(const UserSettings());
      messageListCubit.setState(_mobileMessages);
    });

    Widget buildSubject({TargetPlatform platform = TargetPlatform.android}) =>
        RepositoryProvider<AttachmentsRepository>.value(
          value: attachmentsRepository,
          child: MultiBlocProvider(
            providers: [
              BlocProvider<UserCubit>.value(value: userCubit),
              BlocProvider<UsersCubit>.value(value: contactsCubit),
              BlocProvider<ChatDetailsCubit>.value(value: chatDetailsCubit),
              BlocProvider<MessageListCubit>.value(value: messageListCubit),
              BlocProvider<UserSettingsCubit>.value(value: userSettingsCubit),
            ],
            child: Builder(
              builder: (context) {
                final theme = testThemeData(
                  MediaQuery.platformBrightnessOf(context),
                ).copyWith(platform: platform);
                return MaterialApp(
                  debugShowCheckedModeBanner: false,
                  builder: (context, child) => RootScaffold(child: child!),
                  theme: theme,
                  localizationsDelegates: appLocalizationsDelegates,
                  home: const Scaffold(
                    body: MessageListView(
                      createMessageCubit: _createMockMessageCubit,
                    ),
                  ),
                );
              },
            ),
          ),
        );

    testWidgets('shows overlay on long press', (tester) async {
      tester.view.physicalSize = _testSize;
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      final messageFinder = find.text("Hello Alice, it's Bob");
      expect(messageFinder, findsOneWidget);

      await tester.longPress(messageFinder);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_list_mobile_actions.png'),
      );
    });

    for (final (description, editableUntil, offersEdit) in [
      (
        'offers Edit within the edit window',
        DateTime.now().add(const Duration(hours: 1)),
        true,
      ),
      (
        'hides Edit once the edit window has passed',
        DateTime.now().subtract(const Duration(minutes: 1)),
        false,
      ),
      ('hides Edit once no edits are left', null, false),
    ]) {
      testWidgets(description, (tester) async {
        tester.view.physicalSize = _testSize;
        addTearDown(tester.view.resetPhysicalSize);
        messageListCubit.setState([_ownMessage(editableUntil: editableUntil)]);

        await tester.pumpWidget(buildSubject());
        await tester.pump();
        await tester.longPress(find.text('How are you doing?'));
        await tester.pumpAndSettle();

        expect(find.text('Edit'), offersEdit ? findsOneWidget : findsNothing);
      });
    }

    testWidgets(
      'Info opens the details with the message as the chat shows it',
      (tester) async {
        tester.view.physicalSize = _testSize;
        addTearDown(tester.view.resetPhysicalSize);
        final message = _mobileMessages[3];
        final content = (message.message as UiMessage_Content).field0.content;
        when(
          () => chatDetailsCubit.messageVersions(messageId: message.id),
        ).thenAnswer(
          (_) async => [
            UiMessageVersion(content: content, createdAt: message.timestamp),
          ],
        );

        await tester.pumpWidget(buildSubject());
        await tester.pump();
        await tester.longPress(find.text('How are you doing?'));
        await tester.pumpAndSettle();
        await tester.tap(find.text('Info'));
        await tester.pumpAndSettle();

        expect(find.text('Message details'), findsOneWidget);
        expect(
          find.descendant(
            of: find.byType(MessageDetailsView),
            matching: find.text('How are you doing?'),
          ),
          findsOneWidget,
        );
        expect(find.text('Edit history'), findsNothing);
      },
    );

    testWidgets('Info shows mentions as pills only in the current message', (
      tester,
    ) async {
      tester.view.physicalSize = _testSize;
      addTearDown(tester.view.resetPhysicalSize);
      final message = mentionMessages[0];
      final content = (message.message as UiMessage_Content).field0.content;
      when(() => chatDetailsCubit.messageVersions(messageId: message.id))
          .thenAnswer(
            (_) async => [
              UiMessageVersion(content: content, createdAt: message.timestamp),
              UiMessageVersion(content: content, createdAt: message.timestamp),
            ],
          );
      messageListCubit.setState([message]);

      await tester.pumpWidget(buildSubject());
      await tester.pump();
      await tester.longPress(find.textContaining('Ping'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Info'));
      await tester.pumpAndSettle();

      final details = find.byType(MessageDetailsView);
      expect(
        find.descendant(of: details, matching: find.byType(UserMentionPill)),
        findsOneWidget,
      );
      expect(
        find.descendant(of: details, matching: find.textContaining('@Eva')),
        findsNWidgets(2),
      );
    });

    testWidgets('defers a picked reaction until the overlay is dismissed', (
      tester,
    ) async {
      tester.view.physicalSize = _testSize;
      addTearDown(() {
        tester.view.resetPhysicalSize();
      });

      when(
        () => chatDetailsCubit.sendReaction(
          messageId: any(named: 'messageId'),
          emoji: any(named: 'emoji'),
        ),
      ).thenAnswer((_) async {});

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      final messageFinder = find.text("Hello Alice, it's Bob");
      await tester.longPress(messageFinder);
      await tester.pumpAndSettle();

      // The bar emoji is a painted glyph, not a Text, find it via semantics.
      final semantics = tester.ensureSemantics();
      await tester.tap(find.bySemanticsLabel(RegExp('👍')));
      semantics.dispose();
      await tester.pump();

      // Not delivered while the exit transition is still running.
      verifyNever(
        () => chatDetailsCubit.sendReaction(
          messageId: any(named: 'messageId'),
          emoji: any(named: 'emoji'),
        ),
      );

      await tester.pumpAndSettle();

      verify(
        () => chatDetailsCubit.sendReaction(
          messageId: 1.messageId(),
          emoji: '👍',
        ),
      ).called(1);
    });

    testWidgets('delivers a reaction picked on the message that just arrived', (
      tester,
    ) async {
      tester.view.physicalSize = _testSize;
      addTearDown(tester.view.resetPhysicalSize);

      when(
        () => chatDetailsCubit.sendReaction(
          messageId: any(named: 'messageId'),
          emoji: any(named: 'emoji'),
        ),
      ).thenAnswer((_) async {});

      messageListCubit.setState(_mobileMessages, isAtBottom: true);
      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      final arrived = UiChatMessage(
        id: 7.messageId(),
        chatId: _chatId,
        timestamp: DateTime.parse('2023-01-01T00:05:00.000Z'),
        message: UiMessage_Content(
          UiContentMessage(
            sender: 2.userId(),
            sent: true,
            edited: false,
            content: UiMimiContent(
              plainBody: 'One more thing',
              topicId: Uint8List(0),
              content: simpleMessage('One more thing'),
              attachments: [],
            ),
          ),
        ),
        status: UiMessageStatus.sent,
        reactions: [],
        mentions: [],
      );
      messageListCubit.appendNewer([arrived], isIncoming: true);
      await tester.pumpAndSettle();

      // Past the window in which the view keeps the message eligible for the
      // entrance animation.
      await tester.pump(const Duration(seconds: 1));

      await tester.longPress(find.text('One more thing'));
      await tester.pumpAndSettle();

      // Anything that rebuilds the list under the open overlay: a delivery
      // state landing, the read marker moving, a message being edited.
      messageListCubit.setState(
        [..._mobileMessages, arrived],
        isAtBottom: true,
        revision: 7,
      );
      await tester.pump();

      final semantics = tester.ensureSemantics();
      await tester.tap(find.bySemanticsLabel(RegExp('👍')));
      semantics.dispose();
      await tester.pumpAndSettle();

      verify(
        () => chatDetailsCubit.sendReaction(
          messageId: 7.messageId(),
          emoji: '👍',
        ),
      ).called(1);
    });

    group('attachments', () {
      setUp(() {
        when(
          () => attachmentsRepository.statusStream(
            attachmentId: any(named: 'attachmentId'),
          ),
        ).thenAnswer((_) => Stream.value(const UiAttachmentStatus.completed()));
        messageListCubit.setState([_attachmentMessage]);
      });

      tearDown(clearSnackBarStandalone);

      /// Asserts that [labels] are shown top to bottom.
      void expectInOrder(WidgetTester tester, List<String> labels) {
        final tops = [
          for (final label in labels) tester.getTopLeft(find.text(label)).dy,
        ];
        expect(tops, orderedEquals([...tops]..sort()));
      }

      testWidgets('leads the mobile menu with Save and Share', (tester) async {
        tester.view.physicalSize = _testSize;
        addTearDown(tester.view.resetPhysicalSize);

        await tester.pumpWidget(buildSubject());
        await tester.pump();
        await tester.longPress(find.text('The slides from today'));
        await tester.pumpAndSettle();

        expectInOrder(tester, ['Save', 'Share', 'Reply', 'Copy', 'Delete']);
      });

      testWidgets('leads the desktop menu with Save, then React', (
        tester,
      ) async {
        tester.view.physicalSize = _testSize;
        addTearDown(tester.view.resetPhysicalSize);

        await tester.pumpWidget(buildSubject(platform: TargetPlatform.macOS));
        await tester.pump();
        await tester.tap(
          find.text('The slides from today'),
          buttons: kSecondaryButton,
        );
        await tester.pumpAndSettle();

        expectInOrder(tester, ['Save', 'React', 'Reply', 'Copy', 'Delete']);
        expect(find.text('Share'), findsNothing);
      });

      testWidgets('refuses to save while an attachment is downloading', (
        tester,
      ) async {
        tester.view.physicalSize = _testSize;
        addTearDown(tester.view.resetPhysicalSize);
        when(
          () => attachmentsRepository.isAttachmentDownloaded(
            attachmentId: 1.attachmentId(),
          ),
        ).thenAnswer((_) async => true);
        when(
          () => attachmentsRepository.isAttachmentDownloaded(
            attachmentId: 2.attachmentId(),
          ),
        ).thenAnswer((_) async => false);

        await tester.pumpWidget(buildSubject());
        await tester.pump();
        await tester.longPress(find.text('The slides from today'));
        await tester.pumpAndSettle();
        await tester.tap(find.text('Save'));
        await tester.pumpAndSettle();

        expect(
          find.text("Can't save yet. The attachment is still downloading."),
          findsOneWidget,
        );
      });
    });

    group('links', () {
      const body = 'See example.com/docs';

      setUp(() => messageListCubit.setState([_linkMessage(body)]));

      /// Right-clicks the message at the point [at] picks from its text box.
      Future<void> rightClick(
        WidgetTester tester,
        Offset Function(Rect text) at,
      ) async {
        tester.view.physicalSize = _testSize;
        addTearDown(tester.view.resetPhysicalSize);
        await tester.pumpWidget(buildSubject(platform: TargetPlatform.macOS));
        await tester.pump();
        await tester.tapAt(
          at(tester.getRect(find.text(body))),
          buttons: kSecondaryButton,
        );
        await tester.pumpAndSettle();
      }

      testWidgets('leads the desktop menu with Copy link on a link', (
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

        await rightClick(tester, (r) => r.centerRight - const Offset(4, 0));

        final copyLink = tester.getTopLeft(find.text('Copy link')).dy;
        expect(copyLink, lessThan(tester.getTopLeft(find.text('React')).dy));

        await tester.tap(find.text('Copy link'));
        await tester.pumpAndSettle();
        expect(copied, 'https://example.com/docs');
      });

      testWidgets('omits Copy link off the link', (tester) async {
        await rightClick(tester, (r) => r.centerLeft + const Offset(4, 0));

        expect(find.text('React'), findsOneWidget);
        expect(find.text('Copy link'), findsNothing);
      });
    });
  });
}

/// A message reading "See " followed by a scheme-less link.
UiChatMessage _linkMessage(String body) {
  const prefix = 'See ';
  final url = body.substring(prefix.length);
  return UiChatMessage(
    id: 1.messageId(),
    chatId: _chatId,
    timestamp: DateTime.parse('2023-01-01T00:00:00.000Z'),
    message: UiMessage_Content(
      UiContentMessage(
        sender: 2.userId(),
        sent: true,
        edited: false,
        content: UiMimiContent(
          plainBody: body,
          topicId: Uint8List(0),
          content: MessageContent(
            elements: [
              RangedBlockElement(
                start: 0,
                end: body.length,
                element: BlockElement_Paragraph([
                  const RangedInlineElement(
                    start: 0,
                    end: prefix.length,
                    element: InlineElement_Text(prefix),
                  ),
                  RangedInlineElement(
                    start: prefix.length,
                    end: body.length,
                    element: InlineElement_Link(
                      destUrl: url,
                      children: [
                        RangedInlineElement(
                          start: prefix.length,
                          end: body.length,
                          element: InlineElement_Text(url),
                        ),
                      ],
                    ),
                  ),
                ]),
              ),
            ],
          ),
          attachments: [],
        ),
      ),
    ),
    status: UiMessageStatus.sent,
    reactions: [],
    mentions: [],
  );
}
