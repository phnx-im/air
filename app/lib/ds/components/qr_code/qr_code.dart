// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/core/core.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:flutter/widgets.dart';

/// Colors and geometry of a QR code.
///
/// The code is dark on light in every theme. Some camera apps read only dark
/// codes on a light background, and the code has to work in those too.
abstract final class QrCodeTokens {
  static Color get dark => lightSemanticPalette.text.primary;
  static Color get light => lightSemanticPalette.backgroundElevated.primary;

  /// Light margin around the modules, which readers need to find the code.
  static const double quietZone = S.s12;

  static const double radius = CornerRadius.px8;
}

/// A QR code on a light tile that holds its quiet zone.
class QrCodeView extends StatelessWidget {
  const QrCodeView({super.key, required this.modules, required this.size});

  final QrCodeModules modules;

  /// Edge of the modules, without the quiet zone.
  final double size;

  @override
  Widget build(BuildContext context) {
    return DecoratedBox(
      decoration: BoxDecoration(
        color: QrCodeTokens.light,
        borderRadius: BorderRadius.circular(QrCodeTokens.radius),
      ),
      child: Padding(
        padding: const EdgeInsets.all(QrCodeTokens.quietZone),
        // The painter walks every module. Its own layer keeps scrolling and
        // hover effects around the code from painting it again.
        child: RepaintBoundary(
          child: CustomPaint(
            size: Size.square(size),
            painter: QrCodePainter(modules: modules, color: QrCodeTokens.dark),
          ),
        ),
      ),
    );
  }
}

/// Paints the dark modules of a QR code into a square.
///
/// The modules go into one path. Adjacent modules then share their edges, and
/// no hairline seams show between them at fractional sizes.
class QrCodePainter extends CustomPainter {
  const QrCodePainter({required this.modules, required this.color});

  final QrCodeModules modules;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final width = modules.width;
    if (width == 0) return;
    final module = size.shortestSide / width;
    final path = Path();
    for (var row = 0; row < width; row++) {
      var column = 0;
      while (column < width) {
        if (!modules.dark[row * width + column]) {
          column++;
          continue;
        }
        final start = column;
        while (column < width && modules.dark[row * width + column]) {
          column++;
        }
        path.addRect(
          Rect.fromLTRB(
            start * module,
            row * module,
            column * module,
            (row + 1) * module,
          ),
        );
      }
    }
    canvas.drawPath(path, Paint()..color = color);
  }

  @override
  bool shouldRepaint(QrCodePainter oldDelegate) =>
      oldDelegate.modules != modules || oldDelegate.color != color;
}
