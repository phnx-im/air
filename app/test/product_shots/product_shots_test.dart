// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:io';
import 'dart:typed_data';

import 'package:air/features/chat/chat_details_cubit.dart';
import 'package:air/features/chat/chat_screen.dart';
import 'package:air/features/chat/chats_repository.dart' as chats_repository;
import 'package:air/features/chat_list/chat_list_view.dart';
import 'package:air/core/core.dart';
import 'package:air/l10n/app_localizations.dart';
import 'package:air/l10n/localizations_delegates.dart';
import 'package:air/l10n/supported_locales.dart';
import 'package:air/features/message_list/message_list_cubit.dart';
import 'package:air/features/navigation/navigation_cubit.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/features/navigation/app_tab_bar.dart';
import 'package:air/features/home/home_screen.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/features/user/users_cubit.dart';
import 'package:air/util/interface_scale.dart';
import 'package:air/util/time/app_clock.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:intl/date_symbol_data_local.dart';
import 'package:mocktail/mocktail.dart';
import 'package:provider/provider.dart';
import 'package:provider/single_child_widget.dart';
import 'package:system_date_time_format/system_date_time_format.dart';

import '../flutter_test_config.dart';
import '../bytes_port.dart';
import '../helpers.dart';
import '../features/message_list/message_list_test.dart';
import '../mocks.dart';
import 'content.dart';
import 'product_shot.dart';
import 'product_shot_device.dart';
import 'device_shot.dart';
import 'linux_window_frame.dart';

/// Override with `--dart-define=GOLDENS_DIR=path/to/dir`.
const _goldensDir = String.fromEnvironment(
  'GOLDENS_DIR',
  defaultValue: 'goldens',
);

/// Override with `--dart-define=FORCE_RENDER_ALL_PLATFORMS=true`
const _renderAllPlatforms = bool.fromEnvironment(
  'FORCE_RENDER_ALL_PLATFORMS',
  defaultValue: false,
);

/// Which shot to record: `marketing` (the store canvas -- headline, subtitle
/// and the device framed on a coloured background) or `device` (the framed
/// device alone, on a transparent background).
///
/// The two go to different places, so a run records one or the other, never
/// both. This repo records the marketing shots; the device shots are recorded
/// into the private campaign directories, which pass
/// `--dart-define=SHOT_VARIANT=device`.
///
/// Linux is the exception: Flathub takes plain window screenshots, so its
/// marketing shot is the app in a GNOME window, and it has no device shot.
const _shotVariant = String.fromEnvironment(
  'SHOT_VARIANT',
  defaultValue: 'marketing',
);

const _marketingShots = _shotVariant == 'marketing';

String _golden(String name) => '$_goldensDir/$name';

const androidPhysicalSize = Size(2160, 3840);
const iosPhysicalSize = Size(1290, 2796);
// One of the sizes accepted by the Mac App Store (16:10 retina).
const laptopPhysicalSize = Size(2880, 1800);

/// Every host/target combination a product shot is recorded for.
const _productShotsMatrix = [
  ProductShotInfo(hostPlatform: 'macos', targetPlatform: TargetPlatform.iOS),
  ProductShotInfo(hostPlatform: 'macos', targetPlatform: TargetPlatform.macOS),
  ProductShotInfo(
    hostPlatform: 'linux',
    targetPlatform: TargetPlatform.android,
  ),
  ProductShotInfo(hostPlatform: 'linux', targetPlatform: TargetPlatform.linux),
];

/// The marketing canvas size for a framed product shot, distinct from the
/// device's own screen resolution (used as-is for the frameless shots).
Size _canvasSizeFor(TargetPlatform platform) {
  switch (platform) {
    case TargetPlatform.android:
      return androidPhysicalSize;
    case TargetPlatform.iOS:
      return iosPhysicalSize;
    case TargetPlatform.macOS:
    case TargetPlatform.windows:
    case TargetPlatform.linux:
      // Laptop/desktop devices are landscape, so they share the macOS
      // canvas rather than being squeezed into a portrait phone canvas.
      return laptopPhysicalSize;
    default:
      throw "Unsupported platform";
  }
}

/// The golden filename slug for a depicted platform, matching the names the
/// store listings already reference.
String _platformSlug(TargetPlatform platform) => switch (platform) {
  TargetPlatform.android => 'android',
  TargetPlatform.iOS => 'ios',
  TargetPlatform.macOS => 'macos',
  TargetPlatform.windows => 'windows',
  TargetPlatform.linux => 'linux',
  _ => throw "Unsupported platform",
};

