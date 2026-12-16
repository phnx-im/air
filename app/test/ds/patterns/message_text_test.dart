// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/patterns/message_text/message_text.dart';
import 'package:air/ds/patterns/message_text/message_text_tokens.dart';
import 'package:air/l10n/l10n.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../helpers.dart';

void main() {
  group('MessageText', () {
    String lines(int count, [String prefix = 'line']) =>
        List.generate(count, (i) => '$prefix $i').join('\n');

    Widget buildSubject(
      List<Widget> blocks, {
      double? collapsedHeight = 200,
      bool jumbo = false,
    }) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: testLightTheme,
      localizationsDelegates: appLocalizationsDelegates,
      home: Scaffold(
        body: SingleChildScrollView(
          child: Align(
            alignment: .topLeft,
            child: SizedBox(
              width: 300,
              child: MessageText(
                isSelf: false,
                blocks: blocks,
                jumbo: jumbo,
                collapsedHeight: collapsedHeight,
              ),
            ),
          ),
        ),
      ),
    );

    Finder toggle(String label) => find.bySemanticsLabel(label);

    Future<double> measureLineHeight(WidgetTester tester) async {
      await tester.pumpWidget(
        buildSubject([const Text('x', key: Key('probe'))]),
      );
      return tester.getSize(find.byKey(const Key('probe'))).height;
    }

    double top(WidgetTester tester, Finder finder) =>
        tester.getTopLeft(finder).dy -
        tester.getTopLeft(find.byType(MessageText)).dy;

    double shownHeight(WidgetTester tester, String label) =>
        top(tester, find.text(label)) - MessageTextTokens.blockGap;

    void expectCutBetweenLines(
      WidgetTester tester,
      Finder finder,
      double cut, {
      required int count,
    }) {
      final paragraphTop = top(tester, finder);
      final height = tester.getSize(finder).height;
      if (cut <= paragraphTop || cut >= paragraphTop + height) return;
      final into = (cut - paragraphTop) / (height / count);
      expect(into, closeTo(into.roundToDouble(), 0.01));
    }

    testWidgets('leaves a body that fits alone', (tester) async {
      final lineHeight = await measureLineHeight(tester);
      await tester.pumpWidget(buildSubject([Text(lines(3))]));

      expect(toggle('Show more'), findsNothing);
      expect(
        tester.getSize(find.byType(MessageText)).height,
        closeTo(3 * lineHeight, 0.01),
      );
    });

    testWidgets('never collapses without a collapsed height', (tester) async {
      await tester.pumpWidget(
        buildSubject([Text(lines(40))], collapsedHeight: null),
      );

      expect(toggle('Show more'), findsNothing);
    });

    testWidgets('never collapses a jumbo body', (tester) async {
      await tester.pumpWidget(buildSubject([Text(lines(40))], jumbo: true));

      expect(toggle('Show more'), findsNothing);
    });

    testWidgets('cuts a long body at the last whole line above the height', (
      tester,
    ) async {
      final lineHeight = await measureLineHeight(tester);
      await tester.pumpWidget(
        buildSubject([Text(lines(40), key: const Key('body'))]),
      );

      expect(toggle('Show more'), findsOneWidget);
      final cut = shownHeight(tester, 'Show more');
      expect(cut, lessThanOrEqualTo(200));
      expect(cut, greaterThan(200 - lineHeight));
      expectCutBetweenLines(
        tester,
        find.byKey(const Key('body')),
        cut,
        count: 40,
      );
    });

    testWidgets('expands in place and collapses again', (tester) async {
      await tester.pumpWidget(
        buildSubject([Text(lines(40), key: const Key('body'))]),
      );
      final collapsed = tester.getSize(find.byType(MessageText)).height;

      await tester.tap(find.text('Show more'));
      await tester.pump();

      expect(toggle('Show less'), findsOneWidget);
      expect(
        shownHeight(tester, 'Show less'),
        tester.getSize(find.byKey(const Key('body'))).height,
      );

      await tester.tap(find.text('Show less'));
      await tester.pump();

      expect(toggle('Show more'), findsOneWidget);
      expect(tester.getSize(find.byType(MessageText)).height, collapsed);
    });

    testWidgets('keeps a body only a toggle over the height whole', (
      tester,
    ) async {
      final lineHeight = await measureLineHeight(tester);
      final fitting = (200 / lineHeight).floor();
      await tester.pumpWidget(buildSubject([Text(lines(fitting + 1))]));

      expect(toggle('Show more'), findsNothing);
    });

    testWidgets('cuts between the lines of every block beside it', (
      tester,
    ) async {
      // Table cells with different line heights.
      await tester.pumpWidget(
        buildSubject([
          Text(lines(2, 'intro')),
          Row(
            crossAxisAlignment: .start,
            children: [
              Expanded(child: Text(lines(30, 'left'), key: const Key('l'))),
              Expanded(
                child: Text(
                  lines(30, 'right'),
                  key: const Key('r'),
                  style: const TextStyle(fontSize: 20, height: 1.55),
                ),
              ),
            ],
          ),
        ]),
      );

      final cut = shownHeight(tester, 'Show more');
      expect(cut, lessThanOrEqualTo(200));
      expectCutBetweenLines(tester, find.byKey(const Key('l')), cut, count: 30);
      expectCutBetweenLines(tester, find.byKey(const Key('r')), cut, count: 30);
    });

    testWidgets('moves the cut when an edit changes the lines', (tester) async {
      await tester.pumpWidget(
        buildSubject([Text(lines(40), key: const Key('body'))]),
      );
      final before = shownHeight(tester, 'Show more');

      await tester.pumpWidget(
        buildSubject([
          Text(
            lines(40),
            key: const Key('body'),
            style: const TextStyle(fontSize: 20, height: 1.55),
          ),
        ]),
      );

      final after = shownHeight(tester, 'Show more');
      expect(after, isNot(before));
      expectCutBetweenLines(
        tester,
        find.byKey(const Key('body')),
        after,
        count: 40,
      );
    });

    testWidgets('keeps a mention above the cut tappable', (tester) async {
      var tapped = false;
      await tester.pumpWidget(
        buildSubject([
          Text.rich(
            TextSpan(
              children: [
                WidgetSpan(
                  child: GestureDetector(
                    onTap: () => tapped = true,
                    child: const Text('@Alice'),
                  ),
                ),
                TextSpan(text: '\n${lines(40)}'),
              ],
            ),
          ),
        ]),
      );

      expect(toggle('Show more'), findsOneWidget);
      await tester.tap(find.text('@Alice'));
      expect(tapped, isTrue);
    });

    Widget buildIntrinsic(int lineCount) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: testLightTheme,
      localizationsDelegates: appLocalizationsDelegates,
      home: Scaffold(
        body: SingleChildScrollView(
          child: Align(
            alignment: .topLeft,
            child: IntrinsicWidth(
              child: MessageText(
                isSelf: false,
                blocks: [
                  Text(
                    lines(lineCount, 'x').replaceAll(RegExp(r' \d+'), ''),
                    key: const Key('body'),
                  ),
                ],
                collapsedHeight: 200,
              ),
            ),
          ),
        ),
      ),
    );

    testWidgets('fits the toggle on one line inside an intrinsic width', (
      tester,
    ) async {
      final lineHeight = await measureLineHeight(tester);
      await tester.pumpWidget(buildIntrinsic(40));

      expect(
        tester.getSize(find.text('Show more')).height,
        lessThan(2 * lineHeight),
      );
    });

    testWidgets('keeps a narrow body that fits narrow', (tester) async {
      await tester.pumpWidget(buildIntrinsic(3));

      expect(toggle('Show more'), findsNothing);
      expect(
        tester.getSize(find.byType(MessageText)).width,
        tester.getSize(find.byKey(const Key('body'))).width,
      );
    });

    testWidgets('lets no tap through to the hidden part', (tester) async {
      var tapped = false;
      await tester.pumpWidget(
        buildSubject([
          Text(lines(40)),
          GestureDetector(
            onTap: () => tapped = true,
            child: const Text('hidden'),
          ),
        ]),
      );

      await tester.tap(find.text('hidden'), warnIfMissed: false);
      expect(tapped, isFalse);
    });
  });
}
