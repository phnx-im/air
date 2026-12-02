// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/components/transfer_badge/transfer_badge.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../helpers.dart';

const _statuses = [
  TransferStatus(TransferPhase.processing),
  TransferStatus(TransferPhase.uploading, progress: 0.4),
  TransferStatus(TransferPhase.uploadFailed),
  TransferStatus(TransferPhase.notDownloaded),
  TransferStatus(TransferPhase.downloading, progress: 0.7),
  TransferStatus(TransferPhase.downloadFailed),
  TransferStatus(TransferPhase.expired),
];

void main() {
  group('TransferBadge', () {
    Widget buildSubject(Widget child, {Color? background}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: testLightTheme,
      home: Scaffold(
        body: ColoredBox(
          color: background ?? const Color(0xFFFFFFFF),
          child: Center(child: child),
        ),
      ),
    );

    for (final style in TransferBadgeStyle.values) {
      testWidgets('renders every phase (${style.name})', (tester) async {
        sizeView(tester, const Size(700, 160));
        await tester.pumpWidget(
          buildSubject(
            Wrap(
              spacing: 8,
              children: [
                for (final status in _statuses)
                  TransferBadge(status: status, style: style, onTap: () {}),
              ],
            ),
            background: style == TransferBadgeStyle.overlay
                ? const Color(0xFF6A8CAF)
                : null,
          ),
        );
        // The processing ring spins forever, so settle by a fixed time.
        await tester.pump(const Duration(milliseconds: 500));

        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/transfer_badge_${style.name}.png'),
        );
      });
    }

    testWidgets('reports a tap', (tester) async {
      var taps = 0;
      await tester.pumpWidget(
        buildSubject(
          TransferBadge(
            status: const TransferStatus(TransferPhase.notDownloaded),
            style: TransferBadgeStyle.plain,
            onTap: () => taps++,
          ),
        ),
      );

      await tester.tap(find.byType(TransferBadge));
      await tester.pump();

      expect(taps, 1);
    });

    testWidgets('ignores taps while processing', (tester) async {
      var taps = 0;
      await tester.pumpWidget(
        buildSubject(
          TransferBadge(
            status: const TransferStatus(TransferPhase.processing),
            style: TransferBadgeStyle.plain,
            onTap: () => taps++,
          ),
        ),
      );

      await tester.tap(find.byType(TransferBadge), warnIfMissed: false);
      await tester.pump();

      expect(taps, 0);
    });
  });
}
