// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/patterns/media_message/media_message.dart';
import 'package:air/ds/patterns/media_message/media_message_tokens.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../helpers.dart';

const _colors = [
  Color(0xFFE57373),
  Color(0xFF64B5F6),
  Color(0xFF81C784),
  Color(0xFFFFB74D),
  Color(0xFFBA68C8),
];

MediaItem _item(int index, {Size size = const Size(1200, 800)}) => MediaItem(
  size: size,
  builder: (_) => ColoredBox(color: _colors[index % _colors.length]),
);

List<MediaItem> _items(int count) => [for (var i = 0; i < count; i++) _item(i)];

void main() {
  group('MediaMessage', () {
    /// Lays out [messages] side by side, each at the width it takes under
    /// [width].
    Widget buildSubject(List<MediaMessage> messages, {double width = 200}) =>
        MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: testLightTheme,
          home: Scaffold(
            body: Padding(
              padding: const EdgeInsets.all(16),
              child: Wrap(
                spacing: 16,
                runSpacing: 16,
                crossAxisAlignment: WrapCrossAlignment.start,
                children: [
                  for (final message in messages)
                    SizedBox(
                      width: MediaMessage.widthFor(
                        message.items,
                        maxWidth: width,
                      ),
                      child: ClipRRect(
                        borderRadius: BorderRadius.circular(12),
                        child: message,
                      ),
                    ),
                ],
              ),
            ),
          ),
        );

    testWidgets('renders single pictures', (tester) async {
      sizeView(tester, const Size(460, 240));
      await tester.pumpWidget(
        buildSubject([
          MediaMessage(items: _items(1)),
          MediaMessage(items: [_item(1, size: const Size(64, 64))]),
        ], width: 300),
      );
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/media_message_single.png'),
      );
    });

    testWidgets('renders every grid', (tester) async {
      sizeView(tester, const Size(700, 900));
      await tester.pumpWidget(
        buildSubject([
          for (final count in [2, 3, 4, 5]) MediaMessage(items: _items(count)),
          MediaMessage(
            items: [
              ..._items(3),
              // Lighter colors stand in for the blurred pictures behind the
              // pill.
              MediaItem(
                size: const Size(1200, 800),
                builder: (_) => ColoredBox(color: _colors[3]),
                blurred: const ColoredBox(color: Color(0xFFFFE0B2)),
              ),
              MediaItem(
                size: const Size(1200, 800),
                builder: (_) => ColoredBox(color: _colors[4]),
                blurred: const ColoredBox(color: Color(0xFFE1BEE7)),
              ),
            ],
            hidden: 6,
            moreLabel: (n) => '+$n more',
          ),
          MediaMessage(
            items: _items(4),
            overlay: const SizedBox.square(
              dimension: 48,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  color: Color(0xFFFFFFFF),
                  shape: BoxShape.circle,
                ),
              ),
            ),
          ),
        ], width: 300),
      );
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/media_message_grid.png'),
      );
    });

    group('widthFor', () {
      test('caps a single picture at the max width', () {
        final items = [_item(0, size: const Size(3000, 2000))];

        expect(
          MediaMessage.widthFor(items, maxWidth: 900),
          MediaMessageTokens.maxWidth,
        );
      });

      test('caps a grid at the max width', () {
        expect(
          MediaMessage.widthFor(_items(3), maxWidth: 900),
          MediaMessageTokens.maxWidth,
        );
      });

      test('stays below the cap on a narrow width', () {
        expect(MediaMessage.widthFor(_items(3), maxWidth: 300), 300);
        expect(MediaMessage.widthFor(_items(1), maxWidth: 300), 300);
      });

      test('keeps a thumbnail at its frame width', () {
        final items = [_item(0, size: const Size(64, 64))];

        expect(
          MediaMessage.widthFor(items, maxWidth: 900),
          MediaMessageTokens.thumbnailMin,
        );
      });
    });

    group('isThumbnail', () {
      test('is true when both sides are small', () {
        expect(MediaMessage.isThumbnail(const Size(64, 95)), isTrue);
      });

      test('is false when one side reaches the threshold', () {
        expect(MediaMessage.isThumbnail(const Size(96, 64)), isFalse);
        expect(MediaMessage.isThumbnail(const Size(64, 96)), isFalse);
      });
    });
  });
}
