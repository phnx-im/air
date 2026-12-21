// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:typed_data';

import 'package:air/core/core.dart';
import 'package:air/ds/components/transfer_badge/transfer_badge.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/features/chat/chat_details_cubit.dart';
import 'package:air/features/message_list/attachment_message_bubble.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/l10n/l10n.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:mocktail/mocktail.dart';

import '../../helpers.dart';
import '../../mocks.dart';

const _blurhashes = [
  'LEHLk~WB2yk8pyo0adR*.7kCMdnj',
  'L6PZfSi_.AyE_3t7t7R**0o#DgR4',
  'LKO2?U%2Tw=w]~RBVZRi};RPxuwH',
  'LGF5]+Yk^6#M@-5c,1J5@[or[Q6.',
];

UiAttachment _photo(
  int id, {
  int width = 1600,
  int height = 1200,
  bool isAnimated = false,
}) => UiAttachment(
  attachmentId: id.attachmentId(),
  filename: isAnimated ? 'animation$id.gif' : 'photo$id.jpg',
  contentType: isAnimated ? 'image/gif' : 'image/jpeg',
  size: 2 * 1024 * 1024,
  imageMetadata: UiImageMetadata(
    blurhash: _blurhashes[id % _blurhashes.length],
    width: width,
    height: height,
    isAnimated: isAnimated,
  ),
);

UiAttachment _file(int id, {String? filename}) => UiAttachment(
  attachmentId: id.attachmentId(),
  filename: filename ?? 'document$id.pdf',
  contentType: 'application/pdf',
  size: 240 * 1024 * id,
);

List<UiAttachment> _photos(int count, {int from = 1}) => [
  for (var i = 0; i < count; i++) _photo(from + i),
];

List<UiAttachment> _files(int count, {int from = 101}) => [
  for (var i = 0; i < count; i++) _file(from + i),
];

