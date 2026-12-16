// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:air/core/core.dart';
import 'package:air/ds/patterns/qr_share_image/qr_share_image.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../helpers.dart';

/// A code of three finder patterns, which is all a golden needs.
QrCodeModules _modules() {
  const width = 21;
  bool finder(int x, int y) {
    for (final (fx, fy) in const [(0, 0), (14, 0), (0, 14)]) {
      final dx = x - fx;
      final dy = y - fy;
      if (dx < 0 || dy < 0 || dx > 6 || dy > 6) continue;
      final ring = [dx, dy, 6 - dx, 6 - dy].reduce((a, b) => a < b ? a : b);
      return ring != 1;
    }
    return (x + y).isEven && x > 7 && y > 7;
  }

  return QrCodeModules(
    width: width,
    dark: [
      for (var y = 0; y < width; y += 1)
        for (var x = 0; x < width; x += 1) finder(x, y),
    ],
  );
}

/// Modules without symmetry, which tells a code painted in the wrong order or
/// turned on its side apart from the right one.
QrCodeModules _asymmetricModules() {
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
  group('renderQrShareImage', () {
    Future<ui.Image> render(
      WidgetTester tester, {
      required Brightness brightness,
      String label = 'ellie',
      QrCodeModules? modules,
    }) async {
      late BuildContext context;
      await tester.pumpWidget(
        MaterialApp(
          theme: testThemeData(brightness),
          home: Scaffold(
            body: Builder(
              builder: (builderContext) {
                context = builderContext;
                return const SizedBox();
              },
            ),
          ),
        ),
      );
      final image = await tester.runAsync(() async {
        final png = await renderQrShareImage(
          context,
          modules: modules ?? _modules(),
          label: label,
          caption: 'Scan this code to chat with me on Air.',
        );
        final codec = await ui.instantiateImageCodec(png);
        final frame = await codec.getNextFrame();
        codec.dispose();
        return frame.image;
      });
      addTearDown(image!.dispose);
      return image;
    }

    Future<Uint8List> pixels(WidgetTester tester, ui.Image image) async {
      final bytes = await tester.runAsync(
        () => image.toByteData(format: .rawRgba),
      );
      return bytes!.buffer.asUint8List();
    }

    testWidgets('renders correctly', (tester) async {
      final image = await render(tester, brightness: .light);

      expect(image.width, 960);
      await expectLater(image, matchesGoldenFile('goldens/qr_share_image.png'));
    });

    testWidgets('paints each module where the reader looks for it', (
      tester,
    ) async {
      final modules = _asymmetricModules();
      final image = await render(tester, brightness: .light, modules: modules);
      final rgba = await pixels(tester, image);

      bool isDark(double x, double y) {
        const scale = QrShareImageTokens.pixelRatio;
        final offset =
            ((y * scale).floor() * image.width + (x * scale).floor()) * 4;
        final luma = (rgba[offset] + rgba[offset + 1] + rgba[offset + 2]) / 3;
        return luma < 128;
      }

      const left = (QrShareImageTokens.width - QrShareImageTokens.qrSize) / 2;
      final top =
          QrShareImageTokens.padding.top +
          QrShareImageTokens.markSize +
          QrShareImageTokens.markGap;
      final module = QrShareImageTokens.qrSize / modules.width;
      for (var row = 0; row < modules.width; row += 1) {
        for (var column = 0; column < modules.width; column += 1) {
          expect(
            isDark(left + (column + 0.5) * module, top + (row + 0.5) * module),
            modules.dark[row * modules.width + column],
            reason: 'module in row $row, column $column',
          );
        }
      }
    });

    testWidgets('stays light in the dark theme', (tester) async {
      final light = await render(tester, brightness: .light);
      final dark = await render(tester, brightness: .dark);

      expect(dark.height, light.height);
      expect(await pixels(tester, dark), await pixels(tester, light));
    });

    testWidgets('cuts a long label after two lines', (tester) async {
      final short = await render(tester, brightness: .light);
      final long = await render(
        tester,
        brightness: .light,
        label: 'a_long_username_that_wraps_onto_a_second_line_and_beyond',
      );
      final longer = await render(
        tester,
        brightness: .light,
        label:
            'a_much_longer_username_that_would_wrap_onto_a_third_line_and_'
            'then_a_fourth_one_if_nothing_cut_it',
      );

      expect(long.height, greaterThan(short.height));
      expect(longer.height, long.height);
    });
  });
}
