// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:math' as math;

import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/media_message/media_message_tokens.dart';
import 'package:flutter/widgets.dart';

/// A picture of a [MediaMessage].
@immutable
class MediaItem {
  const MediaItem({required this.size, required this.builder, this.blurred});

  /// Pixel size of the picture, known before it is decoded.
  final Size size;

  /// Builds the picture with the fit the layout chose.
  final Widget Function(BoxFit fit) builder;

  /// The picture blurred, e.g. its blurhash, drawn behind the "more" pill.
  final Widget? blurred;
}

/// The pictures of a message bubble: one framed picture or a gallery grid.
///
/// One item is sized by these rules:
///
///   * thumbnail -- both dimensions under [MediaMessageTokens.thumbnailMin]:
///     a fixed square frame with the picture inset inside it.
///   * skyscraper -- so tall that fitting it to [MediaMessageTokens.maxHeight]
///     would leave it narrower than [MediaMessageTokens.minScaleWidth]:
///     cropped to cover a frame of that width.
///   * default -- the picture's own aspect ratio, scaled down to the width and
///     height cap, never up.
///
/// 2 to [MediaMessageTokens.maxCells] items form a grid of cropped cells, two
/// per row, an odd last cell spans the row. With [hidden] pictures, the last
/// cell carries a "more" pill.
///
/// Corners are square, the bubble clips them. A pure view: it has no tap
/// handling, the pictures own theirs.
class MediaMessage extends StatelessWidget {
  const MediaMessage({
    super.key,
    required this.items,
    this.hidden = 0,
    this.moreLabel,
    this.overlay,
  }) : assert(items.length >= 1 && items.length <= MediaMessageTokens.maxCells),
       assert(hidden >= 0),
       assert(hidden == 0 || items.length == MediaMessageTokens.maxCells),
       assert(hidden == 0 || moreLabel != null);

  final List<MediaItem> items;

  /// Pictures beyond the shown ones.
  final int hidden;

  /// Text of the "more" pill. Required with [hidden].
  final String Function(int hidden)? moreLabel;

  /// Centered over the whole block, stays hittable.
  final Widget? overlay;

  /// Width the block takes under [maxWidth], capped at
  /// [MediaMessageTokens.maxWidth].
  static double widthFor(List<MediaItem> items, {required double maxWidth}) {
    final cap = math.min(maxWidth, MediaMessageTokens.maxWidth);
    if (items.length != 1) return cap;
    final size = items.single.size;
    if (isThumbnail(size)) return MediaMessageTokens.thumbnailMin;
    if (_isSkyscraper(size)) return MediaMessageTokens.minScaleWidth;
    return size.width * _scale(size, cap);
  }

  /// Whether a picture of this size keeps its own size in the fixed thumbnail
  /// frame.
  static bool isThumbnail(Size size) =>
      size.width < MediaMessageTokens.thumbnailMin &&
      size.height < MediaMessageTokens.thumbnailMin;

  static bool _isSkyscraper(Size size) =>
      size.width / size.height * MediaMessageTokens.maxHeight <
      MediaMessageTokens.minScaleWidth;

  static double _scale(Size size, double width) => math.min(
    1.0,
    math.min(width / size.width, MediaMessageTokens.maxHeight / size.height),
  );

  @override
  Widget build(BuildContext context) {
    // An animated picture repaints only its own frame or cell.
    Widget content = items.length == 1
        ? RepaintBoundary(child: _SingleFrame(item: items.single))
        : _Grid(items: items, hidden: hidden, moreLabel: moreLabel);

    if (overlay != null) {
      content = Stack(
        alignment: Alignment.center,
        children: [content, overlay!],
      );
    }
    return content;
  }
}

class _SingleFrame extends StatelessWidget {
  const _SingleFrame({required this.item});

  final MediaItem item;

