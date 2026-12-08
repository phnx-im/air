// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:air/core/core.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/painting.dart';
import 'package:logging/logging.dart';

final _log = Logger('StillPicture');

/// Long edge of the thumbnail stored with an attachment.
const int _thumbnailLongEdge = 1024;

/// Decodes the picture file at [path] for the thumbnail of its attachment.
///
/// With [previewShortEdge], [StillFileImage] of that size shows a scaled copy
/// of the same decode. Gives nothing for a picture that cannot be decoded.
/// For [sequential] see [StillFileImage.sequential].
Future<UiImagePixels?> decodePictureToAttach(
  String path, {
  int? previewShortEdge,
  bool sequential = false,
}) async {
  _log.info('DEBUG decodePictureToAttach $path edge=$previewShortEdge');
  try {
    final decoded = await _decode(
      path,
      (width, height) => _thumbnailLongEdge / math.max(width, height),
      sequential: sequential,
    );
    try {
      if (previewShortEdge != null) {
        await _cachePreview(decoded, path, previewShortEdge);
      }
      final pixels = await decoded.toByteData(
        format: ui.ImageByteFormat.rawStraightRgba,
      );
      if (pixels == null) return null;
      return UiImagePixels(
        width: decoded.width,
        height: decoded.height,
        rgba: pixels.buffer.asUint8List(
          pixels.offsetInBytes,
          pixels.lengthInBytes,
        ),
      );
    } finally {
      decoded.dispose();
    }
  } catch (error, stackTrace) {
    _log.warning('Failed to decode picture to attach', error, stackTrace);
    return null;
  }
}

/// The decodes waiting for their turn.
Future<void> _decodeQueue = Future<void>.value();

/// Decodes the first frame of the picture file at [path].
///
/// [scale] gives the scale for the size of the picture. A picture is never
/// enlarged.
Future<ui.Image> _decode(
  String path,
  double Function(int width, int height) scale, {
  required bool sequential,
}) {
  Future<ui.Image> decode() async {
    ui.ImmutableBuffer? buffer;
    ui.ImageDescriptor? descriptor;
    ui.Codec? codec;
    try {
      buffer = await ui.ImmutableBuffer.fromFilePath(path);
      descriptor = await ui.ImageDescriptor.encoded(buffer);
      final (width, height) = _scaled(
        descriptor.width,
        descriptor.height,
        scale(descriptor.width, descriptor.height),
      );
      codec = await descriptor.instantiateCodec(
        targetWidth: width,
        targetHeight: height,
      );
      final frame = await codec.getNextFrame();
      return frame.image;
    } finally {
      codec?.dispose();
      descriptor?.dispose();
      buffer?.dispose();
    }
  }

  if (!sequential) return decode();
  final decoded = _decodeQueue.then((_) => decode());
  _decodeQueue = decoded.then<void>((_) {}, onError: (_) {});
  return decoded;
}

(int, int) _scaled(int width, int height, double scale) {
  final capped = math.min(1.0, scale);
  return (
    math.max(1, (width * capped).round()),
    math.max(1, (height * capped).round()),
  );
}

double _coverScale(int width, int height, int shortEdge) =>
    shortEdge / math.min(width, height);

/// Puts a scaled copy of [image] into the image cache as the
/// [StillFileImage] of [path] at [shortEdge].
Future<void> _cachePreview(ui.Image image, String path, int shortEdge) async {
  final (width, height) = _scaled(
    image.width,
    image.height,
    _coverScale(image.width, image.height, shortEdge),
  );
  final ui.Image scaled;
  if (width == image.width && height == image.height) {
    scaled = image.clone();
  } else {
    final recorder = ui.PictureRecorder();
    ui.Canvas(recorder).drawImageRect(
      image,
      ui.Rect.fromLTWH(0, 0, image.width.toDouble(), image.height.toDouble()),
      ui.Rect.fromLTWH(0, 0, width.toDouble(), height.toDouble()),
      ui.Paint()..filterQuality = ui.FilterQuality.medium,
    );
    final picture = recorder.endRecording();
    try {
      scaled = await picture.toImage(width, height);
    } finally {
      picture.dispose();
    }
  }

  // Replaces any earlier preview, since the file at a path can change
  // between two stagings.
  final key = StillFileImage(path, shortEdge: shortEdge);
  final cache = PaintingBinding.instance.imageCache;
  final evicted = cache.evict(key);
  _log.info('DEBUG _cachePreview $key evicted=$evicted ${image.width}x${image.height}');
  cache.putIfAbsent(
    key,
    () => OneFrameImageStreamCompleter(
      SynchronousFuture(ImageInfo(image: scaled, debugLabel: path)),
    ),
  );
}

/// A picture file as a still that covers a square of [shortEdge] pixels.
///
/// An animated picture gives its first frame. A small picture is not
/// enlarged.
@immutable
class StillFileImage extends ImageProvider<StillFileImage> {
  const StillFileImage(
    this.path, {
    required this.shortEdge,
    this.sequential = false,
  });

  final String path;
  final int shortEdge;

  /// Whether only one picture is decoded at a time.
  ///
  /// A picture that cannot be decoded at a reduced size takes its full size
  /// in memory for a moment, and several of those at once exceed the memory
  /// budget of the iOS share extension.
  final bool sequential;

  @override
  Future<StillFileImage> obtainKey(ImageConfiguration configuration) =>
      SynchronousFuture<StillFileImage>(this);

  @override
  ImageStreamCompleter loadImage(
    StillFileImage key,
    ImageDecoderCallback decode,
  ) => OneFrameImageStreamCompleter(
    _load(key),
    informationCollector: () => [
      DiagnosticsProperty<ImageProvider>('Image provider', this),
    ],
  );

  static Future<ImageInfo> _load(StillFileImage key) async {
    _log.info('DEBUG StillFileImage._load (lazy, from file) $key');
    try {
      final image = await _decode(
        key.path,
        (width, height) => _coverScale(width, height, key.shortEdge),
        sequential: key.sequential,
      );
      return ImageInfo(image: image, debugLabel: key.path);
    } catch (_) {
      // A failed load must not stay in the cache.
      scheduleMicrotask(() => PaintingBinding.instance.imageCache.evict(key));
      rethrow;
    }
  }

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is StillFileImage &&
          other.path == path &&
          other.shortEdge == shortEdge;

  @override
  int get hashCode => Object.hash(path, shortEdge);

  @override
  String toString() => 'StillFileImage($path, shortEdge: $shortEdge)';
}
