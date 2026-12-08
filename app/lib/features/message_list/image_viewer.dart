// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async' show unawaited;
import 'dart:io';

import 'package:air/core/core.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/fullscreen_image/fullscreen_image.dart';
import 'package:air/ds/patterns/fullscreen_image/fullscreen_image_tokens.dart';
import 'package:air/features/attachments/attachment_actions.dart';
import 'package:air/features/attachments/attachment_image_provider.dart';
import 'package:air/features/attachments/attachment_thumbnail_provider.dart';
import 'package:air/util/image_providers.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_hooks/flutter_hooks.dart';

String imageViewerHeroTag(UiAttachment attachment) =>
    'image-viewer-${attachment.attachmentId.uuid}';

/// Opens the viewer on [pictures] at [initialIndex].
///
/// [thumbnail] is the decode the tapped picture is painted from, the others
/// fall back to their stored thumbnails.
Route<void> imageViewerRoute({
  required List<UiAttachment> pictures,
  required int initialIndex,
  required ImageProvider thumbnail,
}) {
  return PageRouteBuilder<void>(
    transitionDuration: const Duration(milliseconds: 280),
    reverseTransitionDuration: const Duration(milliseconds: 220),
    pageBuilder: (context, animation, secondaryAnimation) {
      return ImageViewer(
        pictures: pictures,
        initialIndex: initialIndex,
        thumbnail: thumbnail,
      );
    },
    transitionsBuilder: (context, animation, secondaryAnimation, child) {
      final fadeAnimation = animation.drive(
        CurveTween(curve: Curves.easeInOutCubicEmphasized),
      );
      return FadeTransition(opacity: fadeAnimation, child: child);
    },
  );
}

/// Hosts the fullscreen takeover for the pictures of a message: it supplies
/// the pictures and the actions, the takeover owns everything the viewer does
/// with them.
class ImageViewer extends HookWidget {
  const ImageViewer({
    required this.pictures,
    required this.initialIndex,
    required this.thumbnail,
    super.key,
  }) : assert(initialIndex >= 0 && initialIndex < pictures.length);

  /// Attachments with image metadata, in message order.
  final List<UiAttachment> pictures;

  final int initialIndex;

  /// The decode the message is already painting for the picture at
  /// [initialIndex]. It opens the takeover, and it is what the hero flies,
  /// while the full-size decode is still on its way.
  final ImageProvider thumbnail;

  @override
  Widget build(BuildContext context) {
    final attachmentsRepository = RepositoryProvider.of<AttachmentsRepository>(
      context,
    );
    final images = useMemoized(
      () => [
        for (final picture in pictures)
          KeepAliveImage(
            AttachmentImageProvider(
              attachment: picture,
              attachmentsRepository: attachmentsRepository,
            ),
          ),
      ],
      [pictures, attachmentsRepository],
    );
    useEffect(
      () => () {
        for (final image in images) {
          image.dispose();
        }
      },
      [images],
    );
    return Scaffold(
      backgroundColor: darkSemanticPalette.function.neutral.black,
      body: FullscreenImage(
        tokens: FullscreenImageTokens.current,
        initialIndex: initialIndex,
        items: [
          for (final (i, picture) in pictures.indexed)
            FullscreenImageItem(
              image: images[i],
              size: Size(
                picture.imageMetadata!.width.toDouble(),
                picture.imageMetadata!.height.toDouble(),
              ),
              placeholder: i == initialIndex
                  ? thumbnail
                  : AttachmentThumbnailProvider(
                      attachmentId: picture.attachmentId,
                      attachmentsRepository: attachmentsRepository,
                    ),
              heroTag: imageViewerHeroTag(picture),
            ),
        ],
        onClose: () => Navigator.pop(context),
        onShare: (index) => _share(context, pictures[index]),
        // Full-size decodes are tens of MB each, so only the pages next to
        // the one on show keep theirs.
        onPageChanged: (index) {
          for (final (i, image) in images.indexed) {
            if ((i - index).abs() > 1) image.dispose();
          }
        },
      ),
    );
  }

  /// The same split the message menu makes: iOS has no file store to save to,
  /// so it shares the picture on instead.
  void _share(BuildContext context, UiAttachment picture) {
    if (Platform.isIOS) {
      unawaited(shareAttachments(context, [picture]));
      return;
    }
    unawaited(saveAttachments(context, [picture]));
  }
}
