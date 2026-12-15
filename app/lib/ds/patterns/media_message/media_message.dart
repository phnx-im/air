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
/// 2 to [MediaMessageTokens.maxCells] items form a grid of square cropped
/// cells, two or three per row. Three items put one large square beside two
/// small ones stacked. With [hidden] pictures, a "more" pill sits
/// centered over the last row.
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
    if (items.length != 1) {
      return math.min(maxWidth, MediaMessageTokens.maxWidth);
    }
    return singleWidthFor(items.single.size, maxWidth: maxWidth);
  }

  /// Width a single picture of [size] takes under [maxWidth], capped at
  /// [MediaMessageTokens.maxWidth].
  static double singleWidthFor(Size size, {required double maxWidth}) {
    final cap = math.min(maxWidth, MediaMessageTokens.maxWidth);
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

  @override
  Widget build(BuildContext context) {
    const gap = SizedBox.square(dimension: MediaMessageTokens.galleryGap);

    Widget cells(List<int> cells, Widget Function(MediaItem item) cell) => Row(
      children: [
        for (final (i, index) in cells.indexed) ...[
          if (i > 0) gap,
          Expanded(
            child: AspectRatio(aspectRatio: 1, child: cell(items[index])),
          ),
        ],
      ],
    );

    Widget cell(MediaItem item) =>
        RepaintBoundary(child: ClipRect(child: item.builder(.cover)));

    if (items.length == 3) return _threeCells(cell);

    Widget row(List<int> indices) => cells(indices, cell);

    // The pill sits centered over the whole last row.
    Widget lastRow(List<int> indices) => Stack(
      children: [
        row(indices),
        Positioned.fill(
          child: IgnorePointer(
            child: _MorePill(
              label: moreLabel!(hidden),
              backdrop: cells(
                indices,
                (item) => item.blurred ?? const SizedBox.shrink(),
              ),
            ),
          ),
        ),
      ],
    );

    final rows = switch (items.length) {
      2 => [
        [0, 1],
      ],
      4 => [
        [0, 1],
        [2, 3],
      ],
      _ => [
        [0, 1],
        [2, 3, 4],
      ],
    };

    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (final (i, cells) in rows.indexed) ...[
          if (i > 0) gap,
          if (i == rows.length - 1 && hidden > 0)
            lastRow(cells)
          else
            row(cells),
        ],
      ],
    );
  }

  /// A square beside two equal squares stacked: a + gap + b = width and
  /// 2b + gap = a.
  Widget _threeCells(Widget Function(MediaItem item) cell) => LayoutBuilder(
    builder: (context, constraints) {
      const gap = MediaMessageTokens.galleryGap;
      final b = (constraints.maxWidth - 2 * gap) / 3;
      final a = 2 * b + gap;
      Widget square(int index, double side) =>
          SizedBox.square(dimension: side, child: cell(items[index]));
      return Row(
        mainAxisSize: .min,
        crossAxisAlignment: .start,
        children: [
          square(0, a),
          const SizedBox(width: gap),
          Column(
            mainAxisSize: .min,
            children: [
              square(1, b),
              const SizedBox(height: gap),
              square(2, b),
            ],
          ),
        ],
      );
    },
  );
}

class _MorePill extends StatelessWidget {
  const _MorePill({required this.label, required this.backdrop});

  final String label;

  /// The row's pictures blurred, laid out at row size.
  final Widget backdrop;

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);
    return LayoutBuilder(
      builder: (context, row) {
        return Center(
          child: ClipRRect(
            borderRadius: BorderRadius.circular(
              MediaMessageTokens.galleryMoreRadius,
            ),
            child: Stack(
              alignment: Alignment.center,
              children: [
                // Simulates a backdrop blur. The pill only ever sits centered
                // over the last row, so the row's blurred pictures laid out at
                // row size and clipped to the pill show what a BackdropFilter
                // would, without reading back and blurring the backdrop on
                // every frame.
                Positioned.fill(
                  child: OverflowBox(
                    minWidth: row.maxWidth,
                    maxWidth: row.maxWidth,
                    minHeight: row.maxHeight,
                    maxHeight: row.maxHeight,
                    child: backdrop,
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
