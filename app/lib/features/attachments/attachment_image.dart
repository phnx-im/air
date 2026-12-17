// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:air/core/core.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/features/attachments/animated_attachment_image.dart';
import 'package:air/ds/components/transfer_badge/transfer_badge.dart';
import 'package:air/features/attachments/attachment_transfer.dart';
import 'package:air/features/attachments/held_message_scope.dart';
import 'package:air/features/attachments/attachment_thumbnail_provider.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_blurhash/flutter_blurhash.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:logging/logging.dart';

final _log = Logger('AttachmentImage');

/// Renders an attachment image loaded from the database, following its
/// transfer status.
///
/// A tap on the picture goes to [onTap], a tap on the transfer badge acts on
/// the transfer.
class AttachmentImage extends HookWidget {
  const AttachmentImage({
    super.key,
    required this.attachment,
    required this.imageMetadata,
    required this.fit,
    required this.isSender,
    this.onTap,
    this.showTransfer = true,
  });

  final UiAttachment attachment;
  final UiImageMetadata imageMetadata;
  final BoxFit fit;
  final bool isSender;

  /// Whether the picture carries its own transfer badge.
  final bool showTransfer;

  /// Receives the provider the picture is painted from, or the thumbnail of
  /// an animated one.
  final void Function(ImageProvider thumbnail)? onTap;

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
    return AttachmentImageView(
      attachment: attachment,
      imageMetadata: imageMetadata,
      fit: fit,
      isSender: isSender,
      status: status,
      onTap: onTap,
      onTransferTap: showTransfer
          ? (phase) async {
              await handleTransferTap(context, phase, [
                attachment.attachmentId,
              ]);
              if (context.mounted) retries.value++;
            }
          : null,
    );
  }
}

/// Renders an attachment image in the transfer [status] its host follows.
///
/// 1. While uploading (and after), we always have a thumbnail to render.
/// 2. While downloading, the blurhash is rendered (bottom of the stack).
/// 3. When a download or upload is finished, we either: render the thumbnail
/// of a static image, or the full resolution animated image.
///
/// The transfer badge shows only with [onTransferTap].
class AttachmentImageView extends StatelessWidget {
  const AttachmentImageView({
    super.key,
    required this.attachment,
    required this.imageMetadata,
    required this.fit,
    required this.isSender,
    required this.status,
    this.onTap,
    this.onTransferTap,
  });

  final UiAttachment attachment;
  final UiImageMetadata imageMetadata;
  final BoxFit fit;
  final bool isSender;

  /// Null until the first status arrives.
  final UiAttachmentStatus? status;

  /// Receives the provider the picture is painted from, or the thumbnail of
  /// an animated one.
  final void Function(ImageProvider thumbnail)? onTap;

  final ValueChanged<TransferPhase>? onTransferTap;

  @override
  Widget build(BuildContext context) {
    final canPlayAnimation = status is UiAttachmentStatus_Completed;

    final imageAspect = imageMetadata.width / imageMetadata.height;
    final content = switch (imageMetadata.isAnimated) {
      false => _StaticAttachmentImage(
        attachment: attachment,
        fit: fit,
        imageAspect: imageAspect,
        onTap: onTap,
      ),
      // When we have the full payload (download finished) or persisted
      // after upload, we can play the animation.
      true when canPlayAnimation => AnimatedAttachmentImage(
        attachment: attachment,
        fit: fit,
        onTap: onTap,
      ),
      // Render the static thumbnail until the animation is playable
      true => _StaticAttachmentImage(
        attachment: attachment,
        fit: fit,
        imageAspect: imageAspect,
        onTap: onTap,
      ),
      // Classify once the status tells whether the payload is here, and again
      // after a download finished.
      null when status == null => const SizedBox.shrink(),
      null => _UnclassifiedAttachmentImage(
        key: ValueKey(canPlayAnimation),
        attachment: attachment,
        fit: fit,
        imageAspect: imageAspect,
        onTap: onTap,
      ),
    };

    final onTransferTap = this.onTransferTap;
    final transfer = onTransferTap != null
        ? heldAwareTransfer(
            context,
            transferStatusOf(status, isSender: isSender, size: attachment.size),
          )
        : null;

    final blurhash = imageMetadata.blurhash;
    return AspectRatio(
      aspectRatio: imageAspect,
      child: Stack(
        fit: .expand,
        children: [
          // Uploads don't have blurhash until the image is fully processed: the
          // thumbnail appears the moment it is ready instead.
          ColoredBox(color: SemanticPalette.of(context).fill.tertiary),
          if (blurhash != null) BlurHash(hash: blurhash),
          content,
          if (onTransferTap != null && transfer != null)
            Center(
              child: TransferBadge(
                status: transfer,
                style: TransferBadgeStyle.overlay,
                onTap: () => onTransferTap(transfer.phase),
              ),
            ),
        ],
      ),
    );
  }
}

/// An image attachment whose animated-vs-static classification is not yet in
/// the message state.
class _UnclassifiedAttachmentImage extends StatefulWidget {
  const _UnclassifiedAttachmentImage({
    super.key,
    required this.attachment,
    required this.fit,
    required this.imageAspect,
    this.onTap,
  });

  final UiAttachment attachment;
  final BoxFit fit;
  final double imageAspect;
  final void Function(ImageProvider thumbnail)? onTap;

  @override
  State<_UnclassifiedAttachmentImage> createState() =>
      _UnclassifiedAttachmentImageState();
}