void main() {
  setUpAll(() {
    registerFallbackValue(0.attachmentId());
  });

  late MockAttachmentsRepository attachmentsRepository;
  late MockChatDetailsCubit chatDetailsCubit;
  late MockUserSettingsCubit userSettingsCubit;

  setUp(() {
    attachmentsRepository = MockAttachmentsRepository();
    chatDetailsCubit = MockChatDetailsCubit();
    userSettingsCubit = MockUserSettingsCubit();

    when(() => userSettingsCubit.state).thenReturn(const UserSettings());
    when(
      () => attachmentsRepository.statusStream(
        attachmentId: any(named: 'attachmentId'),
      ),
    ).thenAnswer((_) => Stream.value(const UiAttachmentStatus.completed()));
    when(
      () => attachmentsRepository.loadThumbnail(
        attachmentId: any(named: 'attachmentId'),
        retryDownloadIfFailed: any(named: 'retryDownloadIfFailed'),
      ),
    ).thenAnswer((_) async => null);
    // GIFs keep showing their blurhash.
    when(
      () => attachmentsRepository.loadImageAttachment(
        attachmentId: any(named: 'attachmentId'),
        retryDownloadIfFailed: any(named: 'retryDownloadIfFailed'),
      ),
    ).thenAnswer((_) => Completer<Uint8List>().future);
  });

  /// Lays out one bubble per case side by side.
  Widget buildSubject(List<_Case> cases) =>
      RepositoryProvider<AttachmentsRepository>.value(
        value: attachmentsRepository,
        child: MultiBlocProvider(
          providers: [
            BlocProvider<ChatDetailsCubit>.value(value: chatDetailsCubit),
            BlocProvider<UserSettingsCubit>.value(value: userSettingsCubit),
          ],
          child: Builder(
            builder: (context) => MaterialApp(
              debugShowCheckedModeBanner: false,
              theme: testThemeData(MediaQuery.platformBrightnessOf(context)),
              localizationsDelegates: appLocalizationsDelegates,
              home: Scaffold(
                body: Align(
                  alignment: Alignment.topLeft,
                  child: RepaintBoundary(
                    key: const ValueKey('bubbles'),
                    child: Padding(
                      padding: const EdgeInsets.all(S.s16),
                      child: Wrap(
                        spacing: S.s16,
                        runSpacing: S.s16,
                        children: [
                          for (final c in cases)
                            AttachmentMessageBubble(
                              attachments: c.attachments,
                              isSender: c.isSender,
                              maxWidth: 360,
                              caption: switch (c.caption) {
                                final caption? => Builder(
                                  builder: (context) => Text(
                                    caption,
                                    style: typeScale.body.regular.style(
                                      color: SemanticPalette.of(context)
                                          .text
                                          .primary,
                                    ),
                                  ),
                                ),
                                null => null,
                              },
                            ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      );

  Future<void> expectGolden(
    WidgetTester tester,
    List<_Case> cases,
    String name, {
    required Size size,
  }) async {
    sizeView(tester, size);
    await tester.pumpWidget(buildSubject(cases));
    await tester.pumpAndSettle();
    await expectLater(
      find.byKey(const ValueKey('bubbles')),
      matchesGoldenFile('goldens/attachment_message_bubble_$name.png'),
    );
  }

  group('AttachmentMessageBubble', () {
    testWidgets('renders single pictures and files', (tester) async {
      await expectGolden(
        tester,
        [
          (attachments: _files(1), caption: null, isSender: true),
          (attachments: _files(1), caption: 'The contract', isSender: true),
          (attachments: _photos(1), caption: null, isSender: true),
          (
            attachments: [_photo(1), _file(101)],
            caption: null,
            isSender: false,
          ),
          (
            attachments: [
              _photo(1, width: 900, height: 1800),
              _file(101, filename: 'a_very_long_filename_which_overflows.pdf'),
              ..._files(5, from: 102),
            ],
            caption: null,
            isSender: true,
          ),
        ],
        'single',
        size: const Size(1400, 1200),
      );
    });

    testWidgets('renders grids', (tester) async {
      await expectGolden(
        tester,
        [
          (
            attachments: _photos(3),
            caption: 'Our trip to the lake',
            isSender: true,
          ),
          (
            attachments: [..._photos(2), ..._files(1)],
            caption: null,
            isSender: true,
          ),
          (
            attachments: [..._photos(4), ..._files(2)],
            caption: 'Photos and the tickets',
            isSender: true,
          ),
          (
            attachments: [
              _photo(1),
              _photo(2, width: 480, height: 270, isAnimated: true),
              _photo(3),
            ],
            caption: null,
            isSender: true,
          ),
          (attachments: _photos(7), caption: null, isSender: true),
        ],
        'grid',
        size: const Size(1200, 900),
      );
    });

    // An own message on a linked device downloads its attachments.
    testWidgets(
      'offers a download for own attachments that failed to download',
      (tester) async {
        when(
          () => attachmentsRepository.statusStream(
            attachmentId: any(named: 'attachmentId'),
          ),
        ).thenAnswer(
          (_) => Stream.value(const UiAttachmentStatus.downloadFailed()),
        );
        when(
          () => attachmentsRepository.downloadAttachment(
            attachmentId: any(named: 'attachmentId'),
          ),
        ).thenAnswer((_) async {});

        await tester.pumpWidget(
          buildSubject([
            (
              attachments: [_photo(1), _file(101)],
              caption: null,
              isSender: true,
            ),
          ]),
        );
        await tester.pumpAndSettle();

        final badges = find.byType(TransferBadge);
        expect(
          [
            for (final badge in tester.widgetList<TransferBadge>(badges))
              badge.status.phase,
          ],
          [TransferPhase.downloadFailed, TransferPhase.downloadFailed],
        );

        await tester.tap(badges.first);
        await tester.pumpAndSettle();
        verify(
          () => attachmentsRepository.downloadAttachment(
            attachmentId: 1.attachmentId(),
          ),
        ).called(1);
      },
    );
  });
}

typedef _Case = ({
  List<UiAttachment> attachments,
  String? caption,
  bool isSender,
});
