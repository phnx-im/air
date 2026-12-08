// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:ui' as ui;

import 'package:air/core/core.dart';
import 'package:air/features/attachments/attachment_thumbnail_provider.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:logging/logging.dart';

final _log = Logger('AnimatedAttachmentImage');

/// Maximum number of times an animated attachment plays automatically.
const int _maxAutoLoops = 3;

/// Plays an animated image attachment from its original bytes.
///
/// The original bytes are read from the database and a fresh codec is
/// instantiated per mount, frames are driven by a [Timer].
/// Autoplays on mount. With [UserSettings.limitAnimatedImagesLoops]
/// on, playback stops after [_maxAutoLoops] and freezes on the last frame,
/// otherwise it loops forever. A tap goes to [onTap] with the attachment's
/// thumbnail. Neither bytes nor frames are held in widget state beyond the
/// current frame, each mount drives its own animation.
///
/// Frames are decoded at the size they are laid out at, never above the
/// original, so a GIF in a small grid cell does not hold full-size frames.
///
/// Renders nothing until the first frame is decoded, so the caller's
/// placeholder shows through.
class AnimatedAttachmentImage extends StatefulWidget {
  const AnimatedAttachmentImage({
    super.key,
    required this.attachment,
    required this.fit,
    this.onTap,
  });

  final UiAttachment attachment;
  final BoxFit fit;

  /// Receives the attachment's thumbnail, e.g. to open the viewer on it.
  final void Function(ImageProvider thumbnail)? onTap;

  @override
  State<AnimatedAttachmentImage> createState() =>
      _AnimatedAttachmentImageState();
}

class _AnimatedAttachmentImageState extends State<AnimatedAttachmentImage> {
  ui.Codec? _codec;
  ui.Image? _currentFrame;
  Timer? _frameTimer;
  int _nextFrameIndex = 0;
  int _completedLoops = 0;

  /// Physical size the frames are decoded for, null before the first layout.
  Size? _decodeSize;

  /// Generation counter for [_instantiateAndPlay].
  int _playGeneration = 0;

  @override
  void dispose() {
    _frameTimer?.cancel();
    _codec?.dispose();
    _currentFrame?.dispose();
    super.dispose();
  }

  /// Loads the original bytes, instantiates a fresh codec and renders the
  /// first frame, then schedules the rest of the animation.
  Future<void> _instantiateAndPlay(Size decodeSize) async {
    if (!mounted) return;
    final repository = context.read<AttachmentsRepository>();
    final gen = ++_playGeneration;

    _frameTimer?.cancel();
    _frameTimer = null;
    _codec?.dispose();
    _codec = null;

    try {
      // Classification only reports animated once the attachment is on
      // device, so this is a plain database read.
      final original = await repository.loadImageAttachment(
        attachmentId: widget.attachment.attachmentId,
        retryDownloadIfFailed: false,
      );
      if (gen != _playGeneration || !mounted) return;

      final buffer = await ui.ImmutableBuffer.fromUint8List(original);
      if (gen != _playGeneration || !mounted) {
        buffer.dispose();
        return;
      }
      final codec = await ui.instantiateImageCodecWithSize(
        buffer,
        getTargetSize: (width, height) =>
            _targetSize(width, height, decodeSize, widget.fit),
      );
      if (gen != _playGeneration || !mounted) {
        codec.dispose();
        return;
      }
      _completedLoops = 0;
      _nextFrameIndex = 0;

      final first = await codec.getNextFrame();
      if (gen != _playGeneration || !mounted) {
        first.image.dispose();
        codec.dispose();
        return;
      }

      _codec = codec;
      final old = _currentFrame;
      setState(() => _currentFrame = first.image);
      old?.dispose();
      _nextFrameIndex = (_nextFrameIndex + 1) % codec.frameCount;

      final disableAnimations = MediaQuery.of(context).disableAnimations;
      if (disableAnimations) return;
      _frameTimer = Timer(first.duration, _showNextFrame);
    } catch (e, st) {
      _log.severe('Failed to play attachment animation', e, st);
    }
  }

  /// Renders the next codec frame and schedules the one after it.
  Future<void> _showNextFrame() async {
    final codec = _codec;
    if (codec == null) return;
    final frame = await codec.getNextFrame();
    if (!mounted || _codec != codec) {
      frame.image.dispose();
      return;
    }
    final old = _currentFrame;
    setState(() => _currentFrame = frame.image);
    old?.dispose();

    _nextFrameIndex = (_nextFrameIndex + 1) % codec.frameCount;
    if (_nextFrameIndex == 0) {
      _completedLoops++;
      final limitLoops = context
          .read<UserSettingsCubit>()
          .state
          .limitAnimatedImagesLoops;
      if (limitLoops && _completedLoops >= _maxAutoLoops) return;
    }
    _frameTimer = Timer(frame.duration, _showNextFrame);
  }

  /// Decodes again when the layout needs larger frames than decoded.
  void _layoutAt(Size decodeSize) {
    final current = _decodeSize;
    if (current != null &&
        decodeSize.width <= current.width &&
        decodeSize.height <= current.height) {
      return;
    }
    _decodeSize = decodeSize;
    // Not from within layout
    scheduleMicrotask(() => unawaited(_instantiateAndPlay(decodeSize)));
  }

  @override
  Widget build(BuildContext context) {
    final onTap = widget.onTap;
    final dpr = MediaQuery.devicePixelRatioOf(context);
    return LayoutBuilder(
      builder: (context, constraints) {
        _layoutAt(
          Size(
            constraints.hasBoundedWidth ? constraints.maxWidth * dpr : 0,
            constraints.hasBoundedHeight ? constraints.maxHeight * dpr : 0,
          ),
        );
        return GestureDetector(
          behavior: HitTestBehavior.opaque,
          // Without a handler the tap is left to a host around the image.
          onTap: onTap == null
              ? null
              : () => onTap(
                  AttachmentThumbnailProvider(
                    attachmentId: widget.attachment.attachmentId,
                    attachmentsRepository: context
                        .read<AttachmentsRepository>(),
                  ),
                ),
          child: _currentFrame != null
              ? RawImage(
                  image: _currentFrame,
                  fit: widget.fit,
                  alignment: Alignment.center,
                )
              : const SizedBox.expand(),
        );
      },
    );
  }
}

/// Decode size of a [width] x [height] image laid out in [box] with [fit].
///
/// Keeps the aspect ratio and never scales up. An unbounded side (0 in [box])
/// does not constrain.
ui.TargetImageSize _targetSize(int width, int height, Size box, BoxFit fit) {
  final scaleX = box.width > 0 ? box.width / width : double.infinity;
  final scaleY = box.height > 0 ? box.height / height : double.infinity;
  final fitScale = switch (fit) {
    // Cover fills the box, so the larger scale decides.
    BoxFit.cover when scaleX.isFinite && scaleY.isFinite =>
      scaleX > scaleY ? scaleX : scaleY,
    _ => scaleX < scaleY ? scaleX : scaleY,
  };
  final scale = fitScale.isFinite && fitScale < 1 ? fitScale : 1.0;
  return ui.TargetImageSize(
    width: (width * scale).ceil(),
    height: (height * scale).ceil(),
  );
}
