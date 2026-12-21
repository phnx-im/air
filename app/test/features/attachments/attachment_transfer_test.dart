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

UiAttachmentStatus _downloading(int loaded) =>
    UiAttachmentStatus.downloading(BigInt.from(loaded));
UiAttachmentStatus _uploading(int loaded) =>
    UiAttachmentStatus.uploading(BigInt.from(loaded));

const _pending = UiAttachmentStatus.pending();
const _downloadFailed = UiAttachmentStatus.downloadFailed();
const _uploadFailed = UiAttachmentStatus.uploadFailed();
const _notFound = UiAttachmentStatus.notFound();
const _completed = UiAttachmentStatus.completed();

void main() {
  group('transferStatusOf', () {
    TransferStatus? of(UiAttachmentStatus? status) =>
        transferStatusOf(status, size: 200);

    test('is null when done or unknown', () {
      expect(of(null), isNull);
      expect(of(_completed), isNull);
    });

    test('maps progress to its direction with its fraction', () {
      expect(
        of(_uploading(50)),
        const TransferStatus(TransferPhase.uploading, progress: 0.25),
      );
      expect(
        of(_downloading(150)),
        const TransferStatus(TransferPhase.downloading, progress: 0.75),
      );
    });

    test('clamps progress and survives a zero size', () {
      expect(transferStatusOf(_uploading(500), size: 200)!.progress, 1.0);
      expect(transferStatusOf(_downloading(5), size: 0)!.progress, 0.0);
    });

    test('pending is a missing download', () {
      expect(of(_pending)!.phase, TransferPhase.notDownloaded);
    });

    test('failures keep their direction', () {
      expect(of(_downloadFailed)!.phase, TransferPhase.downloadFailed);
      expect(of(_uploadFailed)!.phase, TransferPhase.uploadFailed);
    });

    test('not found is expired', () {
      expect(of(_notFound)!.phase, TransferPhase.expired);
    });
  });

  group('gridTransferOf', () {
    final pictures = [_picture(1), _picture(2), _picture(3)];

    ({TransferStatus? status, List<AttachmentId> ids}) grid(
      List<UiAttachmentStatus?> statuses, {
      List<UiAttachment>? attachments,
    }) {
      final list = attachments ?? pictures;
      return gridTransferOf(list, {
        for (final (i, s) in statuses.indexed) list[i].attachmentId: ?s,
      });
    }

    test('uploads win, progress counts completed ones in full', () {
      final result = grid([_completed, _uploading(50), _uploadFailed]);
      expect(
        result.status,
        const TransferStatus(TransferPhase.uploading, progress: 0.75),
      );
      expect(result.ids, [2.attachmentId()]);
    });

    test('progress weighs by size', () {
      final result = grid(
        [_uploading(100), _uploading(0)],
        attachments: [_picture(1, size: 100), _picture(2, size: 300)],
      );
      expect(result.status!.progress, 0.25);
      expect(result.ids, [1.attachmentId(), 2.attachmentId()]);
    });

    test('downloads come next', () {
      final result = grid([_downloading(20), _pending, _completed]);
      expect(result.status!.phase, TransferPhase.downloading);
      expect(result.status!.progress, closeTo(120 / 200, 1e-9));
      expect(result.ids, [1.attachmentId()]);
    });

    test('missing pictures get one download button', () {
      final result = grid([_pending, _downloadFailed, _completed]);
      expect(result.status, const TransferStatus(TransferPhase.notDownloaded));
      expect(result.ids, [1.attachmentId(), 2.attachmentId()]);
    });

    test('only failed downloads show as failed', () {
      final result = grid([_downloadFailed, _downloadFailed, _completed]);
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
      final result = grid([_uploadFailed, _completed, _completed]);
      expect(result.status, isNull);
    });

    test('nothing to show when done or unknown', () {
      expect(grid([_completed, _completed, _completed]).status, isNull);
      expect(grid([null, null, null]).status, isNull);
    });

    test('a single picture follows the same rules', () {
      final result = grid([_downloading(10)], attachments: [_picture(1)]);
      expect(
        result.status,
        const TransferStatus(TransferPhase.downloading, progress: 0.1),
      );
    });
  });
}
