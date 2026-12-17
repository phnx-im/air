// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/features/navigation/app_router.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  group('popPagelessRoute', () {
    late GlobalKey<NavigatorState> navigatorKey;

    NavigatorState navigator() => navigatorKey.currentState!;

    Future<void> pumpPage(WidgetTester tester) async {
      navigatorKey = GlobalKey<NavigatorState>();
      await tester.pumpWidget(
        MaterialApp(
          home: Navigator(
            key: navigatorKey,
            pages: const [MaterialPage(child: Text('page'))],
            onDidRemovePage: (_) {},
          ),
        ),
      );
    }

    Future<void> pushDialog(WidgetTester tester, Widget child) async {
      navigator().push(
        DialogRoute<void>(
          context: navigatorKey.currentContext!,
          builder: (_) => child,
        ),
      );
      await tester.pumpAndSettle();
    }

    testWidgets('leaves a page to the navigation state', (tester) async {
      await pumpPage(tester);

      expect(popPagelessRoute(navigator()), isNull);
      await tester.pumpAndSettle();

      expect(find.text('page'), findsOneWidget);
    });

    testWidgets('pops a dialog', (tester) async {
      await pumpPage(tester);
      await pushDialog(tester, const Text('dialog'));

      final popped = popPagelessRoute(navigator());
      await tester.pumpAndSettle();

      expect(await popped, isTrue);
      expect(find.text('dialog'), findsNothing);
      expect(find.text('page'), findsOneWidget);
    });

    testWidgets('lets a dialog keep the back button for itself', (
      tester,
    ) async {
      final invoked = <bool>[];
      await pumpPage(tester);
      await pushDialog(
        tester,
        PopScope(
          canPop: false,
          onPopInvokedWithResult: (didPop, _) => invoked.add(didPop),
          child: const Text('dialog'),
        ),
      );

      final popped = popPagelessRoute(navigator());
      await tester.pumpAndSettle();

      expect(await popped, isTrue);
      expect(invoked, [false]);
      expect(find.text('dialog'), findsOneWidget);
    });
  });
}