/// The hand-declared device the tinted marketing bezel or the Linux window is
/// drawn around.
ProductShotDevice _marketingDeviceFor(TargetPlatform platform) =>
    ProductShotDevices.forPlatform(switch (platform) {
      TargetPlatform.android => ProductShotPlatform.android,
      TargetPlatform.iOS => ProductShotPlatform.ios,
      TargetPlatform.macOS => ProductShotPlatform.macos,
      TargetPlatform.windows => ProductShotPlatform.windows,
      TargetPlatform.linux => ProductShotPlatform.linux,
      _ => throw "Unsupported platform",
    });

bool _isDesktopPlatform(TargetPlatform platform) => switch (platform) {
  TargetPlatform.macOS ||
  TargetPlatform.windows ||
  TargetPlatform.linux => true,
  _ => false,
};

/// On desktop the real app always shows the chat list beside the open chat,
/// so the shot needs the split layout instead of just the chat on its own.
Widget _chatShot(TargetPlatform platform, Widget chat) =>
    _isDesktopPlatform(platform)
    ? HomeScreenDesktopLayout(chatList: const ChatListView(), chat: chat)
    : chat;

class ProductShotInfo {
  const ProductShotInfo({
    required this.hostPlatform,
    required this.targetPlatform,
  });

  final String hostPlatform;
  final TargetPlatform targetPlatform;
}

/// Providers + app scaffolding shared by every product shot subject.
///
/// [shot] is a [ProductShot] for the marketing variant, or a [DeviceShotFrame]
/// or [LinuxWindowFrame] for the frameless shots, which also centers it on a
/// transparent background instead of stretching it under the marketing canvas.
Widget _buildProductShotSubject({
  required List<SingleChildWidget> providers,
  required Widget shot,
  Brightness brightness = Brightness.light,
  bool frameless = false,
}) => MultiProvider(
  providers: providers,
  child: SDTFScope(
    child: Builder(
      builder: (context) => MaterialApp(
        debugShowCheckedModeBanner: false,
        theme: testThemeData(.light, withColorEmojis: true),
        darkTheme: testThemeData(.dark, withColorEmojis: true),
        themeMode: brightness == Brightness.dark ? .dark : .light,
        localizationsDelegates: appLocalizationsDelegates,
        supportedLocales: supportedLocalesWithFallback(
          AppLocalizations.supportedLocales,
          const Locale('en', 'US'),
        ),
        localeListResolutionCallback: resolveLocaleList,
        locale: contentLocale,
        home: Material(
          color: frameless ? Colors.transparent : null,
          child: MediaQuery(
            data: MediaQuery.of(context)
                .copyWith(platformBrightness: brightness),
            // Pinned to content.dart's contentNow, so live time labels don't
            // drift from the fabricated message/chat timestamps as real time
            // passes.
            child: AppClock.fixed(
              contentNow,
              child: frameless ? Center(child: shot) : shot,
            ),
          ),
        ),
      ),
    ),
  ),
);

/// The marketing chrome colors for one brightness variant of a product shot.
///
/// [frameColor] tints the bezel the marketing shot draws around the app. The
/// device shots have no use for it: their bodies are real device artwork.
class _ShotPalette {
  const _ShotPalette({
    required this.backgroundColor,
    required this.titleColor,
    required this.subtitleColor,
    required this.frameColor,
  });

  final Color frameColor;
  final Color backgroundColor;
  final Color titleColor;
  final Color subtitleColor;
}

/// Everything one product shot subject (chat list, a private chat, a group
/// chat, ...) needs: its marketing copy/colors, the providers backing it, and
/// the screen to depict for a given target platform.
class _ProductShotSpec {
  const _ProductShotSpec({
    required this.goldenPrefix,
    required this.lightPalette,
    required this.darkPalette,
    required this.buildProviders,
    required this.buildScreen,
    this.hasWindowShot = true,
  });

  final String goldenPrefix;
  final _ShotPalette lightPalette;
  final _ShotPalette darkPalette;

  /// Builds fresh mocks/providers for a single test run. Takes the platform
  /// because the desktop shots open a chat the mobile ones do not.
  final List<SingleChildWidget> Function(TargetPlatform platform)
  buildProviders;

  final Widget Function(TargetPlatform platform) buildScreen;

  /// Whether to record the Linux window shot.
  final bool hasWindowShot;

  /// Read only for the marketing shots, so a content set recording just the
  /// device shots can leave the copy out.
  ShotCopy get copy => shotCopy(goldenPrefix);

