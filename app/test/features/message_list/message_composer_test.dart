// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:air/core/api/markdown.dart';
import 'package:air/core/core.dart';
import 'package:air/core/lib.dart' show U8Array32;
import 'package:air/ds/components/button_icon/button_icon.dart';
import 'package:air/ds/components/menu/menu.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/mention_picker/mention_picker.dart';
import 'package:air/ds/patterns/mention_picker/mention_picker_tokens.dart';
import 'package:air/ds/patterns/message_input/message_input.dart';
import 'package:air/ds/patterns/message_input/message_input_link_preview.dart';
import 'package:air/ds/patterns/message_input/message_input_media.dart';
import 'package:air/ds/patterns/message_input/message_input_quote.dart';
import 'package:air/ds/patterns/message_input/message_input_tokens.dart';
import 'package:air/features/chat/chat_details_cubit.dart';
import 'package:air/features/chat/chat_screen.dart';
import 'package:air/features/chat/share_target_publisher.dart';
import 'package:air/features/chat/chats_repository.dart';
import 'package:air/features/message_list/message_list_cubit.dart';
import 'package:air/features/navigation/navigation_cubit.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/features/user/users_cubit.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/platform/method_channel.dart';
import 'package:air/share/pending_share.dart';
import 'package:bloc_test/bloc_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';

import '../../helpers.dart';
import '../../mocks.dart';
import '../chat_list/chat_list_content_test.dart';
import 'message_list_test.dart';

final _chat = chats[2]; // Group chat, isConfirmed = true

final _members = [1.userId(), 2.userId(), 3.userId()];

final _navState = NavigationState.home(
  home: HomeNavigationState(chatId: _chat.id),
);

/// The composer's draft debounce.
const _draftDebounce = Duration(seconds: 1);

/// The composer's link preview debounce.
const _linkPreviewDebounce = Duration(milliseconds: 300);

/// The composer's delay before it shows a loading link preview.
const _linkPreviewLoadingDelay = Duration(milliseconds: 150);

const _linkUrl = 'https://air.ms/blog/link-previews';

