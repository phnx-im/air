// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:air/core/core.dart';
import 'package:air/ds/components/transfer_badge/transfer_badge.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/media_message/file_message.dart';
import 'package:air/features/attachments/attachment_actions.dart';
import 'package:air/features/attachments/attachment_transfer.dart';
import 'package:air/features/attachments/held_message_scope.dart';
import 'package:air/l10n/l10n.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_hooks/flutter_hooks.dart';

/// A file attachment of a message, with its transfer badge until it is done.
///
/// A tap opens it, see [openAttachment].
class AttachmentFile extends HookWidget {
  const AttachmentFile({
    super.key,
    required this.attachment,
    required this.isSender,
    required this.tile,
  });

  final UiAttachment attachment;
  final bool isSender;

  /// Whether the file sits on its own tile, see [FileMessage.tile].
  final bool tile;

  @override
  Widget build(BuildContext context) {
    final retries = useState(0); // bump to force stream re-subscription
    final statusStream = useMemoized(
      () => context.read<AttachmentsRepository>().statusStream(
        attachmentId: attachment.attachmentId,
      ),
      [
        attachment.attachmentId,
        retries.value,
        HeldMessageScope.isHeldOf(context),
      ],
    );
    final status = useStream<UiAttachmentStatus>(statusStream).data;
    final transfer = heldAwareTransfer(
      context,
      transferStatusOf(status, isSender: isSender, size: attachment.size),
    );

    final file = FileMessage(
      filename: attachment.filename,
      meta: attachmentFileMeta(
        AppLocalizations.of(context),
        attachment.filename,
        attachment.size,
      ),
      leading: transfer == null
          ? const AttachmentFileGlyph()
          : Builder(
              builder: (badgeContext) => TransferBadge(
                status: transfer,
                style: TransferBadgeStyle.plain,
                onTap: () async {
                  await handleTransferTap(badgeContext, transfer.phase, [
                    attachment.attachmentId,
                  ]);
                  if (context.mounted) retries.value++;
                },
              ),
            ),
      tile: tile,
    );
    return MouseRegion(
      cursor: SystemMouseCursors.click,
      child: GestureDetector(
        behavior: .opaque,
        onTap: () => unawaited(openAttachment(context, attachment)),
        child: file,
      ),
    );
  }
}

/// The glyph leading a file that is on the device.
class AttachmentFileGlyph extends StatelessWidget {
  const AttachmentFileGlyph({super.key});

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);
    return AppIcon(
      type: AppIconType.file,
      size: S.s24,
      color: palette.brightness == .dark
          ? palette.text.secondary
          : palette.text.tertiary,
    );
  }
}

/// The meta line of a file: its uppercased extension and its size.
String attachmentFileMeta(AppLocalizations loc, String filename, int size) {
  final humanSize = loc.bytesToHumanReadable(size);
  final dot = filename.lastIndexOf('.');
  final ext = dot > 0 && dot < filename.length - 1
      ? filename.substring(dot + 1).toUpperCase()
      : null;
  return ext == null ? humanSize : loc.attachment_fileMeta(ext, humanSize);
}
