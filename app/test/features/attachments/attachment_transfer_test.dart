// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/core/core.dart';
import 'package:air/ds/components/transfer_badge/transfer_badge.dart';
import 'package:air/features/attachments/attachment_transfer.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../helpers.dart';

UiAttachment _picture(int id, {int size = 100}) => UiAttachment(
  attachmentId: id.attachmentId(),
  filename: 'p$id.png',
  contentType: 'image/png',
  size: size,
  imageMetadata: const UiImageMetadata(width: 10, height: 10),
);

UiAttachmentStatus _progress(int loaded) =>
    UiAttachmentStatus.progress(BigInt.from(loaded));

const _pending = UiAttachmentStatus.pending();
const _failed = UiAttachmentStatus.failed();
const _notFound = UiAttachmentStatus.notFound();
const _completed = UiAttachmentStatus.completed();

void main() {
  group('transferStatusOf', () {
    TransferStatus? of(UiAttachmentStatus? status, {required bool isSender}) =>
        transferStatusOf(status, isSender: isSender, size: 200);

    test('is null when done or unknown', () {
      expect(of(null, isSender: true), isNull);
      expect(of(_completed, isSender: true), isNull);
      expect(of(_completed, isSender: false), isNull);
    });

    test('maps progress to the direction with its fraction', () {
      expect(
        of(_progress(50), isSender: true),
        const TransferStatus(TransferPhase.uploading, progress: 0.25),
      );
      expect(
        of(_progress(150), isSender: false),
        const TransferStatus(TransferPhase.downloading, progress: 0.75),
      );
    });

    test('clamps progress and survives a zero size', () {
      expect(
        transferStatusOf(_progress(500), isSender: true, size: 200)!.progress,
        1.0,
      );
      expect(
        transferStatusOf(_progress(5), isSender: true, size: 0)!.progress,
        0.0,
      );
    });

    test('pending and failed are a failed upload for the sender', () {
      expect(of(_pending, isSender: true)!.phase, TransferPhase.uploadFailed);
      expect(of(_failed, isSender: true)!.phase, TransferPhase.uploadFailed);
    });

    test('pending and failed are a missing download for the receiver', () {
      expect(of(_pending, isSender: false)!.phase, TransferPhase.notDownloaded);
      expect(of(_failed, isSender: false)!.phase, TransferPhase.downloadFailed);
    });

    test('not found is expired', () {
      expect(of(_notFound, isSender: true)!.phase, TransferPhase.expired);
      expect(of(_notFound, isSender: false)!.phase, TransferPhase.expired);
    });
  });

  group('gridTransferOf', () {
    final pictures = [_picture(1), _picture(2), _picture(3)];

    ({TransferStatus? status, List<AttachmentId> ids}) grid(
      List<UiAttachmentStatus?> statuses, {
      bool isSender = true,
      List<UiAttachment>? attachments,
    }) {
      final list = attachments ?? pictures;
      return gridTransferOf(list, {
        for (final (i, s) in statuses.indexed) list[i].attachmentId: ?s,
      }, isSender: isSender);
    }

    test('uploads win, progress counts completed ones in full', () {
      final result = grid([_completed, _progress(50), _failed]);
      expect(
        result.status,
        const TransferStatus(TransferPhase.uploading, progress: 0.75),
      );
      expect(result.ids, [2.attachmentId()]);
    });

    test('progress weighs by size', () {
      final result = grid(
        [_progress(100), _progress(0)],
        attachments: [_picture(1, size: 100), _picture(2, size: 300)],
      );
      expect(result.status!.progress, 0.25);
      expect(result.ids, [1.attachmentId(), 2.attachmentId()]);
    });

    test('downloads come next', () {
      final result = grid([
        _progress(20),
        _pending,
        _completed,
      ], isSender: false);
      expect(result.status!.phase, TransferPhase.downloading);
      expect(result.status!.progress, closeTo(120 / 200, 1e-9));
      expect(result.ids, [1.attachmentId()]);
    });

    test('missing pictures get one download button', () {
      final result = grid([_pending, _failed, _completed], isSender: false);
      expect(result.status, const TransferStatus(TransferPhase.notDownloaded));
      expect(result.ids, [1.attachmentId(), 2.attachmentId()]);
    });

    test('only failed downloads show as failed', () {
      final result = grid([_failed, _failed, _completed], isSender: false);
      expect(result.status, const TransferStatus(TransferPhase.downloadFailed));
    });

    test('everything expired shows one alert', () {
      final result = grid([_notFound, _notFound, _notFound]);
      expect(result.status, const TransferStatus(TransferPhase.expired));
    });

    test('one expired among others leaves it to the cells', () {
      final result = grid([_notFound, _completed, _completed]);
      expect(result.status, isNull);
      expect(result.ids, isEmpty);
    });

    test('a failed upload alone leaves it to the cells', () {
      final result = grid([_failed, _completed, _completed]);
      expect(result.status, isNull);
    });

    test('nothing to show when done or unknown', () {
      expect(grid([_completed, _completed, _completed]).status, isNull);
      expect(grid([null, null, null]).status, isNull);
    });

    test('a single picture follows the same rules', () {
      final result = grid(
        [_progress(10)],
        attachments: [_picture(1)],
        isSender: false,
      );
      expect(
        result.status,
        const TransferStatus(TransferPhase.downloading, progress: 0.1),
      );
    });
  });
}
