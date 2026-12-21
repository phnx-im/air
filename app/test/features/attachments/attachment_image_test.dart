// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/components/transfer_badge/transfer_badge.dart';
import 'package:air/features/attachments/attachment_image.dart';
import 'package:air/core/core.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';

import '../../helpers.dart';
import '../../mocks.dart';

const physicalSize = Size(1000, 2800);

final file = UiAttachment(
  attachmentId: 42.attachmentId(),
  filename: 'example.png',
  contentType: 'image/png',
  size: 10 * 1024 * 1024,
  imageMetadata: const UiImageMetadata(
    blurhash: "LEHLk~WB2yk8pyo0adR*.7kCMdnj",
    width: 100,
    height: 50,
  ),
);

Map<AttachmentId, UiAttachmentStatus> testStatuses = {
  1.attachmentId(): const UiAttachmentStatus.pending(),
  2.attachmentId(): UiAttachmentStatus.downloading(
    BigInt.from(7 * 1024 * 1024),
  ),
  3.attachmentId(): const UiAttachmentStatus.downloadFailed(),
  4.attachmentId(): const UiAttachmentStatus.notFound(),
  5.attachmentId(): const UiAttachmentStatus.completed(),
  6.attachmentId(): UiAttachmentStatus.uploading(BigInt.from(7 * 1024 * 1024)),
  7.attachmentId(): const UiAttachmentStatus.uploadFailed(),
};

final _downloadIds = [1, 2, 3, 4, 5];
final _uploadIds = [6, 7, 4, 5];

class _ImageTestBubble extends StatelessWidget {
  const _ImageTestBubble({required this.attachmentId});

  final AttachmentId attachmentId;

  @override
  Widget build(BuildContext context) {
    return ClipRRect(
      borderRadius: BorderRadius.circular(CornerRadius.px20),
      child: Container(
        constraints: const BoxConstraints(maxHeight: 300, maxWidth: 300),
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(CornerRadius.px20),
        ),
        child: AttachmentImage(
          attachment: file.copyWith(attachmentId: attachmentId),
          imageMetadata: file.imageMetadata!,
          fit: .cover,
        ),
      ),
    );
  }
}

