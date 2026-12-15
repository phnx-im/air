// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:air/core/core.dart';
import 'package:air/ds/components/transfer_badge/transfer_badge.dart';
import 'package:air/features/attachments/held_message_scope.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:logging/logging.dart';

final _log = Logger('AttachmentTransfer');

/// The badge state of an attachment with [status], null once it is done.
///
/// For the sender a stored attachment reports `Progress(0)` until its upload
/// runs, so `Pending` means the upload failed or was interrupted.
TransferStatus? transferStatusOf(
  UiAttachmentStatus? status, {
  required bool isSender,
  required int size,
}) => switch (status) {
  null || UiAttachmentStatus_Completed() => null,
  UiAttachmentStatus_Progress(field0: final loaded) => TransferStatus(
    isSender ? TransferPhase.uploading : TransferPhase.downloading,
    progress: _fraction(loaded, size),
  ),
  UiAttachmentStatus_Pending() => TransferStatus(
    isSender ? TransferPhase.uploadFailed : TransferPhase.notDownloaded,
  ),
  UiAttachmentStatus_Failed() => TransferStatus(
    isSender ? TransferPhase.uploadFailed : TransferPhase.downloadFailed,
  ),
  UiAttachmentStatus_NotFound() => const TransferStatus(TransferPhase.expired),
};

double _fraction(BigInt loaded, int size) =>
    size > 0 ? (loaded.toDouble() / size).clamp(0.0, 1.0) : 0.0;

/// The one badge over a picture block and the attachments a tap on it acts on.
///
/// The first rule that matches wins:
///
/// 1. anything uploading: one upload ring,
/// 2. anything downloading: one download ring,
/// 3. anything not downloaded or failed to download: one download button,
/// 4. everything expired: one alert,
/// 5. otherwise null, each picture shows its own state.
///
/// A ring's progress is loaded over total bytes of the attachments in flight
/// plus the completed ones, so it does not jump back as one finishes. The ids
/// are the ones in flight, missing or expired.
({TransferStatus? status, List<AttachmentId> ids}) gridTransferOf(
  List<UiAttachment> attachments,
  Map<AttachmentId, UiAttachmentStatus> statuses, {
  required bool isSender,
}) {
  final phases = [
    for (final a in attachments)
      transferStatusOf(
        statuses[a.attachmentId],
        isSender: isSender,
        size: a.size,
      )?.phase,
  ];
  List<UiAttachment> where(bool Function(TransferPhase? phase) test) => [
    for (final (i, a) in attachments.indexed)
      if (test(phases[i])) a,
  ];
  List<AttachmentId> ids(List<UiAttachment> list) => [
    for (final a in list) a.attachmentId,
  ];

  ({TransferStatus? status, List<AttachmentId> ids})? ring(
    TransferPhase phase,
  ) {
    final inFlight = where((p) => p == phase);
    if (inFlight.isEmpty) return null;
    var loaded = 0.0;
    var total = 0.0;
    for (final a in inFlight) {
      final status = statuses[a.attachmentId];
      if (status is UiAttachmentStatus_Progress) {
        loaded += status.field0.toDouble().clamp(0.0, a.size.toDouble());
      }
      total += a.size;
    }
    for (final a in attachments) {
      if (statuses[a.attachmentId] is UiAttachmentStatus_Completed) {
        loaded += a.size;
        total += a.size;
      }
    }
    return (
      status: TransferStatus(
        phase,
        progress: total > 0 ? (loaded / total).clamp(0.0, 1.0) : 0.0,
      ),
      ids: ids(inFlight),
    );
  }

  final uploading = ring(TransferPhase.uploading);
  if (uploading != null) return uploading;
  final downloading = ring(TransferPhase.downloading);
  if (downloading != null) return downloading;

  final missing = where(
    (p) =>
        p == TransferPhase.notDownloaded || p == TransferPhase.downloadFailed,
  );
  if (missing.isNotEmpty) {
    final allFailed = where((p) => p == TransferPhase.notDownloaded).isEmpty;
    return (
      status: TransferStatus(
        allFailed ? TransferPhase.downloadFailed : TransferPhase.notDownloaded,
      ),
      ids: ids(missing),
    );
  }

  if (attachments.isNotEmpty &&
      phases.every((p) => p == TransferPhase.expired)) {
    return (
      status: const TransferStatus(TransferPhase.expired),
      ids: ids(attachments),
    );
  }
  return (status: null, ids: const []);
}

/// Follows the status of each of [attachments], keyed by attachment id.
///
/// An attachment has no entry until its first status arrives. A new
/// [generation] subscribes again, e.g. after a retry, since a stream ends
/// once its transfer failed.
Map<AttachmentId, UiAttachmentStatus> useAttachmentStatuses(
  List<UiAttachment> attachments, {
  Object? generation,
}) {
  // FIXME: Most likely this can be simplified by providing a single stream from Rust.
  final context = useContext();
  final statuses = useState<Map<AttachmentId, UiAttachmentStatus>>(const {});
  final ids = [for (final a in attachments) a.attachmentId];
  useEffect(() {
    // Without attachments, e.g. in a row that is not held, no repository is
    // needed
    if (ids.isEmpty) return null;
    final repository = context.read<AttachmentsRepository>();
    final subscriptions = [
      for (final id in ids)
        repository
            .statusStream(attachmentId: id)
            .listen(
              (status) => statuses.value = {...statuses.value, id: status},
            ),
    ];
    return () {
      for (final subscription in subscriptions) {
        unawaited(subscription.cancel());
      }
    };
  }, [generation, ...ids]);
  return statuses.value;
}

/// Acts on a tap on a transfer badge in [phase] covering [attachmentIds].
///
/// Cancels a transfer in flight, opens the held menu at [context] for a failed
/// upload, downloads a missing attachment, or tells that an expired one is
/// gone. Completes once the action is registered, so a status stream
/// subscribed after that follows it.
Future<void> handleTransferTap(
  BuildContext context,
  TransferPhase phase,
  List<AttachmentId> attachmentIds,
) async {
  switch (phase) {
    case TransferPhase.processing ||
        TransferPhase.uploading ||
        TransferPhase.downloading:
      final repository = context.read<AttachmentsRepository>();
      for (final id in attachmentIds) {
        unawaited(repository.cancel(attachmentId: id));
      }
    case TransferPhase.uploadFailed:
      // Only a held message offers a way to retry, from its menu
      final scope = HeldMessageScope.maybeOf(context);
      final box = context.findRenderObject();
      if (scope != null && scope.isHeld && box is RenderBox && box.hasSize) {
        scope.openMenu(box.localToGlobal(Offset.zero) & box.size);
      }
    case TransferPhase.notDownloaded || TransferPhase.downloadFailed:
      final repository = context.read<AttachmentsRepository>();
      await Future.wait([
        for (final id in attachmentIds)
          repository.downloadAttachment(attachmentId: id).catchError((
            Object e,
            StackTrace st,
          ) {
            _log.severe('Failed to download attachment', e, st);
          }),
      ]);
    case TransferPhase.expired:
      showSnackBarStandalone((loc) => loc.attachment_notFound, tone: .danger);
  }
}