  _ShotPalette paletteFor(Brightness brightness) =>
      brightness == Brightness.dark ? darkPalette : lightPalette;
}

/// Registers the golden tests for [spec] across [_productShotsMatrix], in
/// light and dark, for whichever shot [_shotVariant] selects.
void _testProductShots(String groupName, _ProductShotSpec spec) {
  setUp(() async {
    await loadFonts(withColorEmojis: true);
  });

  group(groupName, () {
    for (final productShotInfo in _productShotsMatrix) {
      final platform = productShotInfo.targetPlatform;
      final windowShot = platform == TargetPlatform.linux;
      if (windowShot && (!_marketingShots || !spec.hasWindowShot)) continue;

      for (final brightness in Brightness.values) {
        final palette = spec.paletteFor(brightness);
        final isDark = brightness == Brightness.dark;
        final variantSuffix = isDark ? ', dark' : '';
        final goldenSuffix = isDark ? '.dark' : '';

        final marketingDevice = _marketingDeviceFor(platform);
        final deviceShotDevice = platform.deviceShot(brightness: brightness);
        final identifier = _marketingShots
            ? _platformSlug(platform)
            : deviceShotDevice.identifier;
        final name = _marketingShots
            ? marketingDevice.name
            : deviceShotDevice.name;

        // The marketing canvas is a store-mandated pixel size. The frameless
        // shots have no such size, so they take the frame scaled by the
        // device's own pixel ratio, landing near a real screenshot's
        // resolution.
        final Size logicalSize;
        if (windowShot) {
          logicalSize =
              LinuxWindowFrame.sizeFor(marketingDevice.screenSize) *
              marketingDevice.pixelRatio;
        } else if (_marketingShots) {
          logicalSize = _canvasSizeFor(platform);
        } else {
          logicalSize =
              deviceShotDevice.frameBounds.size * deviceShotDevice.exportScale;
        }

        testProductShot(
          "$groupName ($name$variantSuffix)",
          productShotInfo: productShotInfo,
          logicalSize: logicalSize,
          (tester) async {
            final screen = InterfaceScale(child: spec.buildScreen(platform));
            final Widget shot;
            if (windowShot) {
              shot = LinuxWindowFrame(
                screenSize: marketingDevice.screenSize,
                devicePixelRatio: marketingDevice.pixelRatio,
                title: 'Air',
                scale: marketingDevice.pixelRatio,
                child: screen,
              );
            } else if (_marketingShots) {
              shot = ProductShot(
                size: _canvasSizeFor(platform),
                backgroundColor: palette.backgroundColor,
                titleColor: palette.titleColor,
                subtitleColor: palette.subtitleColor,
                frameColor: palette.frameColor,
                title: spec.copy.title,
                subtitle: spec.copy.subtitle,
                brightness: brightness,
                device: marketingDevice,
                child: screen,
              );
            } else {
              shot = DeviceShotFrame(
                device: deviceShotDevice,
                scale: deviceShotDevice.exportScale,
                child: screen,
              );
            }
            await tester.pumpWidget(
              _buildProductShotSubject(
                providers: spec.buildProviders(platform),
                brightness: brightness,
                frameless: windowShot || !_marketingShots,
                shot: shot,
              ),
            );
            await _precacheImages(tester);
            await tester.pumpAndSettle();

            await expectLater(
              find.byType(shot.runtimeType),
              matchesGoldenFile(
                _golden("${spec.goldenPrefix}.$identifier$goldenSuffix.png"),
              ),
            );
          },
        );
      }
    }
  });
}

