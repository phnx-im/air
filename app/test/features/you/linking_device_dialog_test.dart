// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:air/core/core.dart';
import 'package:air/ds/components/checkbox/checkbox.dart';
import 'package:air/features/qr_scanner/qr_scanner.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/features/you/linking_device_dialog.dart';
import 'package:camera/camera.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../helpers.dart';
import '../qr_scanner/fake_scanner_camera.dart';

const _testSize = Size(600, 1000);
const _linkingCode = '123456789012';

void main() {
  group('LinkDeviceModal linking flow', () {
    late StreamController<MultiDeviceLinkEvent> controller;

    // The device name passed to [LinkSession.confirm], or null if the link was
    // not confirmed yet.
    String? confirmedName;

    setUp(() {
      controller = StreamController<MultiDeviceLinkEvent>();
      confirmedName = null;
    });
    tearDown(() => controller.close());

    // Injected in place of the real Rust-backed session: drives the linking page
    // from the test-controlled [controller] and records the confirmed name,
    // since the phase transition itself is driven by the UI.
    LinkSession fakeSession(BuildContext context, String code) => (
      events: controller.stream,
      confirm: (deviceName) => confirmedName = deviceName,
    );

    /// Pumps the modal and navigates to the linking page (which shows the
    /// "connecting" spinner). Uses [WidgetTester.pump] for the final step since
    /// the spinner never settles.
    Future<void> pumpToConnecting(WidgetTester tester) async {
      tester.view.physicalSize = _testSize;
      tester.view.devicePixelRatio = 1.0;
      addTearDown(() {
        tester.view.resetPhysicalSize();
        tester.view.resetDevicePixelRatio();
      });

      await tester.pumpWidget(
        Builder(
          builder: (context) {
            return MaterialApp(
              debugShowCheckedModeBanner: false,
              theme: testThemeData(MediaQuery.platformBrightnessOf(context)),
              localizationsDelegates: appLocalizationsDelegates,
              home: LinkDeviceModal(startLinkSession: fakeSession),
            );
          },
        ),
      );
      await tester.pumpAndSettle();

      // chooser -> numeric code -> enter a code -> Link device.
      await tester.tap(find.text('Enter numeric code'));
      await tester.pumpAndSettle();
      await tester.enterText(find.byType(TextField), '12345678');
      await tester.tap(find.text('Link device'));
      await tester.pump();
    }

    testWidgets('connecting', (tester) async {
      await pumpToConnecting(tester);

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/linked_devices_link_connecting.png'),
      );
    });

    testWidgets('awaiting confirmation', (tester) async {
      await pumpToConnecting(tester);

      controller.add(const MultiDeviceLinkEvent.awaitingConfirmation());
      await tester.pump();
      await tester.pump();

      final field = tester.widget<TextField>(find.byType(TextField));
      expect(field.controller!.text, isEmpty);
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/linked_devices_link_confirm.png'),
      );
    });

    testWidgets('linking after confirm', (tester) async {
      await pumpToConnecting(tester);

      controller.add(const MultiDeviceLinkEvent.awaitingConfirmation());
      await tester.pump();
      await tester.pump();

      // Tick the checkbox to enable the confirm button, then confirm.
      await tester.tap(find.byType(AppCheckbox));
      await tester.pump();
      await tester.tap(find.text('Confirm'));
      await tester.pump();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/linked_devices_link_linking.png'),
      );
    });

    testWidgets('confirming passes the edited device name through', (
      tester,
    ) async {
      await pumpToConnecting(tester);

      controller.add(const MultiDeviceLinkEvent.awaitingConfirmation());
      await tester.pump();
      await tester.pump();

      await tester.enterText(find.byType(TextField), 'Work laptop');
      await tester.pump();

      await tester.tap(find.byType(AppCheckbox));
      await tester.pump();
      await tester.tap(find.text('Confirm'));
      await tester.pump();

      expect(confirmedName, 'Work laptop');
    });

    testWidgets('linked closes the modal without a success dialog', (
      tester,
    ) async {
      tester.view.physicalSize = _testSize;
      tester.view.devicePixelRatio = 1.0;
      addTearDown(() {
        tester.view.resetPhysicalSize();
        tester.view.resetDevicePixelRatio();
      });

      await tester.pumpWidget(
        Builder(
          builder: (context) {
            return MaterialApp(
              debugShowCheckedModeBanner: false,
              theme: testThemeData(MediaQuery.platformBrightnessOf(context)),
              localizationsDelegates: appLocalizationsDelegates,
              home: Builder(
                builder: (context) => Scaffold(
                  body: TextButton(
                    onPressed: () => showDialog<void>(
                      context: context,
                      builder: (_) =>
                          LinkDeviceModal(startLinkSession: fakeSession),
                    ),
                    child: const Text('Open'),
                  ),
                ),
              ),
            );
          },
        ),
      );
      await tester.tap(find.text('Open'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Enter numeric code'));
      await tester.pumpAndSettle();
      await tester.enterText(find.byType(TextField), '12345678');
      await tester.tap(find.text('Link device'));
      await tester.pump();

      controller.add(const MultiDeviceLinkEvent.linked());
      await tester.pumpAndSettle();

      expect(find.byType(LinkDeviceModal), findsNothing);
      expect(find.text('Device was linked! 🎉'), findsNothing);
      expect(find.text('Open'), findsOneWidget);
    });

    testWidgets('failed', (tester) async {
      await pumpToConnecting(tester);

      controller.add(const MultiDeviceLinkEvent.failed('boom'));
      await tester.pump();
      await tester.pump();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/linked_devices_link_failed.png'),
      );
    });

    testWidgets('device limit', (tester) async {
      await pumpToConnecting(tester);

      controller.add(
        const MultiDeviceLinkEvent.deviceLimitReached(maxDevices: 5),
      );
      await tester.pump();
      await tester.pump();

      expect(find.text('Device limit reached'), findsOneWidget);
      expect(find.text('Try again'), findsNothing);
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/linked_devices_link_device_limit.png'),
      );
    });

    testWidgets('prefills the device name with the suggested name', (
      tester,
    ) async {
      await pumpToConnecting(tester);

      controller.add(
        const MultiDeviceLinkEvent.awaitingConfirmation(suggestedName: 'macOS'),
      );
      await tester.pump();
      await tester.pump();

      await tester.tap(find.byType(AppCheckbox));
      await tester.pump();
      await tester.tap(find.text('Confirm'));
      await tester.pump();

      expect(confirmedName, 'macOS');
    });
  });

  group('LinkDeviceModal scanner page', () {
    Future<void> pumpModal(
      WidgetTester tester, {
      required ScannerCameraOpener openCamera,
      required QrFrameDecoder<String> decode,
      required LinkSessionStarter startLinkSession,
      Future<void> Function()? openSettings,
    }) async {
      sizeView(tester, _testSize);
      await tester.pumpWidget(
        MaterialApp(
          theme: testThemeData(Brightness.light),
          localizationsDelegates: appLocalizationsDelegates,
          home: LinkDeviceModal(
            startLinkSession: startLinkSession,
            openCamera: openCamera,
            decodeLinkingQr: decode,
            openSettings: openSettings ?? () async {},
          ),
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.text('Scan QR code'));
      await tester.pumpAndSettle();
    }

    testWidgets('links with the scanned code', (tester) async {
      final camera = FakeScannerCamera();
      final events = StreamController<MultiDeviceLinkEvent>();
      addTearDown(events.close);
      final linkedCodes = <String>[];
      await pumpModal(
        tester,
        openCamera: () async => camera,
        decode: (_, _) async => _linkingCode,
        startLinkSession: (_, code) {
          linkedCodes.add(code);
          return (events: events.stream, confirm: (_) {});
        },
      );

      camera.sendFrame();
      await tester.pump();
      await tester.pump();

      expect(linkedCodes, [_linkingCode]);
      expect(camera.disposed, isTrue);
    });

    testWidgets('offers the settings when the camera is denied', (
      tester,
    ) async {
      var settingsOpened = 0;
      await pumpModal(
        tester,
        openCamera: () async =>
            throw CameraException('CameraAccessDenied', 'denied'),
        decode: (_, _) async => null,
        startLinkSession: (_, _) => throw StateError('not linking'),
        openSettings: () async => settingsOpened += 1,
      );

      await tester.tap(find.text('Open settings'));
      await tester.pump();

      expect(settingsOpened, 1);
    });

    testWidgets('offers the numeric code without a camera', (tester) async {
      await pumpModal(
        tester,
        openCamera: () async => null,
        decode: (_, _) async => null,
        startLinkSession: (_, _) => throw StateError('not linking'),
      );

      await tester.tap(find.text('Enter numeric code'));
      await tester.pumpAndSettle();

      expect(
        find.text(
          'Enter the numeric code shown on the device you want to link.',
        ),
        findsOneWidget,
      );
    });
  });
}
