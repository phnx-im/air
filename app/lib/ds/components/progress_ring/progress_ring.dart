// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:math' as math;

import 'package:air/ds/components/progress_ring/progress_ring_tokens.dart';
import 'package:flutter/widgets.dart';

/// A circular progress ring: a track circle with a round-capped progress arc.
///
/// The arc starts at the top and sweeps clockwise as [value] grows. A null
/// [value] spins an arc of [ProgressRingTokens.indeterminateSweep] instead.
///
/// A pure renderer, callers that want [value] to glide animate it themselves.
class ProgressRing extends StatefulWidget {
  const ProgressRing({
    super.key,
    required this.value,
    required this.size,
    required this.strokeWidth,
    required this.trackColor,
    required this.progressColor,
  });

  /// Fraction complete, 0..1 (clamped). Null spins the indeterminate arc.
  final double? value;

  /// Outer diameter.
  final double size;

  /// Width of the track and the arc.
  final double strokeWidth;
  final Color trackColor;
  final Color progressColor;

  @override
  State<ProgressRing> createState() => _ProgressRingState();
}

class _ProgressRingState extends State<ProgressRing>
    with SingleTickerProviderStateMixin {
  AnimationController? _spin;

  @override
  void initState() {
    super.initState();
    _syncSpin();
  }

  @override
  void didUpdateWidget(ProgressRing old) {
    super.didUpdateWidget(old);
    _syncSpin();
  }

  // Runs the controller only while indeterminate.
  void _syncSpin() {
    if (widget.value == null) {
      _spin ??= AnimationController(
        vsync: this,
        duration: ProgressRingTokens.spinDuration,
      )..repeat();
    } else {
      _spin?.dispose();
      _spin = null;
    }
  }

  @override
  void dispose() {
    _spin?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    // Animation frames repaint only the ring, not the surrounding bubble.
    return RepaintBoundary(
      child: SizedBox.square(
        dimension: widget.size,
        child: CustomPaint(
          painter: _RingPainter(
            sweep:
                widget.value?.clamp(0.0, 1.0) ??
                ProgressRingTokens.indeterminateSweep,
            // Null exactly when a value is set, see _syncSpin.
            spin: _spin,
            strokeWidth: widget.strokeWidth,
            trackColor: widget.trackColor,
            progressColor: widget.progressColor,
          ),
        ),
      ),
    );
  }
}

class _RingPainter extends CustomPainter {
  _RingPainter({
    required this.sweep,
    required this.spin,
    required this.strokeWidth,
    required this.trackColor,
    required this.progressColor,
  }) : super(repaint: spin);

  /// Fraction of the circle the arc covers.
  final double sweep;

  /// Turns the arc's start past the top, repainting on every tick. Null keeps
  /// it at the top.
  final Animation<double>? spin;
  final double strokeWidth;
  final Color trackColor;
  final Color progressColor;

  @override
  void paint(Canvas canvas, Size size) {
    final center = size.center(Offset.zero);
    final radius = (size.shortestSide - strokeWidth) / 2;
    final turn = spin?.value ?? 0;

    canvas.drawCircle(
      center,
      radius,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = strokeWidth
        ..color = trackColor,
    );

    if (sweep <= 0) return;
    canvas.drawArc(
      Rect.fromCircle(center: center, radius: radius),
      -math.pi / 2 + 2 * math.pi * turn,
      2 * math.pi * sweep,
      false,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = strokeWidth
        ..strokeCap = StrokeCap.round
        ..color = progressColor,
    );
  }

  @override
  bool shouldRepaint(_RingPainter old) =>
      old.sweep != sweep ||
      old.spin != spin ||
      old.strokeWidth != strokeWidth ||
      old.trackColor != trackColor ||
      old.progressColor != progressColor;
}
