// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:air/ds/foundations/foundations.dart';
import 'package:material_ui/material_ui.dart';

import 'product_shot_device.dart';
import 'product_shot_frame.dart';

/// The store canvas: a headline above the device.
///
/// Phones sit on a plain light background, desktop windows on [mesh]. The
/// canvas is the same in light and dark, only the app inside follows
/// [brightness].
class ProductShot extends StatelessWidget {
  const ProductShot({
    super.key,
    required this.size,
    required this.title,
    required this.device,
    required this.mesh,
    required this.child,
    this.brightness = Brightness.light,
  });

  final Size size;

  /// The headline. `**...**` marks bold runs, line breaks are kept.
  final String title;
  final ProductShotDevice device;
  final ShotMesh mesh;
  final Widget child;
  final Brightness brightness;

  @override
  Widget build(BuildContext context) {
    final w = size.width;
    final geometry = ProductShotGeometry(canvasSize: size, device: device);
    final isPhone = geometry.isPhone;

    return SizedBox.fromSize(
      size: size,
      child: Stack(
        clipBehavior: .hardEdge,
        children: [
          Positioned.fill(
            child: isPhone
                ? ColoredBox(color: Primitive.neutral(NeutralShade.s50))
                : CustomPaint(painter: _MeshPainter(mesh)),
          ),
          // The headline is centered in a fixed zone, so the device stays put
          // whether it takes one line or two.
          Positioned(
            top: w * (isPhone ? 0.08 : 0.04),
            height: w * (isPhone ? 0.26 : 0.075),
            left: w * (isPhone ? 0.09 : 0.12),
            right: w * (isPhone ? 0.09 : 0.12),
            child: Center(
              child: _ShotHeadline(
                text: title,
                fontSize: w / (isPhone ? 17 : 33),
                letterSpacing: -w * (isPhone ? 0.0004 : 0.0002),
                color: Primitive.neutral(
                  isPhone ? NeutralShade.s900 : NeutralShade.s50,
                ),
              ),
            ),
          ),
          Positioned(
            top: geometry.screenTop - geometry.bezel,
            left: (w - geometry.size.width) / 2,
            child: ProductShotDeviceFrame(
              geometry: geometry,
              brightness: brightness,
              child: child,
            ),
          ),
        ],
      ),
    );
  }
}

/// One text block, regular weight, with `**...**` runs in bold.
class _ShotHeadline extends StatelessWidget {
  const _ShotHeadline({
    required this.text,
    required this.fontSize,
    required this.letterSpacing,
    required this.color,
  });

  final String text;
  final double fontSize;
  final double letterSpacing;
  final Color color;

  @override
  Widget build(BuildContext context) {
    final parts = text.split('**');
    return Text.rich(
      TextSpan(
        children: [
          for (final (i, part) in parts.indexed)
            TextSpan(
              text: part,
              // Odd parts sit between a pair of `**`.
              style: i.isOdd ? const TextStyle(fontWeight: .w700) : null,
            ),
        ],
      ),
      textAlign: .center,
      style: TextStyle(
        fontSize: fontSize,
        fontWeight: .w400,
        height: 1.25,
        letterSpacing: letterSpacing,
        color: color,
      ),
    );
  }
}

/// A desktop canvas background: soft spots of color over a base.
class ShotMesh {
  const ShotMesh({required this.base, required this.spots});

  final Color base;

  /// One color per spot of [_meshSpots], in order.
  final List<Color> spots;
}

/// Where a mesh spot sits, as fractions of the canvas, and how far out it
/// fades, as a fraction of its radius.
typedef _MeshSpot = ({double x, double y, double fade});

const List<_MeshSpot> _meshSpots = [
  (x: 0.12, y: 0.18, fade: 0.55),
  (x: 0.88, y: 0.12, fade: 0.50),
  (x: 0.78, y: 0.92, fade: 0.55),
  (x: 0.08, y: 0.96, fade: 0.50),
];

/// Paints a [ShotMesh] like the CSS `radial-gradient(at x y, color 0,
/// transparent fade)` layers of the store shot mockup: elliptical spots sized
/// to the farthest corner, the first spot on top.
class _MeshPainter extends CustomPainter {
  _MeshPainter(this.mesh) : assert(mesh.spots.length == _meshSpots.length);

  final ShotMesh mesh;

  @override
  void paint(Canvas canvas, Size size) {
    final bounds = Offset.zero & size;
    canvas.drawRect(bounds, Paint()..color = mesh.base);

    for (final (i, spot) in _meshSpots.indexed.toList().reversed) {
      final center = Offset(spot.x * size.width, spot.y * size.height);
      // CSS sizes a farthest-corner ellipse like a farthest-side one, scaled
      // by sqrt(2) so it passes through the corner.
      final rx = math.sqrt2 * math.max(center.dx, size.width - center.dx);
      final ry = math.sqrt2 * math.max(center.dy, size.height - center.dy);
      final color = mesh.spots[i];

      canvas.save();
      canvas.translate(center.dx, center.dy);
      canvas.scale(rx, ry);
      canvas.drawRect(
        bounds.shift(-center).scale(1 / rx, 1 / ry),
        Paint()
          ..shader = ui.Gradient.radial(
            Offset.zero,
            1,
            [color, color.withAlpha(0)],
            [0, spot.fade],
          ),
      );
      canvas.restore();
    }
  }

  @override
  bool shouldRepaint(_MeshPainter oldDelegate) => oldDelegate.mesh != mesh;
}

extension on Rect {
  Rect scale(double sx, double sy) =>
      Rect.fromLTRB(left * sx, top * sy, right * sx, bottom * sy);
}
