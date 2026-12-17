// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:io';

import 'package:air/core/core.dart';
import 'package:air/core/frb_generated.dart';
import 'package:air/ds/components/dropdown/dropdown.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/features/chat/chats_repository.dart';
import 'package:air/features/chat_list/add_contact_dialog.dart';
import 'package:air/features/qr_scanner/qr_scanner.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/you/add_username_dialog.dart';
import 'package:air/l10n/app_localizations.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:camera/camera.dart';
import 'package:flutter/services.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:mocktail/mocktail.dart';
import 'package:provider/provider.dart';

import '../../helpers.dart';
import '../../mocks.dart';
import '../qr_scanner/fake_scanner_camera.dart';

class _MockRustLibApi extends Mock implements RustLibApi {}

class _FakeUsernameHash extends Fake implements UsernameHash {}

const _alice = UiUsername(plaintext: 'alice');
const _ellie = UiUsername(plaintext: 'ellie');
const _firefly = UiUsername(plaintext: 'firefly');
const _marta = UiUsername(plaintext: 'marta');

const _shareChannel = MethodChannel('dev.fluttercommunity.plus/share');
const _pathProviderChannel = MethodChannel('plugins.flutter.io/path_provider');

String _link(UiUsername username) => 'https://air.ms/u/#${username.plaintext}';

/// A QR code look-alike for [text]: the three finder patterns and modules
/// that follow from the text, enough to tell two codes apart in a golden.
QrCodeModules _fakeModules(String text) {
  const width = 21;
  var seed = text.codeUnits.fold(17, (hash, unit) => hash * 31 + unit);
  bool finder(int x, int y) {
    for (final (fx, fy) in const [(0, 0), (14, 0), (0, 14)]) {
      final dx = x - fx;
      final dy = y - fy;
      if (dx < 0 || dy < 0 || dx > 6 || dy > 6) continue;
      final ring = [dx, dy, 6 - dx, 6 - dy].reduce((a, b) => a < b ? a : b);
      return ring != 1;
    }
    return false;
  }

  bool reserved(int x, int y) =>
      (x < 8 && y < 8) || (x > 12 && y < 8) || (x < 8 && y > 12);

  final dark = <bool>[];
  for (var y = 0; y < width; y += 1) {
    for (var x = 0; x < width; x += 1) {
      if (reserved(x, y)) {
        dark.add(finder(x, y));
      } else {
        seed = (seed * 1103515245 + 12345) & 0x7fffffff;
        dark.add(seed % 2 == 0);
      }
    }
  }
  return QrCodeModules(width: width, dark: dark);
}

/// Answers the clipboard writes of the test and returns the texts written.
/// With [error], each write throws it instead.
List<String> _mockClipboard(WidgetTester tester, {Object? error}) {
  final copied = <String>[];
  final messenger = tester.binding.defaultBinaryMessenger;
  messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
    if (call.method == 'Clipboard.setData') {
      if (error != null) throw error;
      copied.add((call.arguments as Map)['text'] as String);
    }
    return null;
  });
  addTearDown(
    () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
  );
  return copied;
}