_ProductShotSpec _chatListSpec() => _ProductShotSpec(
  goldenPrefix: 'chat_list',
  // The desktop chat list opens a chat, so its window shot would repeat the
  // private chat one.
  hasWindowShot: false,
  lightPalette: _ShotPalette(
    backgroundColor: Primitive.neutral(NeutralShade.s100),
    titleColor: Primitive.neutral(NeutralShade.s800),
    subtitleColor: Primitive.neutral(NeutralShade.s600),
    frameColor: Primitive.neutral(NeutralShade.s300),
  ),
  darkPalette: _ShotPalette(
    backgroundColor: Primitive.neutral(NeutralShade.s900),
    titleColor: Primitive.neutral(NeutralShade.s50),
    subtitleColor: Primitive.neutral(NeutralShade.s400),
    frameColor: Primitive.neutral(NeutralShade.s700),
  ),
  buildProviders: (platform) {
    final isDesktop = _isDesktopPlatform(platform);
    final navigationCubit = MockNavigationCubit();
    final userCubit = MockUserCubit();
    final usersCubit = MockUsersCubit();
    final userSettingsCubit = MockUserSettingsCubit();
    final attachmentsRepository = MockAttachmentsRepository();

    // Desktop shows a chat beside the list, so point navigation at the one
    // the shot opens. Mobile has none open, and a selected row would be wrong.
    when(() => navigationCubit.state).thenReturn(
      isDesktop
          ? NavigationState.home(
              home: HomeNavigationState(chatOpen: true, chatId: privateChat.id),
            )
          : const NavigationState.home(),
    );
    when(() => userCubit.state).thenReturn(MockUiUser(id: ownIdx));
    when(
      () => usersCubit.state,
    ).thenReturn(MockUsersState(profiles: userProfiles, defaultUserId: ownId));
    when(() => userSettingsCubit.state).thenReturn(
      UserSettings(
        experimentalFeatures: false,
        interfaceScale: _marketingDeviceFor(platform).interfaceScale,
      ),
    );

    return [
      RepositoryProvider<AttachmentsRepository>.value(
        value: attachmentsRepository,
      ),
      RepositoryProvider<PicturesRepository>.value(
        value: _picturesRepository(),
      ),
      RepositoryProvider<chats_repository.ChatsRepository>.value(
        value: FakeChatsRepository(chats),
      ),
      BlocProvider<NavigationCubit>.value(value: navigationCubit),
      BlocProvider<UserCubit>.value(value: userCubit),
      BlocProvider<UsersCubit>.value(value: usersCubit),
      BlocProvider<UserSettingsCubit>.value(value: userSettingsCubit),
      if (isDesktop)
        ..._openChatProviders(
          chat: privateChat,
          members: privateChatMembers,
          messages: privateChatMessages,
          attachmentImages: privateChatAttachmentImages,
          attachmentsRepository: attachmentsRepository,
        ),
    ];
  },
  // On desktop the chat list is a pane beside the open chat, not a full screen
  // with a tab bar, so mirror what the real app builds per platform.
  buildScreen: (platform) => _isDesktopPlatform(platform)
      ? _chatShot(
          platform,
          const ChatScreenView(createMessageCubit: createMockMessageCubit),
        )
      : const Stack(
          children: [
            Positioned.fill(child: ChatListView(scaffold: true)),
            Positioned(left: 0, right: 0, bottom: 0, child: AppTabBar()),
          ],
        ),
);

/// The mocked cubits and attachment stubs an open chat needs, shared by the
/// chat shots and the desktop chat list shot.
List<SingleChildWidget> _openChatProviders({
  required UiChatDetails chat,
  required List<UiUserId> members,
  required List<UiChatMessage> messages,
  required Map<AttachmentId, Uint8List> attachmentImages,
  required MockAttachmentsRepository attachmentsRepository,
}) {
  final chatDetailsCubit = MockChatDetailsCubit();
  final messageListCubit = MockMessageListCubit();

  when(() => chatDetailsCubit.state)
      .thenReturn(ChatDetailsState(chat: chat, members: members));
  when(
    () => chatDetailsCubit.markAsRead(
      untilMessageId: any(named: "untilMessageId"),
      untilTimestamp: any(named: "untilTimestamp"),
    ),
  ).thenAnswer((_) => Future.value());
  when(
    () => chatDetailsCubit.storeDraft(
      draftMessage: any(named: "draftMessage"),
      isCommitted: any(named: "isCommitted"),
    ),
  ).thenAnswer((_) async => Future.value());
  messageListCubit.setState(
    messages,
    isConnectionChat: chat.chatType is UiChatType_Connection,
  );
  _stubAttachments(attachmentsRepository, attachmentImages);
  when(
    () => attachmentsRepository.statusStream(
      attachmentId: any(named: "attachmentId"),
    ),
  ).thenAnswer((_) => Stream.value(const UiAttachmentStatus.completed()));

  return [
    BlocProvider<ChatDetailsCubit>.value(value: chatDetailsCubit),
    BlocProvider<MessageListCubit>.value(value: messageListCubit),
  ];
}

