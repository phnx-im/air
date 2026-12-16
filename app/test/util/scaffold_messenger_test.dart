// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/patterns/confirm_dialog/confirm_dialog.dart';
import 'package:air/ds/patterns/modal/modal.dart';
import 'package:air/ds/patterns/modal/modal_route.dart';
import 'package:air/ds/patterns/snackbar/snackbar.dart';
import 'package:air/ds/patterns/snackbar/snackbar_tokens.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';

import '../helpers.dart';

void main() {
  group('RootScaffold', () {
    const label = 'Copied to clipboard';

    Widget buildHost({bool rootScaffold = true, bool clearance = false}) =>
        Builder(
          builder: (context) => MaterialApp(
            debugShowCheckedModeBanner: false,
            theme: testThemeData(MediaQuery.platformBrightnessOf(context)),
            localizationsDelegates: appLocalizationsDelegates,
            builder: rootScaffold
                ? (context, child) => RootScaffold(child: child!)
                : null,
            home: Scaffold(
              body: Builder(
                builder: (context) => _MaybeClearance(
                  clearance: clearance,
                  child: Column(
                    children: [
                      ElevatedButton(
                        onPressed: () => showDialog<void>(
                          context: context,
                          builder: (_) => const ConfirmDialog(
                            title: 'Title',
                            confirm: 'Confirm',
                          ),
                        ),
                        child: const Text('Open dialog'),
                      ),
                      ElevatedButton(
                        onPressed: () => showAppModal<void>(
                          context: context,
                          builder: (_) => const ModalScaffold(
                            title: 'Modal',
                            child: SizedBox(height: 100),
                          ),
                        ),
                        child: const Text('Open modal'),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        );

    void showLabel() => showSnackBarStandalone((_) => label, tone: .success);

    setUp(() {
      clearSnackBarStandalone();
    });

    Future<void> openAndShow(WidgetTester tester, String button) async {
      await tester.pumpWidget(buildHost());
      await tester.tap(find.text(button));
      await tester.pumpAndSettle();

      showLabel();
      await tester.pumpAndSettle();
    }

    Future<void> dismiss(WidgetTester tester) async {
      clearSnackBarStandalone();
      await tester.pumpAndSettle();
    }

    testWidgets('shows above an open dialog', (tester) async {
      await openAndShow(tester, 'Open dialog');

      expect(find.byType(ConfirmDialog), findsOneWidget);
      expect(find.text(label).hitTestable(), findsOneWidget);

      await dismiss(tester);
    });

    testWidgets('shows above a full screen modal', (tester) async {
      sizeView(tester, phoneViewSize);
      await openAndShow(tester, 'Open modal');

      expect(find.byType(ModalScaffold), findsOneWidget);
      expect(find.text(label).hitTestable(), findsOneWidget);

      await dismiss(tester);
    });

    double pillBottom(WidgetTester tester) =>
        tester.getRect(find.byType(Snackbar)).bottom;

    // Runs the cleanup of a mounted clearance, which lands after a frame, so
    // its count does not leak into the next test.
    Future<void> unmount(WidgetTester tester) async {
      await dismiss(tester);
      await tester.pumpWidget(const SizedBox());
      await tester.pump();
    }

    testWidgets('sits the full clearance above the bottom', (tester) async {
      sizeView(tester, phoneViewSize);

      await tester.pumpWidget(buildHost());
      showLabel();
      await tester.pumpAndSettle();

      expect(
        pillBottom(tester),
        closeTo(phoneViewSize.height - SnackbarTokens.insets.bottom, 1),
      );

      await unmount(tester);
    });

    testWidgets('clears a tall bottom safe area', (tester) async {
      const safeArea = 48.0;
      sizeView(tester, phoneViewSize);
      tester.view.padding = const FakeViewPadding(bottom: safeArea);
      addTearDown(tester.view.resetPadding);

      await tester.pumpWidget(buildHost());
      showLabel();
      await tester.pumpAndSettle();

      expect(
        pillBottom(tester),
        closeTo(
          phoneViewSize.height - safeArea - SnackbarTokens.safeAreaClearance,
          1,
        ),
      );

      await unmount(tester);
    });

    testWidgets('sits a small gap above a raised keyboard', (tester) async {
      const keyboard = 300.0;
      sizeView(tester, phoneViewSize);
      raiseKeyboard(tester, keyboard);

      await tester.pumpWidget(buildHost());
      showLabel();
      await tester.pumpAndSettle();

      expect(
        pillBottom(tester),
        closeTo(
          phoneViewSize.height - keyboard - SnackbarTokens.keyboardGap,
          1,
        ),
      );

      await unmount(tester);
    });

    testWidgets('keeps the full clearance above a raised keyboard', (
      tester,
    ) async {
      const keyboard = 300.0;
      sizeView(tester, phoneViewSize);
      raiseKeyboard(tester, keyboard);

      await tester.pumpWidget(buildHost(clearance: true));
      await tester.pump();
      showLabel();
      await tester.pumpAndSettle();

      expect(
        pillBottom(tester),
        closeTo(
          phoneViewSize.height - keyboard - SnackbarTokens.insets.bottom,
          1,
        ),
      );

      await unmount(tester);
    });

    testWidgets('drops the clearance under a dialog', (tester) async {
      const keyboard = 300.0;
      sizeView(tester, phoneViewSize);
      raiseKeyboard(tester, keyboard);

      await tester.pumpWidget(buildHost(clearance: true));
      await tester.pump();
      await tester.tap(find.text('Open dialog'));
      await tester.pumpAndSettle();

      showLabel();
      await tester.pumpAndSettle();

      expect(
        pillBottom(tester),
        closeTo(
          phoneViewSize.height - keyboard - SnackbarTokens.keyboardGap,
          1,
        ),
      );

      await unmount(tester);
    });

    testWidgets('shows nothing without the root scaffold', (tester) async {
      await tester.pumpWidget(buildHost(rootScaffold: false));

      showLabel();
      await tester.pumpAndSettle();

      expect(find.text(label), findsNothing);
    });

    testWidgets('hides a confirmation after its duration', (tester) async {
      await tester.pumpWidget(buildHost());
      showLabel();
      await tester.pumpAndSettle();

      await tester.pump(SnackbarTokens.duration - const Duration(seconds: 1));
      expect(find.text(label), findsOneWidget);

      await tester.pump(const Duration(seconds: 1));
      await tester.pumpAndSettle();
      expect(find.text(label), findsNothing);
    });

    testWidgets('keeps an error up until closed', (tester) async {
      await tester.pumpWidget(buildHost());
      showSnackBarStandalone((_) => label, tone: .danger);
      await tester.pumpAndSettle();

      await tester.pump(const Duration(minutes: 1));
      await tester.pumpAndSettle();
      expect(find.text(label), findsOneWidget);

      await tester.tap(find.bySemanticsLabel('Dismiss'));
      await tester.pumpAndSettle();
      expect(find.text(label), findsNothing);
    });

    testWidgets('keeps a snackbar with a link up', (tester) async {
      await tester.pumpWidget(buildHost());
      showSnackBarStandalone(
        (_) => label,
        tone: .success,
        detail: (_) => 'Show in folder',
        onTap: () {},
      );
      await tester.pumpAndSettle();

      await tester.pump(const Duration(minutes: 1));
      await tester.pumpAndSettle();
      expect(find.text(label), findsOneWidget);

      await dismiss(tester);
    });

    testWidgets('pauses the timer while hovered', (tester) async {
      await tester.pumpWidget(buildHost());
      showLabel();
      await tester.pumpAndSettle();

      final mouse = await tester.createGesture(kind: .mouse);
      await mouse.addPointer(location: Offset.zero);
      addTearDown(mouse.removePointer);
      await mouse.moveTo(tester.getCenter(find.byType(Snackbar)));
      await tester.pump(const Duration(minutes: 1));
      await tester.pumpAndSettle();
      expect(find.text(label), findsOneWidget);

      // Leaving starts a fresh timer.
      await mouse.moveTo(Offset.zero);
      await tester.pump(SnackbarTokens.duration - const Duration(seconds: 1));
      expect(find.text(label), findsOneWidget);
      await tester.pump(const Duration(seconds: 1));
      await tester.pumpAndSettle();
      expect(find.text(label), findsNothing);
    });

    testWidgets('closing a hovered pill still lets the next one hide', (
      tester,
    ) async {
      await tester.pumpWidget(buildHost());
      showSnackBarStandalone((_) => 'Error', tone: .danger);
      await tester.pumpAndSettle();

      final mouse = await tester.createGesture(kind: .mouse);
      await mouse.addPointer(location: Offset.zero);
      addTearDown(mouse.removePointer);
      final close = find.bySemanticsLabel('Dismiss');
      await mouse.moveTo(tester.getCenter(close));
      await tester.pump();
      await tester.tap(close);
      await tester.pumpAndSettle();
      expect(find.text('Error'), findsNothing);

      await mouse.moveTo(Offset.zero);
      await tester.pump();

      showLabel();
      await tester.pumpAndSettle();
      await tester.pump(SnackbarTokens.duration);
      await tester.pumpAndSettle();
      expect(find.text(label), findsNothing);
    });

    testWidgets('lets taps through beside and below the pill', (tester) async {
      sizeView(tester, phoneViewSize);
      var taps = 0;
      await tester.pumpWidget(
        MaterialApp(
          localizationsDelegates: appLocalizationsDelegates,
          builder: (context, child) => RootScaffold(child: child!),
          home: GestureDetector(
            behavior: .opaque,
            onTap: () => taps++,
            child: const SizedBox.expand(),
          ),
        ),
      );
      showLabel();
      await tester.pumpAndSettle();

      final pill = tester.getRect(find.byType(Snackbar));
      await tester.tapAt(Offset(pill.center.dx, pill.bottom + 40));
      await tester.tapAt(Offset(pill.left / 2, pill.center.dy));
      expect(taps, 2);

      await tester.tapAt(pill.center);
      expect(taps, 2);

      await dismiss(tester);
    });
  });
}

class _MaybeClearance extends StatelessWidget {
  const _MaybeClearance({required this.clearance, required this.child});

  final bool clearance;
  final Widget child;

  @override
  Widget build(BuildContext context) =>
      clearance ? SnackBarClearance(child: child) : child;
}
