// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:typed_data';

import 'package:air/core/core.dart';
import 'package:air/ds/patterns/message_bubble/message_bubble.dart';
import 'package:air/features/chat/chat_details_cubit.dart';
import 'package:air/features/message_list/message_list_cubit.dart';
import 'package:air/features/message_list/message_list_view.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/features/user/users_cubit.dart';
import 'package:air/l10n/l10n.dart';
import 'package:flutter/gestures.dart' show kSecondaryButton;
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:mocktail/mocktail.dart';

import '../../helpers.dart';
import '../../mocks.dart';
import '../chat_list/chat_list_content_test.dart';
import 'message_list_test.dart' show createMockMessageCubit;

final _start = DateTime.parse('2023-01-01T12:00:00.000Z');

UiAttachment _file(int id) => UiAttachment(
  attachmentId: id.attachmentId(),
  filename: 'document$id.pdf',
  contentType: 'application/pdf',
  size: 240 * 1024 * id,
);

/// An own message with status error, i.e. a held one.
UiChatMessage _held({
  String? caption,
  List<UiAttachment> attachments = const [],
}) => UiChatMessage(
  id: 1.messageId(),
  chatId: 1.chatId(),
  timestamp: _start,
  message: UiMessage_Content(
    UiContentMessage(
      sender: 1.userId(),
      sent: false,
      edited: false,
      content: UiMimiContent(
        plainBody: caption,
        topicId: Uint8List(0),
        content: simpleMessage(caption ?? ''),
        attachments: attachments,
      ),
    ),
  ),
  status: UiMessageStatus.error,
  reactions: const [],
  mentions: const [],
);

void main() {
  setUpAll(() {
    registerFallbackValue(0.messageId());
    registerFallbackValue(0.userId());
    registerFallbackValue(0.attachmentId());
  });

  group('held message menu', () {
    late MockUserCubit userCubit;
    late MockUsersCubit usersCubit;
    late MockChatDetailsCubit chatDetailsCubit;
    late MockMessageListCubit messageListCubit;
    late MockAttachmentsRepository attachmentsRepository;
    late MockUserSettingsCubit userSettingsCubit;

    setUp(() {
      userCubit = MockUserCubit();
      usersCubit = MockUsersCubit();
      chatDetailsCubit = MockChatDetailsCubit();
      messageListCubit = MockMessageListCubit();
      attachmentsRepository = MockAttachmentsRepository();
      userSettingsCubit = MockUserSettingsCubit();

      when(() => userCubit.state).thenReturn(MockUiUser(id: 1));
      when(() => usersCubit.state)
          .thenReturn(MockUsersState(profiles: userProfiles));
      when(() => userSettingsCubit.state).thenReturn(const UserSettings());
      when(
        () => chatDetailsCubit.markAsRead(
          untilMessageId: any(named: 'untilMessageId'),
          untilTimestamp: any(named: 'untilTimestamp'),
        ),
      ).thenAnswer((_) async {});
      when(() => chatDetailsCubit.retryMessage(any())).thenAnswer((_) async {});
      // The first file of a message failed to upload, the others did not.
      when(
        () => attachmentsRepository.statusStream(
          attachmentId: any(named: 'attachmentId'),
        ),
      ).thenAnswer((invocation) {
        final id = invocation.namedArguments[#attachmentId] as AttachmentId;
        return Stream.value(
          id == 1.attachmentId()
              ? const UiAttachmentStatus.pending()
              : const UiAttachmentStatus.completed(),
        );
      });
    });

    Widget buildSubject() => RepositoryProvider<AttachmentsRepository>.value(
      value: attachmentsRepository,
      child: MultiBlocProvider(
        providers: [
          BlocProvider<UserCubit>.value(value: userCubit),
          BlocProvider<UsersCubit>.value(value: usersCubit),
          BlocProvider<ChatDetailsCubit>.value(value: chatDetailsCubit),
          BlocProvider<MessageListCubit>.value(value: messageListCubit),
          BlocProvider<UserSettingsCubit>.value(value: userSettingsCubit),
        ],
        child: Builder(
          builder: (context) => MaterialApp(
            debugShowCheckedModeBanner: false,
            theme: testThemeData(MediaQuery.platformBrightnessOf(context)),
            localizationsDelegates: appLocalizationsDelegates,
            home: const Scaffold(
              body: RepaintBoundary(
                key: ValueKey('list'),
                child: MessageListView(
                  createMessageCubit: createMockMessageCubit,
                ),
              ),
            ),
          ),
        ),
      ),
    );

    Future<void> openMenu(WidgetTester tester, UiChatMessage message) async {
      messageListCubit.setState([message]);
      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();
      await tester.tap(find.byType(MessageBubble), buttons: kSecondaryButton);
      await tester.pumpAndSettle();
    }

    final retry = find.text('Retry sending');
    final sendWithout = find.text('Send without failed attachments');
    final delete = find.text('Delete');

    testWidgets('offers retry and delete for a failed text', (tester) async {
      await openMenu(tester, _held(caption: 'Hello'));

      expect(retry, findsOneWidget);
      expect(delete, findsOneWidget);
      expect(sendWithout, findsNothing);
      expect(find.text('Reply'), findsNothing);
      expect(find.text('Copy'), findsNothing);
      expect(find.text('Info'), findsNothing);
    }, variant: TargetPlatformVariant.only(TargetPlatform.macOS));

    testWidgets('offers all three when one of two attachments failed', (
      tester,
    ) async {
      await openMenu(tester, _held(attachments: [_file(1), _file(2)]));

      expect(retry, findsOneWidget);
      expect(sendWithout, findsOneWidget);
      expect(delete, findsOneWidget);
    }, variant: TargetPlatformVariant.only(TargetPlatform.macOS));

    testWidgets('hides sending without when nothing would be left', (
      tester,
    ) async {
      await openMenu(tester, _held(attachments: [_file(1)]));

      expect(retry, findsOneWidget);
      expect(sendWithout, findsNothing);
      expect(delete, findsOneWidget);
    }, variant: TargetPlatformVariant.only(TargetPlatform.macOS));

    testWidgets('offers sending without when a caption would be left', (
      tester,
    ) async {
      await openMenu(tester, _held(caption: 'Look', attachments: [_file(1)]));

      expect(sendWithout, findsOneWidget);
    }, variant: TargetPlatformVariant.only(TargetPlatform.macOS));

    testWidgets('retries the message from the menu', (tester) async {
      await openMenu(tester, _held(caption: 'Hello'));

      await tester.tap(retry);
      await tester.pumpAndSettle();

      verify(() => chatDetailsCubit.retryMessage(1.messageId())).called(1);
    }, variant: TargetPlatformVariant.only(TargetPlatform.macOS));

    testWidgets('opens the menu from the retry link', (tester) async {
      messageListCubit.setState([_held(caption: 'Hello')]);
      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      await tester.tap(find.text('Click to retry'));
      await tester.pumpAndSettle();

      expect(retry, findsOneWidget);
      expect(delete, findsOneWidget);
    }, variant: TargetPlatformVariant.only(TargetPlatform.macOS));

    testWidgets('renders the retry meta line', (tester) async {
      sizeView(tester, const Size(420, 200));
      messageListCubit.setState([_held(caption: 'Hello')]);
      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      await expectLater(
        find.byKey(const ValueKey('list')),
        matchesGoldenFile('goldens/held_message_retry.png'),
      );
    }, variant: TargetPlatformVariant.only(TargetPlatform.macOS));
  });
}