  @override
  Widget build(BuildContext context) {
    final size = item.size;

    if (MediaMessage.isThumbnail(size)) {
      // Concentric with the frame: the inner radius drops by the inset.
      const inner =
          MediaMessageTokens.radius - MediaMessageTokens.thumbnailPadding;
      return SizedBox.square(
        dimension: MediaMessageTokens.thumbnailMin,
        child: Padding(
          padding: const EdgeInsets.all(MediaMessageTokens.thumbnailPadding),
          child: ClipRRect(
            borderRadius: BorderRadius.circular(inner),
            child: item.builder(.cover),
          ),
        ),
      );
    }

    if (MediaMessage._isSkyscraper(size)) {
      return ClipRect(
        child: SizedBox(
          width: MediaMessageTokens.minScaleWidth,
          height: MediaMessageTokens.maxHeight,
          child: item.builder(.cover),
        ),
      );
    }

    return LayoutBuilder(
      builder: (context, constraints) {
        final cap = math.min(
          constraints.maxWidth.isFinite ? constraints.maxWidth : size.width,
          MediaMessageTokens.maxWidth,
        );
        final scale = MediaMessage._scale(size, cap);
        return ClipRect(
          child: SizedBox(
            width: size.width * scale,
            height: size.height * scale,
            child: item.builder(.cover),
          ),
        );
      },
    );
  }
}

class _Grid extends StatelessWidget {
  const _Grid({
    required this.items,
    required this.hidden,
    required this.moreLabel,
  });

  final List<MediaItem> items;
  final int hidden;
  final String Function(int hidden)? moreLabel;

  Widget _cell(int index) {
    final item = items[index];
    final isLast = index == items.length - 1;
    return RepaintBoundary(
      child: SizedBox(
        height: MediaMessageTokens.galleryCellHeight,
        child: ClipRect(
          child: Stack(
            fit: StackFit.expand,
            children: [
              item.builder(.cover),
              if (isLast && hidden > 0)
                IgnorePointer(
                  child: _MorePill(
                    label: moreLabel!(hidden),
                    blurred: item.blurred,
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    const gap = SizedBox.square(dimension: MediaMessageTokens.galleryGap);

    Widget row(List<int> cells) => Row(
      children: [
        for (final (i, cell) in cells.indexed) ...[
          if (i > 0) gap,
          Expanded(child: _cell(cell)),
        ],
      ],
    );

    final rows = switch (items.length) {
      2 => [
        [0, 1],
      ],
      3 => [
        [0, 1],
        [2],
      ],
      4 => [
        [0, 1],
        [2, 3],
      ],
      _ => [
        [0, 1],
        [2, 3],
        [4],
      ],
    };

    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (final (i, cells) in rows.indexed) ...[if (i > 0) gap, row(cells)],
      ],
    );
  }
}

class _MorePill extends StatelessWidget {
  const _MorePill({required this.label, required this.blurred});

  final String label;

  /// The cell's picture blurred, sized to the cell.
  final Widget? blurred;

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);
    return LayoutBuilder(
      builder: (context, cell) {
        final blurred = this.blurred;
        return Center(
          child: ClipRRect(
            borderRadius: BorderRadius.circular(
              MediaMessageTokens.galleryMoreRadius,
            ),
            child: Stack(
              alignment: Alignment.center,
              children: [
                // Simulates a backdrop blur. The pill only ever sits centered
                // over this cell's picture, so the picture's blurred version
                // laid out at cell size and clipped to the pill shows what a
                // BackdropFilter would, without reading back and blurring the
                // backdrop on every frame.
                if (blurred != null)
                  Positioned.fill(
                    child: OverflowBox(
                      minWidth: cell.maxWidth,
                      maxWidth: cell.maxWidth,
                      minHeight: cell.maxHeight,
                      maxHeight: cell.maxHeight,
                      child: blurred,
                    ),
                  ),
                ColoredBox(
                  color: palette.backgroundMaterial.quaternary,
                  child: Padding(
                    padding: MediaMessageTokens.galleryMorePadding,
                    child: Text(
                      label,
                      maxLines: 1,
                      style: typeScale.body.mini.style(
                        color: palette.text.primary,
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}
