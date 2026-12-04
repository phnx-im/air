// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/media_message/file_message.dart';
import 'package:air/ds/patterns/message_bubble/message_bubble_tokens.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../helpers.dart';

const _cases = [
  (tile: true, filename: 'quarterly-report.pdf'),
  (tile: false, filename: 'quarterly-report.pdf'),
  (
    tile: true,
    filename: 'a-very-long-file-name-that-does-not-fit-in-the-bubble.pdf',
  ),
];

void main() {
  group('FileMessage', () {
    testWidgets('renders tile, plain and long name', (tester) async {
      sizeView(tester, const Size(300, 260));
      await tester.pumpWidget(
        MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: testLightTheme,
          home: Scaffold(
            body: Align(
              alignment: Alignment.topLeft,
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Builder(
                  builder: (context) {
                    final palette = SemanticPalette.of(context);
                    return Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      spacing: 16,
                      children: [
                        for (final c in _cases)
                          Container(
                            width: 240,
                            padding: c.tile
                                ? const EdgeInsets.all(4)
                                : MessageBubbleTokens.padding,
                            decoration: BoxDecoration(
                              color: palette.backgroundElevated.secondary,
                              borderRadius: BorderRadius.circular(
                                MessageBubbleTokens.radius,
                              ),
                            ),
                            child: FileMessage(
                              filename: c.filename,
                              meta: 'PDF • 2.4 MB',
                              tile: c.tile,
                              leading: AppIcon(
                                type: AppIconType.file,
                                size: 24,
                                color: palette.text.secondary,
                              ),
                            ),
                          ),
                      ],
                    );
                  },
                ),
              ),
            ),
          ),
        ),
      );

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/file_message.png'),
      );
    });
  });
}
