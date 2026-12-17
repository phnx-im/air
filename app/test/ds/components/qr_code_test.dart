// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:ui' as ui;

import 'package:air/core/core.dart';
import 'package:air/ds/components/qr_code/qr_code.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

/// Modules without symmetry, which tells a code painted in the wrong order or
/// turned on its side apart from the right one.
QrCodeModules _modules() {
  const width = 21;
  return QrCodeModules(
    width: width,
    dark: [
      for (var row = 0; row < width; row += 1)
        for (var column = 0; column < width; column += 1)
          (3 * column + 7 * row) % 5 < 2,
    ],
  );
}

void main() {
  group('QrCodeView', () {
    testWidgets('paints each module where the reader looks for it', (
      tester,
    ) async {
      final modules = _modules();
      const module = 10.0;
      final size = modules.width * module;
      final boundary = GlobalKey();
      await tester.pumpWidget(
        Center(
          child: RepaintBoundary(
            key: boundary,
            child: QrCodeView(modules: modules, size: size),
          ),
        ),
      );

      final pixels = await tester.runAsync(() async {
        final render =
            boundary.currentContext!.findRenderObject()!
                as RenderRepaintBoundary;
        final image = await render.toImage();
        try {
          final bytes = await image.toByteData(
            format: ui.ImageByteFormat.rawRgba,
          );
          return (image.width, bytes!.buffer.asUint8List());
        } finally {
          image.dispose();
        }
      });
      final (imageWidth, rgba) = pixels!;

      bool isDark(double x, double y) {
        final offset = (y.floor() * imageWidth + x.floor()) * 4;
        final luma = (rgba[offset] + rgba[offset + 1] + rgba[offset + 2]) / 3;
        return luma < 128;
      }

      const origin = QrCodeTokens.quietZone + module / 2;
      for (var row = 0; row < modules.width; row += 1) {
        for (var column = 0; column < modules.width; column += 1) {
          expect(
            isDark(origin + column * module, origin + row * module),
            modules.dark[row * modules.width + column],
            reason: 'module in row $row, column $column',
          );
        }
      }
    });
  });
}