void main() {
  final loc = lookupAppLocalizations(const Locale('en'));

  late MockUserCubit userCubit;
  late MockChatsRepository chatsRepository;
  late _MockRustLibApi api;

  setUpAll(() {
    registerFallbackValue(_alice);
    registerFallbackValue(_FakeUsernameHash());
  });

  setUp(() {
    userCubit = MockUserCubit();
    chatsRepository = MockChatsRepository();
    when(() => userCubit.state)
        .thenReturn(MockUiUser(id: 1, usernames: const [_ellie, _firefly]));
    when(
      () =>
          userCubit.hasPendingContactRequest(username: any(named: 'username')),
    ).thenAnswer((_) async => false);

    api = _MockRustLibApi();
    when(
      () =>
          api.crateApiContactLinkContactLink(username: any(named: 'username')),
    ).thenAnswer(
      (invocation) => _link(invocation.namedArguments[#username] as UiUsername),
    );
    when(() => api.crateApiQrCodeEncodeQrCode(text: any(named: 'text')))
        .thenAnswer(
          (invocation) =>
              _fakeModules(invocation.namedArguments[#text] as String),
        );
    RustLib.initMock(api: api);
    addTearDown(RustLib.dispose);
  });

  /// Opens the dialog over a page, as the compose menu does.
  Future<void> openDialog(
    WidgetTester tester, {
    UiUsername? username,
    ScannerCameraOpener? openCamera,
    QrFrameDecoder<ScannedContactCode>? decode,
    Size size = phoneViewSize,
    bool settle = true,
  }) async {
    sizeView(tester, size);
    final routerConfig = homeRouterConfig(
      Scaffold(
        body: Builder(
          builder: (context) => Center(
            child: TextButton(
              onPressed: () => showDialog<void>(
                context: context,
                builder: (_) => AddContactDialog(
                  username: username,
                  openCamera: openCamera ?? () async => FakeScannerCamera(),
                  decodeQrCode: decode ?? (_, _) async => null,
                ),
              ),
              child: const Text('open'),
            ),
          ),
        ),
      ),
    );
    await tester.pumpWidget(
      MultiProvider(
        providers: [
          BlocProvider<UserCubit>.value(value: userCubit),
          Provider<ChatsRepository>.value(value: chatsRepository),
        ],
        child: Builder(
          builder: (context) => MaterialApp.router(
            debugShowCheckedModeBanner: false,
            theme: testThemeData(MediaQuery.platformBrightnessOf(context)),
            localizationsDelegates: appLocalizationsDelegates,
            builder: (context, child) => RootScaffold(child: child!),
            routerConfig: routerConfig,
          ),
        ),
      ),
    );
    await tester.tap(find.text('open'));
    if (settle) {
      await tester.pumpAndSettle();
    } else {
      // The spinner of a pending lookup never settles.
      await tester.pump();
      await tester.pump(const Duration(seconds: 1));
    }
  }

  /// Lets real async work, such as rendering an image, run until [done].
  Future<void> waitFor(WidgetTester tester, bool Function() done) async {
    for (var i = 0; i < 100 && !done(); i += 1) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 10)),
      );
      await tester.pump();
    }
    expect(done(), isTrue);
  }

  final backButton = find.byWidgetPredicate(
    (widget) => widget is AppIcon && widget.type == AppIconType.arrowLeft,
  );
  final closeButton = find.byWidgetPredicate(
    (widget) => widget is AppIcon && widget.type == AppIconType.x,
  );

  bool fieldFocused(WidgetTester tester) =>
      tester.widget<EditableText>(find.byType(EditableText)).focusNode.hasFocus;

  Future<AddUsernameContactError?> requestToAlice() =>
      chatsRepository.createContactChat(
        username: _alice,
        hash: any(named: 'hash'),
      );

  group('AddContactDialog options', () {
    testWidgets('renders correctly', (tester) async {
      await openDialog(tester);

      expect(find.text(loc.newConnectionDialog_addByUsername), findsOneWidget);
      expect(find.text(loc.newConnectionDialog_scanQrCode), findsOneWidget);
      expect(find.widgetWithText(Dropdown, 'ellie'), findsOneWidget);
      expect(find.text('https://air.ms/u/#'), findsOneWidget);
      expect(find.text(loc.newConnectionDialog_copyLink), findsOneWidget);
      expect(find.text(loc.newConnectionDialog_qrCodeHelp), findsOneWidget);
      expect(find.text(loc.newConnectionDialog_share), findsOneWidget);
      expect(find.text(loc.newConnectionDialog_copyLinkButton), findsNothing);
      verify(() => api.crateApiQrCodeEncodeQrCode(text: _link(_ellie)))
          .called(1);
      expect(backButton, findsNothing);

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/add_contact_options.png'),
      );
    });

    testWidgets('renders correctly on a computer', (tester) async {
      await openDialog(tester, size: desktopViewSize);

      expect(find.text(loc.newConnectionDialog_scanQrCode), findsNothing);
      expect(find.text(loc.newConnectionDialog_copyLink), findsNothing);
      expect(find.text(loc.newConnectionDialog_share), findsNothing);
      expect(find.text(loc.newConnectionDialog_copyLinkButton), findsOneWidget);

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/add_contact_options_desktop.png'),
      );
    }, variant: desktopPlatform);

    testWidgets('renders correctly without a username', (tester) async {
      when(() => userCubit.state).thenReturn(MockUiUser(id: 1));

      await openDialog(tester);

      expect(find.text(loc.newConnectionDialog_noUsername), findsOneWidget);
      expect(find.byType(Dropdown), findsNothing);
      expect(find.text(loc.newConnectionDialog_share), findsNothing);
      verifyNever(
        () => api.crateApiQrCodeEncodeQrCode(text: any(named: 'text')),
      );

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/add_contact_options_no_username.png'),
      );
    });

    testWidgets('adds a username when there is none', (tester) async {
      when(() => userCubit.state).thenReturn(MockUiUser(id: 1));
      await openDialog(tester);

      await tester.tap(find.text(loc.newConnectionDialog_addUsername));
      await tester.pumpAndSettle();

      expect(find.byType(AddUsernameDialog), findsOneWidget);
      expect(find.text(loc.usernameScreen_inputHint_first), findsOneWidget);
    });

    testWidgets('copies the link', (tester) async {
      final copied = _mockClipboard(tester);
      await openDialog(tester);

      await tester.tap(find.text(loc.newConnectionDialog_copyLink));
      await tester.pump();

      expect(copied, [_link(_ellie)]);
      expect(find.text(loc.newConnectionDialog_linkCopied), findsOneWidget);
    });

    testWidgets('copies the link with the button on a computer', (
      tester,
    ) async {
      final copied = _mockClipboard(tester);
      await openDialog(tester, size: desktopViewSize);

      await tester.tap(find.text(loc.newConnectionDialog_copyLinkButton));
      await tester.pump();

      expect(copied, [_link(_ellie)]);
      expect(find.text(loc.newConnectionDialog_linkCopied), findsOneWidget);
    }, variant: desktopPlatform);

    testWidgets('does not confirm a link that was not copied', (tester) async {
      _mockClipboard(tester, error: PlatformException(code: 'unavailable'));
      await openDialog(tester);

      await tester.tap(find.text(loc.newConnectionDialog_copyLink));
      await tester.pump();

      expect(find.text(loc.newConnectionDialog_linkCopied), findsNothing);
    });

    testWidgets('switches to another username', (tester) async {
      await openDialog(tester);

      await tester.tap(find.widgetWithText(Dropdown, 'ellie'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('firefly').last);
      await tester.pumpAndSettle();

      expect(find.widgetWithText(Dropdown, 'firefly'), findsOneWidget);
      verify(() => api.crateApiQrCodeEncodeQrCode(text: _link(_firefly)))
          .called(1);
    });

    testWidgets('falls back to the first username once the picked is gone', (
      tester,
    ) async {
      final states = StreamController<UiUser>.broadcast();
      addTearDown(states.close);
      when(() => userCubit.stream).thenAnswer((_) => states.stream);
      await openDialog(tester);
      await tester.tap(find.widgetWithText(Dropdown, 'ellie'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('firefly').last);
      await tester.pumpAndSettle();

      final withoutFirefly = MockUiUser(id: 1, usernames: const [_ellie]);
      when(() => userCubit.state).thenReturn(withoutFirefly);
      states.add(withoutFirefly);
      await tester.pumpAndSettle();

      expect(find.widgetWithText(Dropdown, 'ellie'), findsOneWidget);
    });

    testWidgets('shares an image of the code', (tester) async {
      // share_plus writes the image to a temporary file and shares its path.
      final temp = Directory.systemTemp.createTempSync('add_contact_test');
      addTearDown(() => temp.deleteSync(recursive: true));
      final messenger = tester.binding.defaultBinaryMessenger;
      messenger.setMockMethodCallHandler(
        _pathProviderChannel,
        (call) async => temp.path,
      );
      final shared = <MethodCall>[];
      messenger.setMockMethodCallHandler(_shareChannel, (call) async {
        shared.add(call);
        return 'dev.fluttercommunity.plus/share/success';
      });
      addTearDown(() {
        messenger.setMockMethodCallHandler(_pathProviderChannel, null);
        messenger.setMockMethodCallHandler(_shareChannel, null);
      });
      await openDialog(tester);

      await tester.tap(find.text(loc.newConnectionDialog_share));
      await waitFor(tester, () => shared.isNotEmpty);

      final arguments = shared.single.arguments as Map;
      expect(arguments['mimeTypes'], ['image/png']);
      final path = (arguments['paths'] as List).single as String;
      expect(path, endsWith('air-ellie.png'));
      final png = await tester.runAsync(() => File(path).readAsBytes());
      expect(png!.sublist(1, 4), 'PNG'.codeUnits);
    });

    testWidgets('closes with the close button', (tester) async {
      await openDialog(tester);

      await tester.tap(closeButton);
      await tester.pumpAndSettle();

      expect(find.byType(AddContactDialog), findsNothing);
    });
  });

  group('AddContactDialog username form', () {
    testWidgets('renders correctly', (tester) async {
      await openDialog(tester);
      await tester.tap(find.text(loc.newConnectionDialog_addByUsername));
      await tester.pumpAndSettle();

      expect(
        find.text(loc.newConnectionDialog_usernamePlaceholder),
        findsOneWidget,
      );
      expect(
        find.text(loc.newConnectionDialog_newConnectionDescription),
        findsOneWidget,
      );

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/add_contact_username.png'),
      );
    });

    testWidgets('renders a found username correctly', (tester) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async => _FakeUsernameHash());

      await openDialog(tester, username: _alice);

      expect(
        find.text(loc.newConnectionDialog_handleExists('alice')),
        findsOneWidget,
      );

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/add_contact_username_found.png'),
      );
    });

    testWidgets('renders a found username correctly on a computer', (
      tester,
    ) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async => _FakeUsernameHash());

      await openDialog(tester, username: _alice, size: desktopViewSize);

      expect(
        find.text(loc.newConnectionDialog_handleExists_desktop('alice')),
        findsOneWidget,
      );

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/add_contact_username_found_desktop.png'),
      );
    }, variant: desktopPlatform);

    testWidgets('renders a username that was not found correctly', (
      tester,
    ) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async => null);

      await openDialog(tester, username: _alice);

      expect(
        find.text(loc.newConnectionDialog_error_usernameNotFound('alice')),
        findsOneWidget,
      );

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/add_contact_username_error.png'),
      );
    });

    testWidgets('opens from the options and goes back', (tester) async {
      await openDialog(tester);

      await tester.tap(find.text(loc.newConnectionDialog_addByUsername));
      await tester.pumpAndSettle();

      expect(find.byType(EditableText), findsOneWidget);
      expect(fieldFocused(tester), isTrue);
      expect(find.text(loc.newConnectionDialog_confirm1), findsOneWidget);

      await tester.tap(backButton);
      await tester.pumpAndSettle();

      expect(find.byType(EditableText), findsNothing);
      expect(find.text(loc.newConnectionDialog_addByUsername), findsOneWidget);
    });

    testWidgets('looks a typed username up and sends the request', (
      tester,
    ) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async => _FakeUsernameHash());
      when(requestToAlice).thenAnswer((_) async => null);
      await openDialog(tester);
      await tester.tap(find.text(loc.newConnectionDialog_addByUsername));
      await tester.pumpAndSettle();

      await tester.enterText(find.byType(EditableText), 'alice');
      await tester.pump();
      await tester.tap(find.text(loc.newConnectionDialog_confirm1));
      await tester.pumpAndSettle();
      await tester.tap(find.text(loc.newConnectionDialog_confirm2));
      await tester.pumpAndSettle();

      verify(requestToAlice).called(1);
      expect(find.byType(AddContactDialog), findsNothing);
    });

    testWidgets('drops a lookup for a username no longer in the field', (
      tester,
    ) async {
      final lookup = Completer<UsernameHash?>();
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) => lookup.future);
      await openDialog(tester);
      await tester.tap(find.text(loc.newConnectionDialog_addByUsername));
      await tester.pumpAndSettle();

      await tester.enterText(find.byType(EditableText), 'alice');
      await tester.pump();
      await tester.tap(find.text(loc.newConnectionDialog_confirm1));
      await tester.pump();
      await tester.enterText(find.byType(EditableText), 'marta');
      await tester.pump();
      lookup.complete(_FakeUsernameHash());
      await tester.pumpAndSettle();

      expect(
        find.text(loc.newConnectionDialog_handleExists('marta')),
        findsNothing,
      );
      expect(find.text(loc.newConnectionDialog_confirm1), findsOneWidget);
      expect(find.text(loc.newConnectionDialog_confirm2), findsNothing);
    });

    testWidgets('looks the linked username up and offers to send', (
      tester,
    ) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async => _FakeUsernameHash());

      await openDialog(tester, username: _alice);

      verify(() => userCubit.checkUsernameExists(username: _alice)).called(1);
      final field = tester.widget<EditableText>(find.byType(EditableText));
      expect(field.controller.text, 'alice');
      expect(
        find.text(loc.newConnectionDialog_handleExists('alice')),
        findsOneWidget,
      );
      expect(find.text(loc.newConnectionDialog_confirm2), findsOneWidget);
    });

    testWidgets('leaves the keyboard down for a linked username', (
      tester,
    ) async {
      final lookup = Completer<UsernameHash?>();
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) => lookup.future);

      await openDialog(tester, username: _alice, settle: false);

      expect(fieldFocused(tester), isFalse);
      expect(tester.testTextInput.isVisible, isFalse);
    });

    testWidgets('tells when the lookup fails', (tester) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenThrow(StateError('offline'));

      await openDialog(tester, username: _alice);

      expect(find.text(loc.newConnectionDialog_error('alice')), findsOneWidget);
    });

    testWidgets('drops a failed lookup once the dialog is closed', (
      tester,
    ) async {
      final lookup = Completer<UsernameHash?>();
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) => lookup.future);
      await openDialog(tester, username: _alice, settle: false);

      await tester.tapAt(const Offset(4, 4));
      await tester.pumpAndSettle();
      lookup.completeError(StateError('offline'));
      await tester.pumpAndSettle();

      expect(find.byType(AddContactDialog), findsNothing);
      expect(find.text(loc.newConnectionDialog_error('alice')), findsNothing);
    });

    testWidgets('shows that the linked username was not found', (tester) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async => null);

      await openDialog(tester, username: _alice);

      expect(
        find.text(loc.newConnectionDialog_error_usernameNotFound('alice')),
        findsOneWidget,
      );
      expect(find.text(loc.newConnectionDialog_confirm1), findsOneWidget);
    });

    testWidgets('rejects an own linked username without a lookup', (
      tester,
    ) async {
      await openDialog(tester, username: _ellie);

      verifyNever(
        () => userCubit.checkUsernameExists(username: any(named: 'username')),
      );
      expect(
        find.text(loc.newConnectionDialog_error_ownUsername),
        findsOneWidget,
      );
    });

    testWidgets('looks nothing up without a linked username', (tester) async {
      await openDialog(tester);

      verifyNever(
        () => userCubit.checkUsernameExists(username: any(named: 'username')),
      );
      expect(find.byType(EditableText), findsNothing);
    });
  });

  group('AddContactDialog back', () {
    testWidgets('closes from the options on the system back', (tester) async {
      await openDialog(tester);

      await tester.binding.handlePopRoute();
      await tester.pumpAndSettle();

      expect(find.byType(AddContactDialog), findsNothing);
    });

    testWidgets('goes back to the options on the system back', (tester) async {
      await openDialog(tester);
      await tester.tap(find.text(loc.newConnectionDialog_scanQrCode));
      await tester.pumpAndSettle();

      await tester.binding.handlePopRoute();
      await tester.pumpAndSettle();

      expect(find.byType(AddContactDialog), findsOneWidget);
      expect(find.text(loc.newConnectionDialog_addByUsername), findsOneWidget);
      expect(find.text(loc.newConnectionDialog_scanInstruction), findsNothing);
    });

    testWidgets('closes from the username form on Escape', (tester) async {
      await openDialog(tester, size: desktopViewSize);
      await tester.tap(find.text(loc.newConnectionDialog_addByUsername));
      await tester.pumpAndSettle();

      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tester.pumpAndSettle();

      expect(find.byType(AddContactDialog), findsNothing);
    }, variant: desktopPlatform);

    testWidgets('closes a linked username with one tap outside', (
      tester,
    ) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async => _FakeUsernameHash());
      await openDialog(tester, username: _alice);

      await tester.tapAt(const Offset(4, 4));
      await tester.pumpAndSettle();

      expect(find.byType(AddContactDialog), findsNothing);
    });

    testWidgets('stays on the form while the request is on its way', (
      tester,
    ) async {
      final request = Completer<AddUsernameContactError?>();
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async => _FakeUsernameHash());
      when(requestToAlice).thenAnswer((_) => request.future);
      await openDialog(tester, username: _alice);
      await tester.tap(find.text(loc.newConnectionDialog_confirm2));
      await tester.pump();

      await tester.tap(backButton);
      await tester.binding.handlePopRoute();
      await tester.pump();

      expect(find.byType(EditableText), findsOneWidget);
      expect(find.text(loc.newConnectionDialog_scanQrCode), findsNothing);

      request.complete(null);
      await tester.pumpAndSettle();

      expect(find.byType(AddContactDialog), findsNothing);
    });

    testWidgets('sends one request for a repeated Enter', (tester) async {
      final request = Completer<AddUsernameContactError?>();
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async => _FakeUsernameHash());
      when(requestToAlice).thenAnswer((_) => request.future);
      await openDialog(tester, username: _alice);
      await tester.showKeyboard(find.byType(EditableText));

      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tester.pump();
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tester.pump();
      request.complete(null);
      await tester.pumpAndSettle();

      verify(requestToAlice).called(1);
    });

    testWidgets('closes from the username form with the close button', (
      tester,
    ) async {
      await openDialog(tester);
      await tester.tap(find.text(loc.newConnectionDialog_addByUsername));
      await tester.pumpAndSettle();

      await tester.tap(closeButton);
      await tester.pumpAndSettle();

      expect(find.byType(AddContactDialog), findsNothing);
    });
  });

  group('AddContactDialog scanner', () {
    late FakeScannerCamera camera;
    late List<ScannedContactCode> codes;

    setUp(() {
      camera = FakeScannerCamera();
      codes = [];
    });

    /// Opens the scanner, whose frames decode to the codes in [codes], one
    /// per frame, and nothing once they run out.
    Future<void> openScanner(
      WidgetTester tester, {
      ScannerCameraOpener? openCamera,
    }) async {
      await openDialog(
        tester,
        openCamera: openCamera ?? () async => camera,
        decode: (_, _) async => codes.isEmpty ? null : codes.removeAt(0),
      );
      await tester.tap(find.text(loc.newConnectionDialog_scanQrCode));
      await tester.pumpAndSettle();
    }

    Future<void> scan(WidgetTester tester, ScannedContactCode code) async {
      codes.add(code);
      camera.sendFrame();
      await tester.pumpAndSettle();
    }

    testWidgets('renders correctly', (tester) async {
      await openScanner(tester);

      expect(
        find.text(loc.newConnectionDialog_scanInstruction),
        findsOneWidget,
      );
      expect(camera.streaming, isTrue);
      expect(backButton, findsOneWidget);

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/add_contact_scanner.png'),
      );
    });

    testWidgets('opens the username form for a valid code', (tester) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async => _FakeUsernameHash());
      await openScanner(tester);

      await scan(tester, const .link(_alice));

      expect(camera.disposed, isTrue);
      final field = tester.widget<EditableText>(find.byType(EditableText));
      expect(field.controller.text, 'alice');
      expect(fieldFocused(tester), isFalse);
      expect(
        find.text(loc.newConnectionDialog_handleExists('alice')),
        findsOneWidget,
      );
      expect(find.text(loc.newConnectionDialog_confirm2), findsOneWidget);
    });

    testWidgets('leaves the keyboard down for a code scanned after typing', (
      tester,
    ) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async => _FakeUsernameHash());
      await openDialog(
        tester,
        openCamera: () async => camera,
        decode: (_, _) async => codes.isEmpty ? null : codes.removeAt(0),
      );
      await tester.tap(find.text(loc.newConnectionDialog_addByUsername));
      await tester.pumpAndSettle();
      await tester.tap(backButton);
      await tester.pumpAndSettle();
      await tester.tap(find.text(loc.newConnectionDialog_scanQrCode));
      await tester.pumpAndSettle();

      await scan(tester, const .link(_alice));

      expect(fieldFocused(tester), isFalse);
    });

    testWidgets('sends to a scanned code despite an older lookup', (
      tester,
    ) async {
      final linkLookup = Completer<UsernameHash?>();
      final martaHash = _FakeUsernameHash();
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) => linkLookup.future);
      when(() => userCubit.checkUsernameExists(username: _marta))
          .thenAnswer((_) async => martaHash);
      when(
        () => chatsRepository.createContactChat(
          username: any(named: 'username'),
          hash: any(named: 'hash'),
        ),
      ).thenAnswer((_) async => null);
      await openDialog(
        tester,
        username: _alice,
        openCamera: () async => camera,
        decode: (_, _) async => codes.isEmpty ? null : codes.removeAt(0),
        settle: false,
      );

      await tester.tap(backButton);
      await tester.pumpAndSettle();
      await tester.tap(find.text(loc.newConnectionDialog_scanQrCode));
      await tester.pumpAndSettle();
      codes.add(const .link(_marta));
      camera.sendFrame();
      await tester.pump();
      await tester.pump();
      linkLookup.complete(_FakeUsernameHash());
      await tester.pumpAndSettle();
      await tester.tap(find.text(loc.newConnectionDialog_confirm2));
      await tester.pumpAndSettle();

      verify(
        () => chatsRepository.createContactChat(
          username: _marta,
          hash: martaHash,
        ),
      ).called(1);
    });

    /// Opens the dialog on [_alice], whose lookup waits for [linkLookup],
    /// goes back and scans [_marta]'s code.
    Future<void> scanOverLinkLookup(
      WidgetTester tester,
      Completer<UsernameHash?> linkLookup,
    ) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) => linkLookup.future);
      when(() => userCubit.checkUsernameExists(username: _marta))
          .thenAnswer((_) async => _FakeUsernameHash());
      await openDialog(
        tester,
        username: _alice,
        openCamera: () async => camera,
        decode: (_, _) async => codes.isEmpty ? null : codes.removeAt(0),
        settle: false,
      );
      await tester.tap(backButton);
      await tester.pumpAndSettle();
      await tester.tap(find.text(loc.newConnectionDialog_scanQrCode));
      await tester.pumpAndSettle();
      codes.add(const .link(_marta));
      camera.sendFrame();
      // The spinner of a lookup that blocks the form never settles.
      await tester.pump();
      await tester.pump(const Duration(seconds: 1));
    }

    testWidgets('sends to a scanned code while an older lookup runs', (
      tester,
    ) async {
      final linkLookup = Completer<UsernameHash?>();
      final request = Completer<AddUsernameContactError?>();
      when(
        () => chatsRepository.createContactChat(
          username: _marta,
          hash: any(named: 'hash'),
        ),
      ).thenAnswer((_) => request.future);
      await scanOverLinkLookup(tester, linkLookup);

      await tester.tap(find.text(loc.newConnectionDialog_confirm2));
      await tester.pump();

      verify(
        () => chatsRepository.createContactChat(
          username: _marta,
          hash: any(named: 'hash'),
        ),
      ).called(1);

      linkLookup.complete(_FakeUsernameHash());
      await tester.pump();
      await tester.tap(backButton);
      await tester.pump();

      expect(find.byType(EditableText), findsOneWidget);

      request.complete(null);
      await tester.pumpAndSettle();

      expect(find.byType(AddContactDialog), findsNothing);
    });

    testWidgets('drops the failure of an older lookup', (tester) async {
      final linkLookup = Completer<UsernameHash?>();
      await scanOverLinkLookup(tester, linkLookup);

      linkLookup.completeError(StateError('offline'));
      await tester.pumpAndSettle();

      expect(find.text(loc.newConnectionDialog_error('alice')), findsNothing);
      expect(
        find.text(loc.newConnectionDialog_handleExists('marta')),
        findsOneWidget,
      );
    });

    testWidgets('rejects a code that is not an Air code', (tester) async {
      await openScanner(tester);

      await scan(tester, const .other());

      expect(
        find.text(loc.newConnectionDialog_scanError_notAirCode),
        findsOneWidget,
      );
      expect(camera.streaming, isTrue);
      expect(camera.disposed, isFalse);

      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/add_contact_scanner_error.png'),
      );
    });

    testWidgets('rejects an own code without a lookup', (tester) async {
      await openScanner(tester);

      await scan(tester, const .link(_firefly));

      expect(
        find.text(loc.newConnectionDialog_scanError_ownCode),
        findsOneWidget,
      );
      verifyNever(
        () => userCubit.hasPendingContactRequest(
          username: any(named: 'username'),
        ),
      );
      verifyNever(
        () => userCubit.checkUsernameExists(username: any(named: 'username')),
      );
    });

    testWidgets('rejects a code with a pending request', (tester) async {
      when(() => userCubit.hasPendingContactRequest(username: _alice))
          .thenAnswer((_) async => true);
      await openScanner(tester);

      await scan(tester, const .link(_alice));

      expect(
        find.text(loc.newConnectionDialog_scanError_pendingRequest('alice')),
        findsOneWidget,
      );
      verifyNever(
        () => userCubit.checkUsernameExists(username: any(named: 'username')),
      );
      expect(camera.disposed, isFalse);
    });

    testWidgets('rejects a code for a username that is gone', (tester) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async => null);
      await openScanner(tester);

      await scan(tester, const .link(_alice));

      expect(
        find.text(loc.newConnectionDialog_scanError_usernameNotFound('alice')),
        findsOneWidget,
      );
      expect(camera.disposed, isFalse);
    });

    testWidgets('tells when the lookup fails', (tester) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenThrow(StateError('offline'));
      await openScanner(tester);

      await scan(tester, const .link(_alice));

      expect(find.text(loc.newConnectionDialog_error('alice')), findsOneWidget);
      expect(camera.disposed, isFalse);
    });

    testWidgets('looks a code up again a while after the lookup failed', (
      tester,
    ) async {
      var lookups = 0;
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async {
            lookups += 1;
            if (lookups == 1) throw StateError('offline');
            return _FakeUsernameHash();
          });
      await openScanner(tester);

      await scan(tester, const .link(_alice));
      await scan(tester, const .link(_alice));
      expect(lookups, 1);

      await tester.pump(const Duration(seconds: 3));
      await scan(tester, const .link(_alice));

      expect(lookups, 2);
      expect(find.text(loc.newConnectionDialog_confirm2), findsOneWidget);
    });

    testWidgets('looks a rejected code up only once', (tester) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async => null);
      await openScanner(tester);

      await scan(tester, const .link(_alice));
      await scan(tester, const .link(_alice));

      verify(() => userCubit.checkUsernameExists(username: _alice)).called(1);
    });

    testWidgets('shows the reason of the code in view', (tester) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async => null);
      await openScanner(tester);

      await scan(tester, const .link(_alice));
      await scan(tester, const .other());
      await scan(tester, const .link(_alice));

      expect(
        find.text(loc.newConnectionDialog_scanError_usernameNotFound('alice')),
        findsOneWidget,
      );
      expect(
        find.text(loc.newConnectionDialog_scanError_notAirCode),
        findsNothing,
      );
    });

    testWidgets('looks a code up again after leaving the scanner', (
      tester,
    ) async {
      when(() => userCubit.checkUsernameExists(username: _alice))
          .thenAnswer((_) async => null);
      final cameras = <FakeScannerCamera>[];
      await openScanner(
        tester,
        openCamera: () async {
          camera = FakeScannerCamera();
          cameras.add(camera);
          return camera;
        },
      );
      await scan(tester, const .link(_alice));

      await tester.tap(backButton);
      await tester.pumpAndSettle();
      expect(cameras.single.disposed, isTrue);
      await tester.tap(find.text(loc.newConnectionDialog_scanQrCode));
      await tester.pumpAndSettle();

      expect(
        find.text(loc.newConnectionDialog_scanError_usernameNotFound('alice')),
        findsNothing,
      );
      await scan(tester, const .link(_alice));
      verify(() => userCubit.checkUsernameExists(username: _alice)).called(2);
    });

    testWidgets('offers the settings when the camera is denied', (
      tester,
    ) async {
      await openScanner(
        tester,
        openCamera: () async =>
            throw CameraException('CameraAccessDenied', 'denied'),
      );

      expect(find.text(loc.qrScanner_cameraAccessNeeded), findsOneWidget);
      expect(find.text(loc.qrScanner_openSettings), findsOneWidget);
    });

    testWidgets('offers the username form when the camera is denied', (
      tester,
    ) async {
      await openScanner(
        tester,
        openCamera: () async =>
            throw CameraException('CameraAccessDenied', 'denied'),
      );

      await tester.tap(find.text(loc.newConnectionDialog_addByUsername));
      await tester.pumpAndSettle();

      expect(find.byType(EditableText), findsOneWidget);
    });

    testWidgets('offers the username form without a camera', (tester) async {
      await openScanner(tester, openCamera: () async => null);

      await tester.tap(find.text(loc.newConnectionDialog_addByUsername));
      await tester.pumpAndSettle();

      expect(find.byType(EditableText), findsOneWidget);
      expect(fieldFocused(tester), isTrue);
    });
  });
}