/// A private chat and a group chat only differ in which conversation they
/// depict, so they share this spec and just plug in their own fixtures.
_ProductShotSpec _chatSpec({
  required String goldenPrefix,
  required _ShotPalette lightPalette,
  required _ShotPalette darkPalette,
  required UiChatDetails chat,
  required List<UiUserId> members,
  required List<UiChatMessage> messages,
  required Map<AttachmentId, Uint8List> attachmentImages,
}) => _ProductShotSpec(
  goldenPrefix: goldenPrefix,
  lightPalette: lightPalette,
  darkPalette: darkPalette,
  buildProviders: (platform) {
    final navigationCubit = MockNavigationCubit();
    final userCubit = MockUserCubit();
    final contactsCubit = MockUsersCubit();
    final userSettingsCubit = MockUserSettingsCubit();
    final attachmentsRepository = MockAttachmentsRepository();

    when(() => navigationCubit.state).thenReturn(
      NavigationState.home(
        home: HomeNavigationState(chatOpen: true, chatId: chat.id),
      ),
    );
    when(() => userCubit.state).thenReturn(MockUiUser(id: ownIdx));
    when(() => contactsCubit.state)
        .thenReturn(MockUsersState(profiles: userProfiles));
    when(() => userSettingsCubit.state).thenReturn(
      UserSettings(
        interfaceScale: _marketingDeviceFor(platform).interfaceScale,
      ),
    );

    return [
      RepositoryProvider<AttachmentsRepository>.value(
        value: attachmentsRepository,
      ),
      RepositoryProvider<PicturesRepository>.value(
        value: _picturesRepository(),
      ),
      RepositoryProvider<chats_repository.ChatsRepository>.value(
        value: FakeChatsRepository(chats),
      ),
      BlocProvider<NavigationCubit>.value(value: navigationCubit),
      BlocProvider<UserCubit>.value(value: userCubit),
      BlocProvider<UsersCubit>.value(value: contactsCubit),
      BlocProvider<UserSettingsCubit>.value(value: userSettingsCubit),
      ..._openChatProviders(
        chat: chat,
        members: members,
        messages: messages,
        attachmentImages: attachmentImages,
        attachmentsRepository: attachmentsRepository,
      ),
    ];
  },
  buildScreen: (platform) => _chatShot(
    platform,
    const ChatScreenView(createMessageCubit: createMockMessageCubit),
  ),
);

_ProductShotSpec _privateChatSpec() => _chatSpec(
  goldenPrefix: 'private_chat',
  lightPalette: _ShotPalette(
    backgroundColor: Primitive.chromatic(Hue.orange, Shade.s50),
    titleColor: Primitive.chromatic(Hue.orange, Shade.s800),
    subtitleColor: Primitive.chromatic(Hue.orange, Shade.s600),
    frameColor: Primitive.chromatic(Hue.orange, Shade.s300),
  ),
  darkPalette: _ShotPalette(
    backgroundColor: Primitive.chromatic(Hue.orange, Shade.s900),
    titleColor: Primitive.chromatic(Hue.orange, Shade.s50),
    subtitleColor: Primitive.chromatic(Hue.orange, Shade.s300),
    frameColor: Primitive.chromatic(Hue.orange, Shade.s700),
  ),
  chat: privateChat,
  members: privateChatMembers,
  messages: privateChatMessages,
  attachmentImages: privateChatAttachmentImages,
);

_ProductShotSpec _groupChatSpec() => _chatSpec(
  goldenPrefix: 'group_chat',
  lightPalette: _ShotPalette(
    backgroundColor: Primitive.chromatic(Hue.blue, Shade.s50),
    titleColor: Primitive.chromatic(Hue.blue, Shade.s800),
    subtitleColor: Primitive.chromatic(Hue.blue, Shade.s600),
    frameColor: Primitive.chromatic(Hue.blue, Shade.s300),
  ),
  darkPalette: _ShotPalette(
    backgroundColor: Primitive.chromatic(Hue.blue, Shade.s900),
    titleColor: Primitive.chromatic(Hue.blue, Shade.s50),
    subtitleColor: Primitive.chromatic(Hue.blue, Shade.s300),
    frameColor: Primitive.chromatic(Hue.blue, Shade.s700),
  ),
  chat: groupChat,
  members: groupChatMembers,
  messages: groupChatMessages,
  attachmentImages: groupChatAttachmentImages,
);

