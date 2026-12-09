// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:flutter/widgets.dart';

import 'package:air/ds/foundations/icons.dart';
import 'package:air/ds/patterns/drop_overlay/drop_overlay_tokens.dart';

/// Covers an area while files are dragged over it. A card holds a dashed drop
/// area, which centers an upload glyph over a [label].
///
/// Pure function of its [tokens]. The host sizes and places it and handles the
/// drop. The overlay ignores pointers.
class DropOverlay extends StatelessWidget {
  const DropOverlay({super.key, required this.tokens, required this.label});

  final DropOverlayTokens tokens;
  final String label;

  @override
  Widget build(BuildContext context) {
    final t = tokens;
    return IgnorePointer(
      child: Padding(
        padding: t.margin,
        child: DecoratedBox(
          decoration: BoxDecoration(
            color: t.fill,
            borderRadius: BorderRadius.circular(t.outerRadius),
          ),
          child: Padding(
            padding: t.inset,
            child: CustomPaint(
              painter: _DashedOutlinePainter(
                color: t.borderColor,
                width: t.borderWidth,
                radius: t.radius,
                dash: t.dashLength,
                gap: t.dashGap,
              ),
              child: Center(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    AppIcon.upload(size: t.iconSize, color: t.iconColor),
                    SizedBox(height: t.gap),
                    Text(
                      label,
                      textAlign: TextAlign.center,
                      style: t.labelStyle,
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Strokes a rounded rect as dashes, inset by half the stroke. The line then
/// sits inside the bounds like a [Border] does.
class _DashedOutlinePainter extends CustomPainter {
  const _DashedOutlinePainter({
    required this.color,
    required this.width,
    required this.radius,
    required this.dash,
    required this.gap,
  });

  final Color color;
  final double width;
  final double radius;
  final double dash;
  final double gap;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = (Offset.zero & size).deflate(width / 2);
    final path = Path()
      ..addRRect(RRect.fromRectAndRadius(rect, Radius.circular(radius)));
    final paint = Paint()
      ..color = color
      ..strokeWidth = width
      ..style = PaintingStyle.stroke;
    for (final metric in path.computeMetrics()) {
      for (var d = 0.0; d < metric.length; d += dash + gap) {
        canvas.drawPath(metric.extractPath(d, d + dash), paint);
      }
    }
  }

  @override
  bool shouldRepaint(_DashedOutlinePainter old) =>
      old.color != color ||
      old.width != width ||
      old.radius != radius ||
      old.dash != dash ||
      old.gap != gap;
}