void main() {
  setUpAll(() {
    registerFallbackValue(0.attachmentId());
  });

  late MockAttachmentsRepository attachmentsRepository;

  setUp(() async {
    attachmentsRepository = MockAttachmentsRepository();
    when(
      () => attachmentsRepository.statusStream(
        attachmentId: any(named: 'attachmentId'),
      ),
    ).thenAnswer(
      (invocation) => Stream.value(
        testStatuses[invocation.namedArguments[#attachmentId] as AttachmentId]!,
      ),
    );
  });

  Widget buildSubject({required List<int> ids}) => Builder(
    builder: (context) {
      return RepositoryProvider<AttachmentsRepository>.value(
        value: attachmentsRepository,
        child: MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: testThemeData(MediaQuery.platformBrightnessOf(context)),
          localizationsDelegates: appLocalizationsDelegates,
          home: Scaffold(
            body: Padding(
              padding: const EdgeInsets.all(S.s16),
              child: SizedBox(
                width: double.infinity,
                child: Column(
                  spacing: S.s16,
                  crossAxisAlignment: .center,
                  children: [
                    for (final id in ids) ...[
                      Text(switch (testStatuses[id.attachmentId()]!) {
                        UiAttachmentStatus_Pending() => "Pending",
                        UiAttachmentStatus_Downloading() ||
                        UiAttachmentStatus_Uploading() => "Progress",
                        UiAttachmentStatus_Completed() => "Completed",
                        UiAttachmentStatus_DownloadFailed() ||
                        UiAttachmentStatus_UploadFailed() => "Failed",
                        UiAttachmentStatus_NotFound() => "Not Found",
                      }),
                      _ImageTestBubble(attachmentId: id.attachmentId()),
                    ],
                  ],
                ),
              ),
            ),
          ),
        ),
      );
    },
  );

  group('AttachmentImage Upload', () {
    testWidgets('renders correctly', (tester) async {
      tester.platformDispatcher.views.first.physicalSize = physicalSize;
      addTearDown(() {
        tester.platformDispatcher.views.first.resetPhysicalSize();
      });

      await tester.pumpWidget(buildSubject(ids: _uploadIds));
      await tester.pumpAndSettle();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/attachment_upload_image.png'),
      );
    });

    testWidgets('renders correctly (dark mode)', (tester) async {
      tester.platformDispatcher.views.first.physicalSize = physicalSize;
      tester.platformDispatcher.platformBrightnessTestValue = .dark;
      addTearDown(() {
        tester.platformDispatcher.views.first.resetPhysicalSize();
        tester.platformDispatcher.clearPlatformBrightnessTestValue();
      });

      await tester.pumpWidget(buildSubject(ids: _uploadIds));
      await tester.pumpAndSettle();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/attachment_image_upload_dark_mode.png'),
      );
    });
  });

  group('AttachmentImage Download', () {
    testWidgets('renders correctly', (tester) async {
      tester.platformDispatcher.views.first.physicalSize = physicalSize;
      addTearDown(() {
        tester.platformDispatcher.views.first.resetPhysicalSize();
      });

      await tester.pumpWidget(buildSubject(ids: _downloadIds));
      await tester.pumpAndSettle();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/attachment_image_download.png'),
      );
    });

    testWidgets('renders correctly (dark mode)', (tester) async {
      tester.platformDispatcher.views.first.physicalSize = physicalSize;
      tester.platformDispatcher.platformBrightnessTestValue = .dark;
      addTearDown(() {
        tester.platformDispatcher.views.first.resetPhysicalSize();
        tester.platformDispatcher.clearPlatformBrightnessTestValue();
      });

      await tester.pumpWidget(buildSubject(ids: _downloadIds));
      await tester.pumpAndSettle();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/attachment_image_download_dark_mode.png'),
      );
    });
  });
  group('AttachmentImage tap', () {
    Future<void> pumpImage(
      WidgetTester tester, {
      required VoidCallback onHostTap,
      void Function(ImageProvider thumbnail)? onTap,
    }) async {
      when(
        () => attachmentsRepository.loadThumbnail(
          attachmentId: any(named: 'attachmentId'),
          retryDownloadIfFailed: any(named: 'retryDownloadIfFailed'),
        ),
      ).thenAnswer((_) async => null);
      await tester.pumpWidget(
        RepositoryProvider<AttachmentsRepository>.value(
          value: attachmentsRepository,
          child: MaterialApp(
            localizationsDelegates: appLocalizationsDelegates,
            home: Scaffold(
              body: GestureDetector(
                onTap: onHostTap,
                child: SizedBox(
                  width: 200,
                  height: 100,
                  child: AttachmentImage(
                    attachment: file.copyWith(attachmentId: 5.attachmentId()),
                    imageMetadata: file.imageMetadata!.copyWith(
                      isAnimated: false,
                    ),
                    fit: .cover,
                    showTransfer: false,
                    onTap: onTap,
                  ),
                ),
              ),
            ),
          ),
        ),
      );
      await tester.pump();
    }

    testWidgets('is left to the host without a handler', (tester) async {
      var hostTaps = 0;
      await pumpImage(tester, onHostTap: () => hostTaps++);
      await tester.tap(find.byType(AttachmentImage));
      expect(hostTaps, 1);
    });

    testWidgets('is taken by the handler', (tester) async {
      var hostTaps = 0;
      var imageTaps = 0;
      await pumpImage(
        tester,
        onHostTap: () => hostTaps++,
        onTap: (_) => imageTaps++,
      );
      await tester.tap(find.byType(AttachmentImage));
      expect(imageTaps, 1);
      expect(hostTaps, 0);
    });
  });

  group('AttachmentImage transfer badge', () {
    Future<void> pumpImage(
      WidgetTester tester, {
      required AttachmentId attachmentId,
      bool showTransfer = true,
    }) async {
      when(
        () => attachmentsRepository.loadThumbnail(
          attachmentId: any(named: 'attachmentId'),
          retryDownloadIfFailed: any(named: 'retryDownloadIfFailed'),
        ),
      ).thenAnswer((_) async => null);
      await tester.pumpWidget(
        RepositoryProvider<AttachmentsRepository>.value(
          value: attachmentsRepository,
          child: MaterialApp(
            localizationsDelegates: appLocalizationsDelegates,
            home: Scaffold(
              body: SizedBox(
                width: 200,
                height: 100,
                child: AttachmentImage(
                  attachment: file.copyWith(attachmentId: attachmentId),
                  imageMetadata: file.imageMetadata!.copyWith(
                    isAnimated: false,
                  ),
                  fit: .cover,
                  showTransfer: showTransfer,
                ),
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
    }

    TransferPhase? phaseShown(WidgetTester tester) {
      final badges = tester.widgetList<TransferBadge>(
        find.byType(TransferBadge),
      );
      return badges.isEmpty ? null : badges.single.status.phase;
    }

    final expected = {
      1: TransferPhase.notDownloaded,
      2: TransferPhase.downloading,
      3: TransferPhase.downloadFailed,
      4: TransferPhase.expired,
      5: null,
      6: TransferPhase.uploading,
      7: TransferPhase.uploadFailed,
    };

    for (final MapEntry(key: id, value: phase) in expected.entries) {
      testWidgets('shows $phase for status $id', (tester) async {
        await pumpImage(tester, attachmentId: id.attachmentId());
        expect(phaseShown(tester), phase);
      });
    }

    testWidgets('is hidden without showTransfer', (tester) async {
      await pumpImage(
        tester,
        attachmentId: 2.attachmentId(),
        showTransfer: false,
      );
      expect(find.byType(TransferBadge), findsNothing);
    });

    testWidgets('cancels a transfer in flight', (tester) async {
      when(
        () => attachmentsRepository.cancel(
          attachmentId: any(named: 'attachmentId'),
        ),
      ).thenAnswer((_) async {});
      await pumpImage(tester, attachmentId: 2.attachmentId());

      await tester.tap(find.byType(TransferBadge));
      await tester.pumpAndSettle();

      verify(() => attachmentsRepository.cancel(attachmentId: 2.attachmentId()))
          .called(1);
    });

    testWidgets('downloads a missing picture', (tester) async {
      when(
        () => attachmentsRepository.downloadAttachment(
          attachmentId: any(named: 'attachmentId'),
        ),
      ).thenAnswer((_) async {});
      await pumpImage(tester, attachmentId: 3.attachmentId());

      await tester.tap(find.byType(TransferBadge));
      await tester.pumpAndSettle();

      verify(
        () => attachmentsRepository.downloadAttachment(
          attachmentId: 3.attachmentId(),
        ),
      ).called(1);
      // Subscribed again once the download is registered.
      verify(
        () =>
            attachmentsRepository.statusStream(attachmentId: 3.attachmentId()),
      ).called(2);
    });
  });
}
