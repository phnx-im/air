// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/components/mention_pill/mention_pill.dart';
import 'package:air/ds/components/mention_pill/mention_pill_tokens.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

WidgetSpan _pill(String name) => WidgetSpan(
  alignment: .baseline,
  baseline: .alphabetic,
  child: MentionPill(name: name),
);

Future<Color?> _darkLabelColor(
  WidgetTester tester,
  MentionPillVariant variant,
) async {
  await tester.pumpWidget(
    MediaQuery(
      data: const MediaQueryData(platformBrightness: .dark),
      child: Directionality(
        textDirection: .ltr,
        child: MentionPill(name: 'Simone', variant: variant),
      ),
    ),
  );
  return tester.widget<Text>(find.text('@Simone')).style?.color;
}

void main() {
  testWidgets('pills on consecutive lines keep their fills apart', (
    tester,
  ) async {
    await tester.pumpWidget(
      Directionality(
        textDirection: .ltr,
        child: Align(
          alignment: .topLeft,
          child: SizedBox(
            width: 100,
            child: Text.rich(
              TextSpan(
                children: [
                  _pill('Simone'),
                  const TextSpan(text: ' '),
                  _pill('Konrad'),
                ],
              ),
            ),
          ),
        ),
      ),
    );

    final fills = find.descendant(
      of: find.byType(MentionPill),
      matching: find.byType(DecoratedBox),
    );
    final first = tester.getRect(fills.at(0));
    final second = tester.getRect(fills.at(1));

    expect(second.top, greaterThan(first.top), reason: 'pills must wrap');
    expect(second.top - first.bottom, greaterThanOrEqualTo(1));
  });

  testWidgets('dark mentions of others show the link color as is', (
    tester,
  ) async {
    final color = await _darkLabelColor(tester, .other);

    expect(color, darkSemanticPalette.function.link);
  });

  testWidgets('dark mentions of the reader show the mention color as is', (
    tester,
  ) async {
    final color = await _darkLabelColor(tester, .me);

    expect(color, darkSemanticPalette.function.mention.primary);
  });

  test('mentions of the reader fill with the mention chip as is', () {
    for (final palette in [lightSemanticPalette, darkSemanticPalette]) {
      expect(
        MentionPillTokens.fill(palette, .me),
        palette.function.mention.secondary,
      );
    }
  });

  for (final (description, onTap, cursor) in [
    (
      'pills with a tap action show the click cursor',
      () {},
      SystemMouseCursors.click,
    ),
    (
      'pills without a tap action keep the default cursor',
      null,
      SystemMouseCursors.basic,
    ),
  ]) {
    testWidgets(description, (tester) async {
      await tester.pumpWidget(
        Directionality(
          textDirection: .ltr,
          child: Center(
            child: MentionPill(name: 'Simone', onTap: onTap),
          ),
        ),
      );

      final pointer = await tester.createGesture(kind: .mouse, pointer: 1);
      await pointer.addPointer(
        location: tester.getCenter(find.byType(MentionPill)),
      );
      addTearDown(pointer.removePointer);
      await tester.pump();

      expect(
        RendererBinding.instance.mouseTracker.debugDeviceActiveCursor(1),
        cursor,
      );
    });
  }
}