void main() {
  setUpAll(() async {
    await initializeDateFormatting();
    registerFallbackValue(0.messageId());
    registerFallbackValue(0.userId());
    registerFallbackValue(0.attachmentId());
    registerFallbackValue(const BytesPort(port: 0));
    registerFallbackValue(
      PictureRef(hash: '', source: PictureSource.user(0.userId())),
    );

    final base = goldenFileComparator as LocalFileComparatorWithThreshold;
    goldenFileComparator = LocalFileComparatorWithThreshold(
      Uri.parse('${base.basedir}test.dart'),
      base.threshold,
      platformSuffix: false,
    );
  });

  _testProductShots('Chat List', _chatListSpec());
  _testProductShots('Private Chat', _privateChatSpec());
  _testProductShots('Group Chat', _groupChatSpec());
}

/// Stubs each attachment id to its own image, since the mocked repository
/// otherwise can't tell which attachment is being requested.
///
/// The classification has to resolve to `false` for the still image to be
/// painted at all, otherwise [AttachmentImage] stays on the download overlay.
void _stubAttachments(
  MockAttachmentsRepository attachmentsRepository,
  Map<AttachmentId, Uint8List> images,
) {
  when(
    () => attachmentsRepository.isAttachmentAnimated(
      attachmentId: any(named: "attachmentId"),
      retryDownloadIfFailed: any(named: "retryDownloadIfFailed"),
    ),
  ).thenAnswer((_) async => false);

  for (final entry in images.entries) {
    when(
      () => attachmentsRepository.loadThumbnail(
        attachmentId: entry.key,
        retryDownloadIfFailed: any(named: "retryDownloadIfFailed"),
        sink: any(named: "sink"),
      ),
    ).thenAnswer(answerBytes(entry.value));
    when(
      () => attachmentsRepository.loadImageAttachment(
        attachmentId: entry.key,
        retryDownloadIfFailed: any(named: "retryDownloadIfFailed"),
        sink: any(named: "sink"),
      ),
    ).thenAnswer(answerBytes(entry.value));
  }
}

/// Serves the fixture pictures by hash.
MockPicturesRepository _picturesRepository() {
  final repository = MockPicturesRepository();
  when(
    () => repository.load(
      picture: any(named: "picture"),
      sink: any(named: "sink"),
    ),
  ).thenAnswer((invocation) async {
    final picture = invocation.namedArguments[#picture] as PictureRef;
    return answerBytes(pictureBytes[picture.hash])(invocation);
  });
  return repository;
}

/// [productShotInfo.hostPlatform] is the OS that records the shot, not the
/// device it depicts: the iOS shots are recorded on macOS because that is
/// where the San Francisco system font is available.
/// [productShotInfo.targetPlatform] is the depicted platform, which drives
/// the typescale and the device type independently of the host.
void testProductShot(
  String description,
  WidgetTesterCallback callback, {
  required ProductShotInfo productShotInfo,
  required Size logicalSize,
}) async {
  testWidgets(
    description,
    (tester) async {
      debugDisableShadows = false;

      // A golden is captured at one image pixel per logical pixel, so the
      // view renders 1:1 and [logicalSize] is the output size. The metrics the
      // app itself sees are the depicted device's, applied by the frame
      // through a nested MediaQuery.
      tester.view.physicalSize = logicalSize;
      tester.view.devicePixelRatio = 1.0;
      addTearDown(() {
        tester.view.resetPhysicalSize();
        tester.view.resetDevicePixelRatio();
      });

      try {
        await callback(tester);
      } finally {
        debugDisableShadows = true;
      }
    },
    skip:
        !_renderAllPlatforms &&
        Platform.operatingSystem != productShotInfo.hostPlatform,
    variant: TargetPlatformVariant.only(productShotInfo.targetPlatform),
  );
}

/// Preload all images in the widget tree.
///
/// This is necessary in tests, otherwise the images will not be rendered.
///
/// Will be called inside `tester.runAsync`. Otherwise, `precacheImage` will
/// never complete due to fake-async.
Future<void> _precacheImages(WidgetTester tester) async {
  // [AttachmentImage] inserts its [Image] child only after an async
  // classification step resolves; settle once so the tree contains every
  // [Image] we need to precache.
  await tester.pumpAndSettle();
  await tester.runAsync(() async {
    final elements = tester.elementList(find.byType(DecoratedBox));
    for (Element element in elements) {
      final widget = element.widget as DecoratedBox;
      final image = switch (widget.decoration) {
        BoxDecoration(:final image) => image,
        ShapeDecoration(:final image) => image,
        _ => null,
      };
      if (image != null) {
        await precacheImage(image.image, element);
      }
    }

    final attachmentElements = tester.elementList(find.byType(Image));
    for (Element element in attachmentElements) {
      final image = element.widget as Image;
      await precacheImage(image.image, element);
    }
  });
}
