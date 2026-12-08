// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/components/progress_ring/progress_ring.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../helpers.dart';

const _values = [0.0, 0.4, 1.0, null];

void main() {
  group('ProgressRing', () {
    testWidgets('renders every value', (tester) async {
      sizeView(tester, const Size(360, 120));
      await tester.pumpWidget(
        MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: testLightTheme,
          home: Scaffold(
            body: Center(
              child: Builder(
                builder: (context) {
                  final palette = SemanticPalette.of(context);
                  return Wrap(
                    spacing: 16,
                    children: [
                      for (final value in _values)
                        ProgressRing(
                          value: value,
                          size: 64,
                          strokeWidth: 4,
                          trackColor: palette.fill.secondary,
                          progressColor: palette.text.primary,
                        ),
                    ],
                  );
                },
              ),
            ),
          ),
        ),
      );
      // The indeterminate ring spins forever, so settle by a fixed time.
      await tester.pump(const Duration(milliseconds: 250));

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/progress_ring.png'),
      );
    });
  });
}