const _linkCard = UiLinkPreviewCard(
  url: _linkUrl,
  title: 'Link previews in Air',
  description: 'How a card is resolved by the sender and travels inside.',
  kind: UiLinkPreviewKind.default_,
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

final _replyDraft = UiMessageDraft(
  message: 'Read this',
  previewText: 'Read this',
  inReplyTo: (
    UiMimiId(field0: U8Array32(Uint8List(32))),
    UiInReplyToMessage.resolved(
      messageId: 1.messageId(),
      sender: 2.userId(),
      mimiContent: textContent('Got a link for me?'),
      mentions: const [],
    ),
  ),
  updatedAt: DateTime.parse('2023-01-01T00:00:00.000Z'),
  isCommitted: true,
);

final _editDraft = UiMessageDraft(
  message: 'Corrected text',
  previewText: 'Corrected text',
  editingId: 1.messageId(),
  updatedAt: DateTime.parse('2023-01-01T00:00:00.000Z'),
  isCommitted: true,
);

List<UiStagedAttachment> _stagedPdfs(int count) => [
  for (var i = 0; i < count; i++)
    UiStagedAttachment(
      attachmentId: (i + 1).attachmentId(),
      path: '/tmp/report_$i.pdf',
      filename: 'report_$i.pdf',
      contentType: 'application/pdf',
      size: BigInt.from(2048),
      isImage: false,
    ),
];

void main() {
  late AppLocalizations loc;

  late MockNavigationCubit navigationCubit;
  late MockUserCubit userCubit;
  late MockUsersCubit usersCubit;
  late MockChatDetailsCubit chatDetailsCubit;
  late MockMessageListCubit messageListCubit;
  late MockUserSettingsCubit userSettingsCubit;
  late TextEditingController inputController;

  setUpAll(() async {
    registerFallbackValue(0.messageId());
    registerFallbackValue(0.userId());
    loc = await AppLocalizations.delegate.load(const Locale('en'));
  });

  setUp(() {
    navigationCubit = MockNavigationCubit();
    userCubit = MockUserCubit();
    usersCubit = MockUsersCubit();
    chatDetailsCubit = MockChatDetailsCubit();
    messageListCubit = MockMessageListCubit();
    userSettingsCubit = MockUserSettingsCubit();
    // The composer owns the controller it is handed and disposes it, so the
    // test must not dispose it a second time.
    inputController = TextEditingController();

    when(() => userCubit.state).thenReturn(MockUiUser(id: 1));
    when(() => usersCubit.state)
        .thenReturn(MockUsersState(profiles: userProfiles));
    when(() => chatDetailsCubit.state)
        .thenReturn(ChatDetailsState(chat: _chat, members: _members));
    when(
      () => chatDetailsCubit.markAsRead(
        untilMessageId: any(named: "untilMessageId"),
        untilTimestamp: any(named: "untilTimestamp"),
      ),
    ).thenAnswer((_) async {});
    when(
      () => chatDetailsCubit.storeDraft(
        draftMessage: any(named: "draftMessage"),
        isCommitted: any(named: "isCommitted"),
      ),
    ).thenAnswer((_) async {});
    when(() => chatDetailsCubit.updateLinkPreviews(any()))
        .thenAnswer((_) async {});
    when(() => userSettingsCubit.state).thenReturn(const UserSettings());
    when(() => navigationCubit.state).thenReturn(_navState);

    messageListCubit.setState(messages);
  });

  // The snackbar goes through the global scaffold messenger, so the app under
  // test has to carry the very key `showSnackBarStandalone` reaches for.
  Widget buildSubject() => MultiBlocProvider(
    providers: [
      RepositoryProvider<ChatsRepository>.value(
        value: FakeChatsRepository(chats),
      ),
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
    child: Builder(
      builder: (context) => MaterialApp(
        debugShowCheckedModeBanner: false,
        theme: testThemeData(MediaQuery.platformBrightnessOf(context)),
        localizationsDelegates: appLocalizationsDelegates,
        builder: (context, child) => RootScaffold(child: child!),
        home: Scaffold(
          body: ChatScreenView(
            createMessageCubit: createMockMessageCubit,
            textEditingController: inputController,
          ),
        ),
      ),
    ),
  );

  Finder buttonWith(AppIconType icon) =>
      find.byWidgetPredicate((w) => w is ButtonIcon && w.icon == icon);

  testWidgets('MessageComposer shows send only while there is text', (
    tester,
  ) async {
    await tester.pumpWidget(buildSubject());
    await tester.pump();
    bool showSend() =>
        tester.widget<MessageInput>(find.byType(MessageInput)).showSend;

    expect(showSend(), isFalse);

    await tester.enterText(find.byType(TextField), 'Hi');
    await tester.pump();
    expect(showSend(), isTrue);

    await tester.enterText(find.byType(TextField), 'Hi there');
    await tester.pump();
    expect(showSend(), isTrue);

    await tester.enterText(find.byType(TextField), '  ');
    await tester.pump();
    expect(showSend(), isFalse);
  });

  group('MessageComposer send failure', () {
    final sendButton = buttonWith(AppIconType.arrowUp);

    Finder errorSnackbar() => find.text(loc.composer_error_sendMessage);

    Future<void> typeAndSend(WidgetTester tester, String text) async {
      await tester.enterText(find.byType(TextField), text);
      await tester.pumpAndSettle();
      await tester.tap(sendButton);
      await tester.pumpAndSettle();
    }

    testWidgets('restores the text and shows an error snackbar', (
      tester,
    ) async {
      when(() => chatDetailsCubit.sendMessage(any()))
          .thenAnswer((_) async => throw Exception('send failed'));

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      await typeAndSend(tester, 'Hello there');

      expect(errorSnackbar(), findsOneWidget);
      expect(inputController.text, 'Hello there');
    });

    for (final (name, safeArea) in [('', 0.0), ('_safe_area', 48.0)]) {
      testWidgets('renders the error snackbar above the composer$name', (
        tester,
      ) async {
        // Physical pixels
        tester.view.padding = FakeViewPadding(
          bottom: safeArea * tester.view.devicePixelRatio,
        );
        addTearDown(tester.view.resetPadding);
        when(() => chatDetailsCubit.sendMessage(any()))
            .thenAnswer((_) async => throw Exception('send failed'));

        await tester.pumpWidget(buildSubject());
        await tester.pump();

        await typeAndSend(tester, 'Hello there');

        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/composer_error_snackbar$name.png'),
        );
      });
    }

    for (final (error, label) in [
      (
        const UiSendMessageError.editWindowPassed(),
        (AppLocalizations loc) => loc.composer_error_editWindowPassed,
      ),
      (
        const UiSendMessageError.editLimitReached(),
        (AppLocalizations loc) => loc.composer_error_editLimitReached,
      ),
    ]) {
      // Only an edit is refused with these errors. The text stays for sending
      // it as a new message.
      testWidgets('explains a refused edit: $error', (tester) async {
        when(() => chatDetailsCubit.sendMessage(any()))
            .thenAnswer((_) async => throw error);

        await tester.pumpWidget(buildSubject());
        await tester.pump();

        await typeAndSend(tester, 'Corrected text');

        expect(find.text(label(loc)), findsOneWidget);
        expect(inputController.text, 'Corrected text');
      });
    }

    testWidgets('keeps text typed while the send was in flight', (
      tester,
    ) async {
      final sent = Completer<void>();
      when(() => chatDetailsCubit.sendMessage(any()))
          .thenAnswer((_) => sent.future);

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      await typeAndSend(tester, 'Hello there');
      expect(inputController.text, isEmpty);

      await tester.enterText(find.byType(TextField), 'Second thoughts');
      await tester.pumpAndSettle();

      sent.completeError(Exception('send failed'));
      await tester.pumpAndSettle();

      expect(errorSnackbar(), findsOneWidget);
      expect(inputController.text, 'Second thoughts');
    });

    testWidgets('leaves the input empty when the send succeeds', (
      tester,
    ) async {
      when(() => chatDetailsCubit.sendMessage(any())).thenAnswer((_) async {});

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      await typeAndSend(tester, 'Hello there');

      expect(errorSnackbar(), findsNothing);
      expect(inputController.text, isEmpty);
      verify(() => chatDetailsCubit.sendMessage('Hello there')).called(1);
    });

    testWidgets('does not store the emptied input as a draft', (tester) async {
      when(() => chatDetailsCubit.sendMessage(any())).thenAnswer((_) async {});

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      await typeAndSend(tester, 'Hello there');
      // Past the debounce the cleared input would have been stored, which is
      // the write that races the send.
      await tester.pump(_draftDebounce);

      verifyNever(
        () => chatDetailsCubit.storeDraft(draftMessage: '', isCommitted: false),
      );
    });
  });

  group('MessageComposer mention picker', () {
    // The field's chrome, keyed by the composer to place the picker.
    final fieldChrome = find.ancestor(
      of: find.byType(TextField),
      matching: find.byWidgetPredicate(
        (widget) => widget is Container && widget.key is GlobalKey,
      ),
    );

    Future<void> typeAt(WidgetTester tester) async {
      await tester.pumpWidget(buildSubject());
      await tester.pump();
      await tester.enterText(find.byType(TextField), '@');
      await tester.pumpAndSettle();
    }

    testWidgets('floats above the field, flush with its left edge', (
      tester,
    ) async {
      await typeAt(tester);

      final rows = find.byType(MentionPickerRow);
      // Every member but the reader.
      expect(rows, findsNWidgets(_members.length - 1));

      final chrome = tester.getRect(fieldChrome);
      final first = tester.getRect(rows.first);
      final last = tester.getRect(rows.last);
      const padding = MentionPickerTokens.padding;
      expect(first.left - padding.left, chrome.left);
      expect(
        last.bottom + padding.bottom,
        chrome.top - MessageInputTokens.mentionPickerGap,
      );
      expect(first.width + padding.horizontal, MentionPickerTokens.width);
    });

    testWidgets('renders correctly', (tester) async {
      await typeAt(tester);

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/message_composer_mention_picker.png'),
      );
    });
  });

  group('MessageComposer disposal', () {
    testWidgets('drops the pending draft store instead of un-committing', (
      tester,
    ) async {
      await tester.pumpWidget(buildSubject());
      await tester.pump();

      await tester.enterText(find.byType(TextField), 'Hello there');
      await tester.pumpAndSettle();

      // Tear the tree down while the keystroke's store is still debounced.
      await tester.pumpWidget(const SizedBox());
      await tester.pump(_draftDebounce);

      verify(
        () => chatDetailsCubit.storeDraft(
          draftMessage: 'Hello there',
          isCommitted: true,
        ),
      ).called(1);
      verifyNever(
        () => chatDetailsCubit.storeDraft(
          draftMessage: any(named: "draftMessage"),
          isCommitted: false,
        ),
      );
    });
  });

  group('MessageComposer link preview', () {
    Finder staged() => find.byType(MessageInputLinkPreview);

    void stage(UiComposerLinkPreview preview, {UiMessageDraft? draft}) {
      when(() => chatDetailsCubit.state).thenReturn(
        ChatDetailsState(
          chat: draft == null ? _chat : _chatWithDraft(draft),
          members: _members,
          linkPreview: preview,
        ),
      );
    }

    setUp(() {
      when(() => chatDetailsCubit.dismissLinkPreview(any()))
          .thenAnswer((_) async {});
      when(() => chatDetailsCubit.composerLinkPreviewImage(any()))
          .thenAnswer((_) async => null);
    });

    testWidgets('shows the url while loading, after a delay', (tester) async {
      stage(const UiComposerLinkPreview.loading(url: _linkUrl));

      await tester.pumpWidget(buildSubject());
      await tester.pump();
      expect(staged(), findsNothing);

      await tester.pump(_linkPreviewLoadingDelay);
      expect(staged(), findsOneWidget);
      expect(
        find.descendant(of: staged(), matching: find.text(_linkUrl)),
        findsOneWidget,
      );
    });

    testWidgets('shows the card once ready', (tester) async {
      stage(
        const UiComposerLinkPreview.ready(
          card: _linkCard,
          image: UiImageMetadata(width: 200, height: 200),
        ),
      );

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      expect(find.text(_linkCard.title), findsOneWidget);
      expect(find.text(_linkCard.description), findsOneWidget);
      verify(() => chatDetailsCubit.composerLinkPreviewImage(_linkUrl))
          .called(1);
    });

    testWidgets('sits below the reply quote', (tester) async {
      stage(
        const UiComposerLinkPreview.ready(card: _linkCard),
        draft: _replyDraft,
      );

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      expect(
        tester.getRect(find.byType(MessageInputQuote)).bottom,
        lessThanOrEqualTo(tester.getRect(staged()).top),
      );
    });

    testWidgets('shows the card while editing', (tester) async {
      stage(
        const UiComposerLinkPreview.ready(card: _linkCard),
        draft: _editDraft,
      );

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      expect(staged(), findsOneWidget);
      expect(find.text(_linkCard.title), findsOneWidget);
    });

    testWidgets('shows the url while loading in an edit', (tester) async {
      stage(
        const UiComposerLinkPreview.loading(url: _linkUrl),
        draft: _editDraft,
      );

      await tester.pumpWidget(buildSubject());
      await tester.pump();
      await tester.pump(_linkPreviewLoadingDelay);

      expect(
        find.descendant(of: staged(), matching: find.text(_linkUrl)),
        findsOneWidget,
      );
    });

    testWidgets('dismissing the card reaches the cubit', (tester) async {
      stage(const UiComposerLinkPreview.ready(card: _linkCard));

      await tester.pumpWidget(buildSubject());
      await tester.pump();
      await tester.tap(
        find.descendant(
          of: staged(),
          matching: find.byWidgetPredicate(
            (w) => w is ButtonIcon && w.icon == AppIconType.x,
          ),
        ),
      );

      verify(() => chatDetailsCubit.dismissLinkPreview(_linkUrl)).called(1);
    });

    testWidgets('dismissing while loading reaches the cubit', (tester) async {
      stage(const UiComposerLinkPreview.loading(url: _linkUrl));

      await tester.pumpWidget(buildSubject());
      await tester.pump();
      await tester.pump(_linkPreviewLoadingDelay);
      await tester.tap(
        find.descendant(
          of: staged(),
          matching: find.byWidgetPredicate(
            (w) => w is ButtonIcon && w.icon == AppIconType.x,
          ),
        ),
      );

      verify(() => chatDetailsCubit.dismissLinkPreview(_linkUrl)).called(1);
    });

    testWidgets('resolves the link after the debounce', (tester) async {
      await tester.pumpWidget(buildSubject());
      await tester.pump();

      await tester.enterText(find.byType(TextField), 'See $_linkUrl');
      await tester.pump(_linkPreviewDebounce - const Duration(milliseconds: 1));
      verifyNever(() => chatDetailsCubit.updateLinkPreviews(any()));

      await tester.pump(const Duration(milliseconds: 1));
      verify(() => chatDetailsCubit.updateLinkPreviews('See $_linkUrl'))
          .called(1);
    });

    testWidgets('resolves only the last text typed', (tester) async {
      await tester.pumpWidget(buildSubject());
      await tester.pump();

      await tester.enterText(find.byType(TextField), 'See https://air');
      await tester.pump(const Duration(milliseconds: 100));
      await tester.enterText(find.byType(TextField), 'See $_linkUrl');
      await tester.pump(_linkPreviewDebounce);

      expect(
        verify(() => chatDetailsCubit.updateLinkPreviews(captureAny()))
            .captured,
        ['See $_linkUrl'],
      );
    });

    testWidgets('resolves the link of a restored draft', (tester) async {
      final draft = UiMessageDraft(
        message: 'See $_linkUrl',
        previewText: 'See $_linkUrl',
        updatedAt: DateTime.parse('2023-01-01T00:00:00.000Z'),
        isCommitted: true,
      );
      final state = ChatDetailsState(
        chat: _chatWithDraft(draft),
        members: _members,
      );
      when(() => chatDetailsCubit.state).thenReturn(state);
      when(() => chatDetailsCubit.stream)
          .thenAnswer((_) => Stream.value(state));

      await tester.pumpWidget(buildSubject());
      await tester.pump();
      expect(inputController.text, 'See $_linkUrl');

      await tester.pump(_linkPreviewDebounce);
      verify(() => chatDetailsCubit.updateLinkPreviews('See $_linkUrl'))
          .called(1);
    });

    testWidgets('resolves the link of a shared text', (tester) async {
      when(() => navigationCubit.state).thenReturn(
        NavigationState.home(
          home: HomeNavigationState(
            chatId: _chat.id,
            pendingShare: const PendingShare(text: _linkUrl),
          ),
        ),
      );
      when(() => navigationCubit.shareConsumed()).thenReturn(null);
      final state = ChatDetailsState(chat: _chat, members: _members);
      when(() => chatDetailsCubit.state).thenReturn(state);
      when(() => chatDetailsCubit.stream)
          .thenAnswer((_) => Stream.value(state));

      await tester.pumpWidget(buildSubject());
      await tester.pump();
      expect(inputController.text, _linkUrl);

      await tester.pump(_linkPreviewDebounce);
      verify(() => chatDetailsCubit.updateLinkPreviews(_linkUrl)).called(1);
    });

    testWidgets('resolves the link while editing', (tester) async {
      when(() => chatDetailsCubit.state).thenReturn(
        ChatDetailsState(chat: _chatWithDraft(_editDraft), members: _members),
      );

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      await tester.enterText(find.byType(TextField), 'See $_linkUrl');
      await tester.pump(_linkPreviewDebounce);

      verify(() => chatDetailsCubit.updateLinkPreviews('See $_linkUrl'))
          .called(1);
    });

    testWidgets('renders correctly below a reply', (tester) async {
      stage(
        const UiComposerLinkPreview.ready(
          card: _linkCard,
          image: UiImageMetadata(
            blurhash: 'LEHLk~WB2yk8pyo0adR*.7kCMdnj',
            width: 200,
            height: 200,
          ),
        ),
        draft: _replyDraft,
      );

      await tester.pumpWidget(buildSubject());
      await tester.pump();
      await tester.enterText(find.byType(TextField), 'Read this');
      await tester.pump(_draftDebounce);

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/composer_link_preview.png'),
      );
    });
  });

  group('MessageComposer staged attachments', () {
    final staged = UiStagedAttachment(
      attachmentId: 1.attachmentId(),
      path: '/tmp/report.pdf',
      filename: 'report.pdf',
      contentType: 'application/pdf',
      size: BigInt.from(2048),
      isImage: false,
    );

    final sendButton = buttonWith(AppIconType.arrowUp);

    void stage({
      UiMessageDraft? draft,
      UiComposerLinkPreview? linkPreview,
      List<UiStagedAttachment> attachments = const [],
    }) {
      when(() => chatDetailsCubit.state).thenReturn(
        ChatDetailsState(
          chat: draft == null ? _chat : _chatWithDraft(draft),
          members: _members,
          linkPreview: linkPreview,
          stagedAttachments: attachments,
        ),
      );
    }

    setUp(() {
      when(() => chatDetailsCubit.updateLinkPreviews(any()))
          .thenAnswer((_) async {});
      when(() => chatDetailsCubit.composerLinkPreviewImage(any()))
          .thenAnswer((_) async => null);
      when(() => chatDetailsCubit.sendMessage(any())).thenAnswer((_) async {});
    });

    testWidgets('shows the strip and the send button without text', (
      tester,
    ) async {
      stage(attachments: [staged]);

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      expect(find.byType(MessageInputMedia), findsOneWidget);
      expect(find.text('report.pdf'), findsOneWidget);
      expect(sendButton, findsOneWidget);
    });

    testWidgets('sends the attachments without a caption', (tester) async {
      stage(attachments: [staged]);

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      await tester.tap(sendButton);
      await tester.pumpAndSettle();

      verify(() => chatDetailsCubit.sendMessage('')).called(1);
    });

    testWidgets('ignores a second send while the first is in flight', (
      tester,
    ) async {
      final sent = Completer<void>();
      when(() => chatDetailsCubit.sendMessage(any()))
          .thenAnswer((_) => sent.future);
      stage(attachments: [staged]);

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      await tester.tap(sendButton);
      await tester.pump();
      await tester.tap(sendButton);
      await tester.pump();

      verify(() => chatDetailsCubit.sendMessage('')).called(1);

      sent.complete();
      await tester.pumpAndSettle();
    });

    testWidgets('removing an attachment reaches the cubit', (tester) async {
      stage(attachments: [staged]);

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      await tester.tap(
        find.descendant(
          of: find.byType(MessageInputMedia),
          matching: buttonWith(AppIconType.x),
        ),
      );
      await tester.pumpAndSettle();

      verify(() => chatDetailsCubit.unstageAttachment(staged.attachmentId))
          .called(1);
    });

    testWidgets('a full strip refuses a pick before the picker opens', (
      tester,
    ) async {
      stage(attachments: _stagedPdfs(10));

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      await tester.tap(buttonWith(AppIconType.plus));
      await tester.pumpAndSettle();
      await tester.tap(find.text(loc.attachment_files));
      await tester.pumpAndSettle();

      expect(
        find.text(loc.composer_error_attachment_limit(10)),
        findsOneWidget,
      );
      verifyNever(
        () => chatDetailsCubit.stageAttachment(
          any(),
          isTempFile: any(named: 'isTempFile'),
        ),
      );
    });

    testWidgets('an empty edit reaches the cubit', (tester) async {
      stage(draft: _editDraft);

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      await tester.enterText(find.byType(TextField), '');
      await tester.pumpAndSettle();
      await tester.tap(buttonWith(AppIconType.check));
      await tester.pumpAndSettle();

      verify(() => chatDetailsCubit.sendMessage('')).called(1);
    });

    testWidgets('a resolved link preview leaves attaching on', (tester) async {
      stage(linkPreview: const UiComposerLinkPreview.ready(card: _linkCard));

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      await tester.tap(buttonWith(AppIconType.plus));
      await tester.pumpAndSettle();

      expect(find.byType(Menu), findsOneWidget);
    });

    testWidgets('renders correctly with a picture and a file', (tester) async {
      final directory = (await tester.runAsync(
        () => Directory.systemTemp.createTemp('staged_attachments'),
      ))!;
      addTearDown(() => directory.deleteSync(recursive: true));
      final path = '${directory.path}/picture.png';
      await tester.runAsync(() async {
        final recorder = ui.PictureRecorder();
        Canvas(recorder).drawRect(
          const Rect.fromLTWH(0, 0, 96, 64),
          Paint()..color = const Color(0xFF607D8B),
        );
        final image = await recorder.endRecording().toImage(96, 64);
        final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
        image.dispose();
        await File(path).writeAsBytes(bytes!.buffer.asUint8List());
      });
      final picture = UiStagedAttachment(
        attachmentId: 2.attachmentId(),
        path: path,
        filename: 'picture.png',
        contentType: 'image/png',
        size: BigInt.from(1024),
        isImage: true,
      );
      stage(attachments: [picture, staged]);

      await tester.pumpWidget(buildSubject());
      await tester.pump();
      // The thumbnail decodes from the file, off the fake clock.
      final thumbnail = find.descendant(
        of: find.byType(MessageInputMedia),
        matching: find.byWidgetPredicate(
          (widget) => widget is RawImage && widget.image != null,
        ),
      );
      for (var i = 0; i < 100 && thumbnail.evaluate().isEmpty; i++) {
        await tester.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 20)),
        );
        await tester.pump();
      }
      expect(thumbnail, findsOneWidget);

      await tester.enterText(find.byType(TextField), 'Look at this');
      await tester.pump(_draftDebounce);

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/composer_staged_attachments.png'),
      );
    });

    testWidgets('a loading link preview leaves attaching on', (tester) async {
      stage(linkPreview: const UiComposerLinkPreview.loading(url: _linkUrl));

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      await tester.tap(buttonWith(AppIconType.plus));
      await tester.pumpAndSettle();

      expect(find.byType(Menu), findsOneWidget);
    });
  });

  group('MessageComposer file drop', () {
    late Directory directory;

    setUp(() {
      directory = Directory.systemTemp.createTempSync('file_drop');
      addTearDown(() => directory.deleteSync(recursive: true));
      when(
        () => chatDetailsCubit.stageAttachment(
          any(),
          isTempFile: any(named: 'isTempFile'),
          pixels: any(named: 'pixels'),
        ),
      ).thenAnswer((_) async => null);
    });

    String createFile(String name) {
      final file = File('${directory.path}/$name')..writeAsStringSync(name);
      return file.path;
    }

    void verifyNothingStaged() => verifyNever(
      () => chatDetailsCubit.stageAttachment(
        any(),
        isTempFile: any(named: 'isTempFile'),
        pixels: any(named: 'pixels'),
      ),
    );

    /// Delivers a call from the plugin's native side, the way a drag does.
    Future<void> nativeCall(
      WidgetTester tester,
      String method, [
      Object? arguments,
    ]) => tester.binding.defaultBinaryMessenger.handlePlatformMessage(
      'desktop_drop',
      const StandardMethodCodec().encodeMethodCall(
        MethodCall(method, arguments),
      ),
      (_) {},
    );

    Future<void> dragOverChat(WidgetTester tester) {
      final center = tester.getCenter(find.byType(ChatScreenView));
      return nativeCall(tester, 'entered', [center.dx, center.dy]);
    }

    /// Drops the [arguments] of [method] on the middle of the chat.
    ///
    /// Staging reads the file system, which runs off the fake clock, while its
    /// continuations wait for a pump. Each round gives both a turn.
    Future<void> drop(
      WidgetTester tester, {
      String method = 'performOperation',
      required Object arguments,
    }) async {
      await tester.runAsync(() async {
        await dragOverChat(tester);
        await nativeCall(tester, method, arguments);
      });
      for (var i = 0; i < 10; i++) {
        await tester.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 20)),
        );
        await tester.pump();
      }
      await tester.pumpAndSettle();
    }

    testWidgets('shows the overlay while files are dragged over the chat', (
      tester,
    ) async {
      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      await dragOverChat(tester);
      await tester.pump();
      expect(find.text(loc.chatScreen_dropFiles), findsOneWidget);

      await nativeCall(tester, 'exited');
      await tester.pump();
      expect(find.text(loc.chatScreen_dropFiles), findsNothing);
    }, variant: desktopPlatform);

    testWidgets('stages the dropped files in order and skips folders', (
      tester,
    ) async {
      final first = createFile('notes.txt');
      final folder = Directory('${directory.path}/photos')..createSync();
      final second = createFile('report.pdf');

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();
      await drop(tester, arguments: [first, folder.path, second]);

      expect(find.text(loc.chatScreen_dropFiles), findsNothing);
      verifyInOrder([
        () => chatDetailsCubit.stageAttachment(first, isTempFile: false),
        () => chatDetailsCubit.stageAttachment(second, isTempFile: false),
      ]);
      verifyNever(
        () => chatDetailsCubit.stageAttachment(
          folder.path,
          isTempFile: any(named: 'isTempFile'),
          pixels: any(named: 'pixels'),
        ),
      );
    }, variant: desktopPlatform);

    testWidgets('hands a promised file to the cubit as a temp file', (
      tester,
    ) async {
      final promised = createFile('mail_attachment.pdf');

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();
      await drop(
        tester,
        method: 'performOperation_macos',
        arguments: [
          {'path': promised, 'isDirectory': false, 'fromPromise': true},
        ],
      );

      verify(() => chatDetailsCubit.stageAttachment(promised, isTempFile: true))
          .called(1);
    }, variant: desktopPlatform);

    testWidgets('refuses a drop over the limit and deletes promised files', (
      tester,
    ) async {
      when(() => chatDetailsCubit.state).thenReturn(
        ChatDetailsState(
          chat: _chat,
          members: _members,
          stagedAttachments: _stagedPdfs(9),
        ),
      );
      final local = createFile('notes.txt');
      final promised = createFile('mail_attachment.pdf');

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();
      await drop(
        tester,
        method: 'performOperation_macos',
        arguments: [
          {'path': local, 'isDirectory': false, 'fromPromise': false},
          {'path': promised, 'isDirectory': false, 'fromPromise': true},
        ],
      );

      expect(
        find.text(loc.composer_error_attachment_limit(10)),
        findsOneWidget,
      );
      verifyNothingStaged();
      expect(File(local).existsSync(), isTrue);
      expect(File(promised).existsSync(), isFalse);
    }, variant: desktopPlatform);

    testWidgets('ignores files dragged over a message being edited', (
      tester,
    ) async {
      when(() => chatDetailsCubit.state).thenReturn(
        ChatDetailsState(chat: _chatWithDraft(_editDraft), members: _members),
      );
      final file = createFile('notes.txt');

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      await dragOverChat(tester);
      await tester.pump();
      expect(find.text(loc.chatScreen_dropFiles), findsNothing);

      await drop(tester, arguments: [file]);
      verifyNothingStaged();
    }, variant: desktopPlatform);

    testWidgets('ignores files dragged while a dialog covers the chat', (
      tester,
    ) async {
      final file = createFile('notes.txt');

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();
      final context = tester.element(find.byType(ChatScreenView));
      unawaited(
        showDialog<void>(
          context: context,
          builder: (_) => const SizedBox.square(dimension: 100),
        ),
      );
      await tester.pumpAndSettle();

      await dragOverChat(tester);
      await tester.pump();
      expect(find.text(loc.chatScreen_dropFiles), findsNothing);

      await drop(tester, arguments: [file]);
      verifyNothingStaged();
    }, variant: desktopPlatform);

    testWidgets('renders the overlay over the chat', (tester) async {
      sizeView(tester, desktopViewSize);
      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      await dragOverChat(tester);
      await tester.pump();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/composer_file_drop_overlay.png'),
      );
    }, variant: desktopPlatform);

    testWidgets('hides the overlay when a dialog opens mid-drag', (
      tester,
    ) async {
      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      await dragOverChat(tester);
      await tester.pump();
      expect(find.text(loc.chatScreen_dropFiles), findsOneWidget);

      final context = tester.element(find.byType(ChatScreenView));
      unawaited(
        showDialog<void>(
          context: context,
          builder: (_) => const SizedBox.square(dimension: 100),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text(loc.chatScreen_dropFiles), findsNothing);
    }, variant: desktopPlatform);

    testWidgets('hides the overlay when an edit starts mid-drag', (
      tester,
    ) async {
      final states = StreamController<ChatDetailsState>();
      addTearDown(states.close);
      whenListen(
        chatDetailsCubit,
        states.stream,
        initialState: ChatDetailsState(chat: _chat, members: _members),
      );

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();

      await dragOverChat(tester);
      await tester.pump();
      expect(find.text(loc.chatScreen_dropFiles), findsOneWidget);

      states.add(
        ChatDetailsState(chat: _chatWithDraft(_editDraft), members: _members),
      );
      await tester.pumpAndSettle();

      expect(find.text(loc.chatScreen_dropFiles), findsNothing);
    }, variant: desktopPlatform);

    testWidgets('deletes a promised folder it skips', (tester) async {
      final promised = createFile('mail_attachment.pdf');
      final folder = Directory('${directory.path}/album')..createSync();
      File('${folder.path}/photo.jpg').writeAsStringSync('photo');

      await tester.pumpWidget(buildSubject());
      await tester.pumpAndSettle();
      await drop(
        tester,
        method: 'performOperation_macos',
        arguments: [
          {'path': promised, 'isDirectory': false, 'fromPromise': true},
          {'path': folder.path, 'isDirectory': true, 'fromPromise': true},
        ],
      );

      verify(() => chatDetailsCubit.stageAttachment(promised, isTempFile: true))
          .called(1);
      expect(File(promised).existsSync(), isTrue);
      expect(folder.existsSync(), isFalse);
    }, variant: desktopPlatform);
  });

  group('MessageComposer attach menu', () {
    testWidgets('keeps the keyboard up when opened', (tester) async {
      await tester.pumpWidget(buildSubject());
      await tester.pump();

      await tester.showKeyboard(find.byType(TextField));
      raiseKeyboard(tester, 336);
      await tester.pumpAndSettle();

      await tester.tap(buttonWith(AppIconType.plus));
      await tester.pumpAndSettle();

      expect(find.byType(Menu), findsOneWidget);
      expect(tester.testTextInput.isVisible, isTrue);
    });
  });

  group('MessageComposer reply quote', () {
    testWidgets('names a mention of a member by the local display name', (
      tester,
    ) async {
      final draft = UiMessageDraft(
        message: '',
        previewText: '',
        inReplyTo: (
          UiMimiId(field0: U8Array32(Uint8List(32))),
          UiInReplyToMessage.resolved(
            messageId: 1.messageId(),
            sender: 2.userId(),
            mimiContent: UiMimiContent(
              topicId: Uint8List(0),
              attachments: [],
              preview: [
                const PreviewPart.text('Hi '),
                PreviewPart.mention(userId: 3.userId(), hint: '@Mallory'),
                const PreviewPart.text(' and '),
                PreviewPart.mention(userId: 9.userId(), hint: '@Carol'),
              ],
            ),
            mentions: [3.userId()],
          ),
        ),
        updatedAt: DateTime.parse('2023-01-01T00:00:00.000Z'),
        isCommitted: true,
      );
      when(() => chatDetailsCubit.state).thenReturn(
        ChatDetailsState(chat: _chatWithDraft(draft), members: _members),
      );

      await tester.pumpWidget(buildSubject());
      await tester.pump();

      expect(
        find.descendant(
          of: find.byType(MessageInputQuote),
          matching: find.text('Hi @Eve and @Carol'),
        ),
        findsOneWidget,
      );
    });
  });

  group('MessageComposer keyboard image paste', () {
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    late Directory tempDir;
    late Completer<void> staged;

    setUp(() {
      tempDir = Directory.systemTemp.createTempSync('composer_paste_test');
      when(() => chatDetailsCubit.newStagedPath(any()))
          .thenAnswer((invocation) {
            final ext = invocation.positionalArguments.single as String;
            return '${tempDir.path}/pasted.$ext';
          });
      initMethodChannel(
        StreamController<ChatId>().sink,
        StreamController<ShareHandoff>().sink,
        StreamController<String>().sink,
      );
      staged = Completer();
      when(
        () => chatDetailsCubit.stageAttachment(
          any(),
          isTempFile: any(named: 'isTempFile'),
          pixels: any(named: 'pixels'),
        ),
      ).thenAnswer((_) async {
        staged.complete();
        return null;
      });
    });

    tearDown(() {
      platform.setMethodCallHandler(null);
      tempDir.deleteSync(recursive: true);
    });

    // Sends what the iOS side sends when the keyboard pastes an image, then
    // gives the composer time to write the image to disk and stage it.
    Future<void> pasteFromKeyboard(
      WidgetTester tester, {
      List<int> bytes = const [1, 2, 3],
      String? mimeType = 'image/png',
    }) async {
      final message = const StandardMethodCodec().encodeMethodCall(
        MethodCall('pastedImage', {
          'bytes': Uint8List.fromList(bytes),
          'mimeType': ?mimeType,
        }),
      );
      await tester.runAsync(
        () => messenger.handlePlatformMessage(platform.name, message, (_) {}),
      );
      for (var i = 0; i < 10 && !staged.isCompleted; i++) {
        await tester.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 10)),
        );
        await tester.pump();
      }
    }

    void verifyNothingStaged() {
      verifyNever(
        () => chatDetailsCubit.stageAttachment(
          any(),
          isTempFile: any(named: 'isTempFile'),
          pixels: any(named: 'pixels'),
        ),
      );
    }

    testWidgets('stages the image when the composer has focus', (tester) async {
      await tester.pumpWidget(buildSubject());
      await tester.pump();
      await tester.showKeyboard(find.byType(TextField));

      await pasteFromKeyboard(tester);

      final path =
          verify(
                () => chatDetailsCubit.stageAttachment(
                  captureAny(),
                  isTempFile: true,
                  pixels: any(named: 'pixels'),
                ),
              ).captured.single
              as String;
      expect(path, endsWith('.png'));
      expect(File(path).readAsBytesSync(), [1, 2, 3]);
    });

    testWidgets('ignores the paste when the composer has no focus', (
      tester,
    ) async {
      await tester.pumpWidget(buildSubject());
      await tester.pump();

      await pasteFromKeyboard(tester);

      verifyNothingStaged();
    });

    testWidgets('ignores a paste without a mime type', (tester) async {
      await tester.pumpWidget(buildSubject());
      await tester.pump();
      await tester.showKeyboard(find.byType(TextField));

      await pasteFromKeyboard(tester, mimeType: null);

      verifyNothingStaged();
    });

    testWidgets('ignores a paste without bytes', (tester) async {
      await tester.pumpWidget(buildSubject());
      await tester.pump();
      await tester.showKeyboard(find.byType(TextField));

      await pasteFromKeyboard(tester, bytes: const []);

      verifyNothingStaged();
    });
  });
}
