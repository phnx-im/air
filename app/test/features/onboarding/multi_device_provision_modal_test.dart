// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:air/core/core.dart';
import 'package:air/core/frb_generated.dart';
import 'package:air/ds/patterns/modal/modal.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/features/navigation/navigation_cubit.dart';
import 'package:air/features/onboarding/multi_device_provision_modal.dart';
import 'package:air/features/onboarding/registration_cubit.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';

import '../../helpers.dart';
import '../../mocks.dart';

const _testSize = Size(520, 1100);

/// Stands in for a QR code: three corner squares and a dot in the middle.
final _qrCode = QrCodeModules(
  width: 9,
  dark: [
    for (final row in const [
      '.........',
      '.##...##.',
      '.##...##.',
      '.........',
      '....#....',
      '.........',
      '.##......',
      '.##......',
      '.........',
    ])
      for (final module in row.split('')) module == '#',
  ],
);

class _MockRustLibApi extends Mock implements RustLibApi {}

const _url = 'air://example.com/multiDeviceLinkingCode?code=12345678';

void main() {
  group('MultiDeviceProvisionModal', () {
    late MockRegistrationCubit registrationCubit;
    late MockNavigationCubit navigationCubit;
    late MockMultiDeviceProvisionedUser provisionedUser;
    late _MockRustLibApi api;

    setUp(() {
      registrationCubit = MockRegistrationCubit();
      navigationCubit = MockNavigationCubit();
      provisionedUser = MockMultiDeviceProvisionedUser();
      when(() => provisionedUser.take()).thenReturn(MockUser());
      when(() => registrationCubit.state)
          .thenReturn(const RegistrationState(domain: 'example.com'));
      api = _MockRustLibApi();
      RustLib.initMock(api: api);
      addTearDown(RustLib.dispose);
    });

    Widget buildSubject(Stream<MultiDeviceProvisionEvent> stream) =>
        MultiBlocProvider(
          providers: [
            BlocProvider<RegistrationCubit>.value(value: registrationCubit),
            BlocProvider<NavigationCubit>.value(value: navigationCubit),
          ],
          child: Builder(
            builder: (context) {
              return MaterialApp(
                debugShowCheckedModeBanner: false,
                theme: testThemeData(MediaQuery.platformBrightnessOf(context)),
                localizationsDelegates: appLocalizationsDelegates,
                home: MultiDeviceProvisionModal(
                  provisionClient: ({
                    required String domain,
                    required String dbPath,
                    required MultiDeviceProvisionedUser provisionedUser,
                  }) => stream,
                  dbPathResolver: () async => '/tmp/test-link-db',
                  provisionedUserFactory: () => provisionedUser,
                  onLinked: (_) {},
                ),
              );
            },
          ),
        );

    StreamController<MultiDeviceProvisionEvent> setUpView(WidgetTester tester) {
      tester.view.physicalSize = _testSize;
      tester.view.devicePixelRatio = 1.0;
      addTearDown(() {
        tester.view.resetPhysicalSize();
        tester.view.resetDevicePixelRatio();
      });

      final controller = StreamController<MultiDeviceProvisionEvent>();
      addTearDown(controller.close);
      return controller;
    }

    testWidgets('connecting', (tester) async {
      final controller = setUpView(tester);

      await tester.pumpWidget(buildSubject(controller.stream));
      await tester.pump();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/multi_device_provision_connecting.png'),
      );
    });

    testWidgets('awaiting link', (tester) async {
      final controller = setUpView(tester);
      when(() => api.crateApiQrCodeEncodeQrCode(text: _url))
          .thenReturn(_qrCode);

      await tester.pumpWidget(buildSubject(controller.stream));
      controller.add(
        const MultiDeviceProvisionEvent.code(url: _url, code: '1234 5678'),
      );
      await tester.pump();
      await tester.pump();

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/multi_device_provision_awaiting.png'),
      );
    });

    testWidgets('QR code that fails to encode shows error modal', (
      tester,
    ) async {
      final controller = setUpView(tester);
      when(() => api.crateApiQrCodeEncodeQrCode(text: _url))
          .thenThrow(Exception('data too long'));

      await tester.pumpWidget(buildSubject(controller.stream));
      await tester.pump();
      controller.add(
        const MultiDeviceProvisionEvent.code(url: _url, code: '1234 5678'),
      );
      await tester.pump();
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));

      final loc = AppLocalizations.of(
        tester.element(find.byType(MultiDeviceProvisionModal)),
      );
      expect(find.text(loc.linkingDevicesScreen_error_generic), findsOneWidget);
    });

    testWidgets('failed shows error modal', (tester) async {
      final controller = setUpView(tester);

      await tester.pumpWidget(buildSubject(controller.stream));
      // Let the (async) db-path resolve so the provisioning stream is attached
      // before we push an event into it.
      await tester.pump();
      controller.add(
        const MultiDeviceProvisionEvent.failed('The linking codes expired.'),
      );
      // Can't pumpAndSettle: the spinner behind the modal never settles.
      await tester.pump();
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/multi_device_provision_failed.png'),
      );
    });

    testWidgets('device limit shows its own modal and leaves the flow', (
      tester,
    ) async {
      when(() => navigationCubit.pop()).thenReturn(true);
      final controller = setUpView(tester);

      await tester.pumpWidget(buildSubject(controller.stream));
      await tester.pump();
      controller.add(
        const MultiDeviceProvisionEvent.deviceLimitReached(maxDevices: 5),
      );
      await tester.pump();
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));

      expect(find.text('Device limit reached'), findsOneWidget);
      expect(find.text('Codes expired'), findsNothing);
      expect(find.text('Reload'), findsNothing);
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/multi_device_provision_device_limit.png'),
      );

      await tester.tap(find.text('Okay'));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));

      verify(() => navigationCubit.pop()).called(1);
    });

    testWidgets('closing leaves the linking flow', (tester) async {
      when(() => navigationCubit.pop()).thenReturn(true);
      final controller = setUpView(tester);

      await tester.pumpWidget(buildSubject(controller.stream));
      await tester.pump();
      await tester.tap(find.byType(DialogHeaderAction));
      await tester.pump();

      verify(() => navigationCubit.pop()).called(1);
    });

    // A route push would cover the window whole, window chrome included, so
    // desktop gets a card over the intro screen instead.
    testWidgets('presents a card on desktop', (tester) async {
      final controller = setUpView(tester);
      sizeView(tester, desktopViewSize);

      await tester.pumpWidget(buildSubject(controller.stream));
      await tester.pump();

      expectModalIsCard(tester, desktopViewSize);
    }, variant: desktopPlatform);
  });
}
