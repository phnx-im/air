// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:math' as math;

import 'package:air/core/core.dart';
import 'package:air/ds/components/transfer_badge/transfer_badge.dart';
import 'package:air/ds/patterns/media_message/media_message.dart';
import 'package:air/ds/patterns/media_message/media_message_tokens.dart';
import 'package:air/ds/patterns/message_bubble/message_bubble.dart';
import 'package:air/ds/patterns/message_bubble/message_bubble_tokens.dart';
import 'package:air/features/attachments/attachment_actions.dart';
import 'package:air/features/attachments/attachment_file.dart';
import 'package:air/features/attachments/attachment_image.dart';
import 'package:air/features/attachments/attachment_transfer.dart';
import 'package:air/features/message_list/held_message_menu.dart';
import 'package:air/features/message_list/image_viewer.dart';
import 'package:air/l10n/l10n.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_blurhash/flutter_blurhash.dart';
import 'package:flutter_hooks/flutter_hooks.dart';

/// The bubble of a message with attachments.
///
/// Top to bottom: [quote], the pictures (photos and GIFs) edge to edge, the
/// files, and [caption]. A single file with nothing else is the bubble
/// itself.
class AttachmentMessageBubble extends HookWidget {
  const AttachmentMessageBubble({
    super.key,
    required this.attachments,
    required this.isSender,
    required this.maxWidth,
    this.quote,
    this.caption,
  });

  final List<UiAttachment> attachments;
  final bool isSender;

  /// Widest the bubble may get.
  final double maxWidth;

  /// The quoted reply, without inset.
  final Widget? quote;

  /// The message text, without inset.
  final Widget? caption;

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final pictures = [
      for (final a in attachments)
        if (a.imageMetadata != null) a,
    ];
    final files = [
      for (final a in attachments)
        if (a.imageMetadata == null) a,
    ];

    // Bumped after a transfer action to follow the restarted transfers.
    final generation = useState(0);
    final statuses = useAttachmentStatuses(
      pictures,
      generation: (generation.value, HeldMessageScope.isHeldOf(context)),
    );
    final grid = gridTransferOf(pictures, statuses, isSender: isSender);

    final quote = this.quote;
    final caption = this.caption;
    const p = MessageBubbleTokens.padding;
    final hasPictures = pictures.isNotEmpty;

    if (files.length == 1 && !hasPictures && quote == null && caption == null) {
      return MessageBubble(
        isSelf: isSender,
        padding: EdgeInsets.zero,
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: maxWidth),
          child: Padding(
            padding: p,
            child: SelectionContainer.disabled(
              child: AttachmentHitTarget(
                attachment: files.single,
                child: AttachmentFile(
                  attachment: files.single,
                  isSender: isSender,
                  tile: false,
                ),
              ),
            ),
          ),
        ),
      );
    }

    void openViewer(int index, ImageProvider thumbnail) {
      FocusScope.of(context).unfocus();
      unawaited(
        Navigator.of(context).push(
          imageViewerRoute(
            pictures: pictures,
            initialIndex: index,
            thumbnail: thumbnail,
          ),
        ),
      );
    }

    Future<void> onTransferTap(
      TransferPhase phase,
      List<AttachmentId> ids,
    ) async {
      await handleTransferTap(context, phase, ids);
      if (context.mounted) generation.value++;
    }

    final shown = pictures.take(MediaMessageTokens.maxCells).toList();
    final items = [
      for (final (i, picture) in shown.indexed)
        MediaItem(
          size: Size(
            picture.imageMetadata!.width.toDouble(),
            picture.imageMetadata!.height.toDouble(),
          ),
          blurred: switch (picture.imageMetadata!.blurhash) {
            final hash? => BlurHash(hash: hash),
            null => null,
          },
          builder: (fit) => AttachmentHitTarget(
            attachment: picture,
            child: Hero(
              tag: imageViewerHeroTag(picture),
              transitionOnUserGestures: true,
              flightShuttleBuilder: attachmentFlightShuttle(
                attachment: picture,
                imageMetadata: picture.imageMetadata!,
                fit: fit,
              ),
              child: AttachmentImageView(
                attachment: picture,
                imageMetadata: picture.imageMetadata!,
                isSender: isSender,
                fit: fit,
                status: statuses[picture.attachmentId],
                onTap: (thumbnail) => openViewer(i, thumbnail),
                onTransferTap: grid.status == null
                    ? (phase) => onTransferTap(phase, [picture.attachmentId])
                    : null,
              ),
            ),
          ),
        ),
    ];

    double? width;
    Widget? media;
    if (hasPictures) {
      final onlyPicture =
          pictures.length == 1 &&
          files.isEmpty &&
          quote == null &&
          caption == null;
      final pictureWidth = MediaMessage.widthFor(items, maxWidth: maxWidth);
      // Room for a quote, file or caption beside a narrow picture.
      width = onlyPicture
          ? pictureWidth
          : math.min(
              math.max(pictureWidth, MediaMessageTokens.minScaleWidth),
              maxWidth,
            );

      final gridStatus = grid.status;
      media = MediaMessage(
        items: items,
        hidden: pictures.length - shown.length,
        moreLabel: loc.attachment_moreCount,
        overlay: gridStatus == null
            ? null
            : TransferBadge(
                status: gridStatus,
                style: TransferBadgeStyle.overlay,
                onTap: () => onTransferTap(gridStatus.phase, grid.ids),
              ),
      );
      if (!onlyPicture &&
          items.length == 1 &&
          MediaMessage.isThumbnail(items.single.size)) {
        media = Center(child: media);
      }
    }

    final column = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (quote != null)
          Padding(
            padding: EdgeInsets.fromLTRB(
              p.left,
              p.top,
              p.right,
              hasPictures ? p.bottom : 0,
            ),
            child: quote,
          ),
        if (media != null) SelectionContainer.disabled(child: media),
        for (final (i, file) in files.indexed)
          Padding(
            padding: EdgeInsets.fromLTRB(
              MediaMessageTokens.fileTileInset,
              i > 0
                  ? MediaMessageTokens.fileTileGap
                  : quote != null && !hasPictures
                  ? p.top
                  : MediaMessageTokens.fileTileInset,
              MediaMessageTokens.fileTileInset,
              i == files.length - 1 && caption == null
                  ? MediaMessageTokens.fileTileInset
                  : 0,
            ),
            child: SelectionContainer.disabled(
              child: AttachmentHitTarget(
                attachment: file,
                child: AttachmentFile(
                  attachment: file,
                  isSender: isSender,
                  tile: true,
                ),
              ),
            ),
          ),
        if (caption != null) Padding(padding: p, child: caption),
      ],
    );

    return MessageBubble(
      isSelf: isSender,
      padding: EdgeInsets.zero,
      // Without pictures the bubble hugs its widest file or caption.
      intrinsicWidth: width == null,
      child: width == null
          ? ConstrainedBox(
              constraints: BoxConstraints(maxWidth: maxWidth),
              child: column,
            )
          : SizedBox(width: width, child: column),
    );
  }
}
