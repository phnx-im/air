// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:typed_data';

import 'package:air/ds/components/avatar/avatar.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../helpers.dart';

void main() {
  testWidgets('falls back to the initial when the image fails to load', (
    tester,
  ) async {
    await tester.runAsync(() async {
      await tester.pumpWidget(
        MaterialApp(
          theme: testLightTheme,
          home: Avatar(
            displayName: 'alice',
            size: 40,
            image: MemoryImage(Uint8List.fromList(const [1, 2, 3])),
          ),
        ),
      );
      expect(find.text('A'), findsNothing);
      // Let the decode fail
      await Future<void>.delayed(const Duration(milliseconds: 100));
    });
    await tester.pump();

    expect(find.text('A'), findsOneWidget);
  });
}