class _UnclassifiedAttachmentImageState
    extends State<_UnclassifiedAttachmentImage> {
  bool? _isAnimated;

  @override
  void initState() {
    super.initState();
    unawaited(_classify());
  }

  /// Classifies the attachment as animated or static, downloading it and
  /// backfilling the flag if needed.
  Future<void> _classify() async {
    try {
      if (!mounted) return;
      final repository = context.read<AttachmentsRepository>();
      final isAnimated = await repository.isAttachmentAnimated(
        attachmentId: widget.attachment.attachmentId,
        retryDownloadIfFailed: false,
      );
      if (!mounted || isAnimated == null) return;
      setState(() => _isAnimated = isAnimated);
    } catch (e, st) {
      _log.severe(
        'Failed to classify attachment ${widget.attachment.attachmentId}',
        e,
        st,
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    return switch (_isAnimated) {
      false => _StaticAttachmentImage(
        attachment: widget.attachment,
        fit: widget.fit,
        imageAspect: widget.imageAspect,
        onTap: widget.onTap,
      ),
      true => AnimatedAttachmentImage(
        attachment: widget.attachment,
        fit: widget.fit,
        onTap: widget.onTap,
      ),
      null => const SizedBox.shrink(),
    };
  }
}

/// Renders the still picture via [Image] + [AttachmentThumbnailProvider], so
/// frames live in Flutter's shared `imageCache`. Tap hands the provider
/// painted here to [onTap] (image viewer), so the viewer opens on a decode it
/// already has.
class _StaticAttachmentImage extends StatelessWidget {
  const _StaticAttachmentImage({
    required this.attachment,
    required this.fit,
    required this.imageAspect,
    this.onTap,
  });

  final UiAttachment attachment;
  final BoxFit fit;

  /// Width over height of the declared image, used to size a cover decode.
  final double imageAspect;
  final void Function(ImageProvider thumbnail)? onTap;

  @override
  Widget build(BuildContext context) {
    final onTap = this.onTap;
    // The decode is bounded by the box we lay out in, so the provider only
    // exists once that box is known -- and the tap has to hand that same
    // provider on.
    return LayoutBuilder(
      builder: (context, constraints) {
        final thumbnail = _thumbnailOf(
          context,
          attachment,
          constraints,
          fit: fit,
          imageAspect: imageAspect,
        );
        return GestureDetector(
          behavior: HitTestBehavior.opaque,
          // Without a handler the tap is left to a host around the image.
          onTap: onTap == null ? null : () => onTap(thumbnail),
          child: Image(
            image: thumbnail,
            fit: fit,
            alignment: Alignment.center,
            errorBuilder: (_, _, _) => const SizedBox.shrink(),
          ),
        );
      },
    );
  }
}

/// The provider the still picture is painted from: a decode bounded by the
/// box on screen, so the list holds thumbnails rather than full frames.
///
/// For [BoxFit.cover] only the shorter-side-limiting dimension is bounded,
/// so the decode still covers a box whose aspect differs from the image.
ImageProvider _thumbnailOf(
  BuildContext context,
  UiAttachment attachment,
  BoxConstraints constraints, {
  required BoxFit fit,
  required double imageAspect,
}) {
  final dpr = MediaQuery.devicePixelRatioOf(context);
  int? width = constraints.maxWidth.isFinite
      ? (constraints.maxWidth * dpr).round()
      : null;
  int? height = constraints.maxHeight.isFinite
      ? (constraints.maxHeight * dpr).round()
      : null;
  if (fit == BoxFit.cover &&
      width != null &&
      height != null &&
      width > 0 &&
      height > 0 &&
      imageAspect.isFinite &&
      imageAspect > 0) {
    if (imageAspect > width / height) {
      width = null;
    } else {
      height = null;
    }
  }
  return ResizeImage(
    AttachmentThumbnailProvider(
      attachmentId: attachment.attachmentId,
      attachmentsRepository: context.read<AttachmentsRepository>(),
    ),
    // The box we lay out in comes from the sender-declared metadata, which
    // may not match the actual pixels. `exact` (the default) would decode to
    // the box like .fill and distort the image, so constrain the decode
    // instead of reshaping it.
    policy: .fit,
    width: width,
    height: height,
    allowUpscaling: false,
  );
}

/// A Hero flight shuttle for an attachment picture laid out with [fit].
///
/// Pushing flies the destination as usual. Popping flies the decode the
/// picture at its destination already holds. The picture itself would size
/// its decode to the flight and decode again on every frame.
HeroFlightShuttleBuilder attachmentFlightShuttle({
  required UiAttachment attachment,
  required UiImageMetadata imageMetadata,
  required BoxFit fit,
}) => (context, animation, direction, fromHeroContext, toHeroContext) {
  final toHero = toHeroContext.widget as Hero;
  final box = toHeroContext.findRenderObject();
  if (direction == HeroFlightDirection.push ||
      box is! RenderBox ||
      !box.hasSize) {
    return toHero.child;
  }
  final blurhash = imageMetadata.blurhash;
  return Stack(
    fit: .expand,
    children: [
      if (blurhash != null) BlurHash(hash: blurhash),
      Image(
        image: _thumbnailOf(
          toHeroContext,
          attachment,
          BoxConstraints.tight(box.size),
          fit: fit,
          imageAspect: imageMetadata.width / imageMetadata.height,
        ),
        fit: fit,
        gaplessPlayback: true,
        errorBuilder: (_, _, _) => const SizedBox.shrink(),
      ),
    ],
  );
};
