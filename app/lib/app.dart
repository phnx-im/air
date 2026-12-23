// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:air/core/core.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/material/scroll_behavior.dart';
import 'package:air/ds/material/theme_data.dart';
import 'package:air/features/chat_list/add_contact_dialog.dart';
import 'package:air/features/chat_list/contact_link_opener.dart';
import 'package:air/features/navigation/app_router.dart';
import 'package:air/features/navigation/navigation_cubit.dart';
import 'package:air/features/navigation/navigation_restoration.dart';
import 'package:air/features/onboarding/registration_cubit.dart';
import 'package:air/features/user/user_session_cubit.dart';
import 'package:air/features/user/user_session_scope.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/l10n/language_options.dart';
import 'package:air/l10n/supported_locales.dart';
import 'package:air/platform/app_lifecycle_handler.dart';
import 'package:air/platform/method_channel.dart';
import 'package:air/platform/notifications.dart';
import 'package:air/share/pending_share.dart';
import 'package:air/util/interface_scale.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:air/util/theme_override.dart';
import 'package:air/util/time/app_clock.dart';
import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:logging/logging.dart';
import 'package:provider/provider.dart';
import 'package:system_date_time_format/system_date_time_format.dart';
import 'package:uuid/uuid.dart';

final _appRouter = AppRouter();

class App extends StatefulWidget {
  const App({super.key, this.clientRecordId, this.headless = false});

  /// When set, this client record is opened at startup instead of the default
  /// one.
  final UuidValue? clientRecordId;

  /// Started without UI, to keep the background connection, see `AirEngine.kt`
  final bool headless;

  @override
  State<App> createState() => _AppState();
}

class _AppState extends State<App> {
  final CoreClient _coreClient = CoreClient();
  late final _lifecycleHandler = AppLifecycleHandler(
    coreClient: _coreClient,
    headless: widget.headless,
  );
  final _log = Logger('App');

  final StreamController<ChatId> _openedNotificationController =
      StreamController<ChatId>();
  late final StreamSubscription<ChatId> _openedNotificationSubscription;
  final StreamController<ShareHandoff> _shareHandoffController =
      StreamController<ShareHandoff>();
  late final StreamSubscription<ShareHandoff> _shareHandoffSubscription;
  final StreamController<String> _openedLinkController =
      StreamController<String>();
  late final StreamSubscription<String> _openedLinkSubscription;
  late final ContactLinkOpener _contactLinkOpener;
  final NavigationCubit _navigationCubit = NavigationCubit(
    notificationContext: NotificationContextBase(
      notificationService: DartNotificationServiceExtension.create(),
    ),
    // Navigation state is restored only on Android.
    restoration: defaultTargetPlatform == TargetPlatform.android
        ? NavigationRestoration(ServicesBinding.instance.restorationManager)
        : null,
  );
  final UserSettingsCubit _userSettingsCubit = UserSettingsCubit();
  final AppLocaleCubit _appLocaleCubit = AppLocaleCubit();

  @override
  void initState() {
    super.initState();
    _lifecycleHandler.start();

    initMethodChannel(
      _openedNotificationController.sink,
      _shareHandoffController.sink,
      _openedLinkController.sink,
    );
    _openedNotificationSubscription = _openedNotificationController.stream
        .listen((chatId) {
          // Dismiss any active overlays before navigating to the chat
          _appRouter.dismissOverlays();
          _navigationCubit.openChat(chatId);
        });
    _shareHandoffSubscription = _shareHandoffController.stream.listen(
      _onShareHandoff,
    );
    _contactLinkOpener = ContactLinkOpener(
      navigationCubit: _navigationCubit,
      show: (username) => unawaited(_showContactLink(username)),
    );
    _openedLinkSubscription = _openedLinkController.stream.listen(
      _onOpenedLink,
    );

    // Fetch potential initial notification that launched the app on Android
    // cold start. The share handoff is consumed in `_loadInitialUser`.
    unawaited(consumeInitialNotification(_openedNotificationController.sink));
    unawaited(consumeInitialLink(_openedLinkController.sink));
  }

  /// Routes content the Android share activity handed over.
  void _onShareHandoff(ShareHandoff handoff) {
    if (_coreClient.maybeUser == null ||
        _navigationCubit.state.isCreatingAccount) {
      _log.info('Dropping a share handoff: no usable user is loaded');
      unawaited(handoff.share.deleteFiles());
      return;
    }
    _appRouter.dismissOverlays();
    _navigationCubit.openShare(handoff.share, chatId: handoff.chatId);
  }

  void _onOpenedLink(String url) {
    final username = parseContactLink(url: url);
    if (username == null) {
      _log.warning('Dropping an opened link that is not a contact link');
      return;
    }
    _contactLinkOpener.open(username);
  }

  Future<void> _showContactLink(UiUsername username) async {
    _appRouter.dismissOverlays();
    _navigationCubit.openHome();
    await SchedulerBinding.instance.endOfFrame;
    final shown = _appRouter.showDialogOverPages(
      (_) => AddContactDialog(username: username),
    );
    if (!shown) {
      _log.warning('Dropping a contact link: no navigator is mounted');
    }
  }

  @override
  void dispose() {
    _lifecycleHandler.stop();
    _openedNotificationSubscription.cancel();
    _openedNotificationController.close();
    _shareHandoffSubscription.cancel();
    _shareHandoffController.close();
    _contactLinkOpener.dispose();
    _openedLinkSubscription.cancel();
    _openedLinkController.close();
    _userSettingsCubit.close();
    _appLocaleCubit.close();
    _navigationCubit.close();
    super.dispose();
  }

  /// Loads the client record given on the command line, or the default user.
  Future<void> _loadInitialUser() async {
    final clientRecordId = widget.clientRecordId;
    try {
      if (clientRecordId == null) {
        await _coreClient.loadDefaultUser();
      } else {
        _log.info(
          "Loading client record from the command line: $clientRecordId",
        );
        await _coreClient.loadUser(clientRecordId: clientRecordId);
      }
    } catch (error) {
      _log.severe(
        "Error loading client record ${clientRecordId ?? 'default'}: $error",
      );
    }
    // When loading failed: the share is dropped and files are deleted.
    await consumeInitialShare(_shareHandoffController.sink);
  }

  @override
  Widget build(BuildContext context) {
    return MultiBlocProvider(
      providers: [
        Provider.value(value: _coreClient),
        BlocProvider<NavigationCubit>.value(value: _navigationCubit),
        BlocProvider<UserSettingsCubit>.value(value: _userSettingsCubit),
        BlocProvider<AppLocaleCubit>.value(value: _appLocaleCubit),
        BlocProvider<RegistrationCubit>(
          create: (context) => RegistrationCubit(coreClient: _coreClient),
        ),
        BlocProvider<UserSessionCubit>(
          create: (_) {
            unawaited(_loadInitialUser());
            return UserSessionCubit(
              coreClient: _coreClient,
              navigationCubit: _navigationCubit,
              userSettingsCubit: _userSettingsCubit,
              appLocaleCubit: _appLocaleCubit,
            );
          },
          lazy: false, // immediately try to load the user
        ),
      ],
      child: ThemeOverride(
        child: InterfaceScale(
          // SDTFScope exposes date & time formatting system preferences
          child: SDTFScope(
            // One clock for every live timestamp in the app.
            child: AppClock(
              child: Builder(
                builder: (context) {
                  final userLocaleCode = context.select(
                    (UserSettingsCubit cubit) => cubit.state.locale,
                  );
                  final appLocale = context.select(
                    (AppLocaleCubit cubit) => cubit.state,
                  );
                  // Prefer the persisted user locale over the in-memory one.
                  final locale = localeFromTag(userLocaleCode) ?? appLocale;

                  return MaterialApp.router(
                    scrollBehavior: const AppScrollBehavior(),
                    onGenerateTitle: (context) =>
                        AppLocalizations.of(context).appTitle,
                    localizationsDelegates: appLocalizationsDelegates,
                    supportedLocales: supportedLocalesWithFallback(
                      AppLocalizations.supportedLocales,
                      const Locale('en', 'US'),
                    ),
                    localeListResolutionCallback: resolveLocaleList,
                    locale: locale,
                    debugShowCheckedModeBanner: false,
                    theme: lightTheme,
                    darkTheme: darkTheme,
                    routerConfig: _appRouter,
                    builder: (context, router) => UserSessionScope(
                      appStateStream: _lifecycleHandler.appStateStream,
                      child: BlocListener<NavigationCubit, NavigationState>(
                        // Drop the keyboard focus whenever we navigate, e.g. leaving
                        // a chat's message composer to open the contact/chat
                        // details. Otherwise the composer's FocusNode keeps focus
                        // while sitting under the pushed screens, and on iOS the
                        // keyboard reappears when a pageless route on top (like the
                        // safety code screen) is popped, because Flutter restores
                        // focus to it.
                        //
                        // Only touch devices have a software keyboard, and on
                        // desktop we want the composer to keep its focus, so this
                        // is scoped to non-desktop. The listener already only fires
                        // when the navigation state actually changes.
                        listenWhen: (previous, current) =>
                            !DeviceType.isDesktop,
                        listener: (context, state) =>
                            FocusManager.instance.primaryFocus?.unfocus(),
                        child: RootScaffold(child: router!),
                      ),
                    ),
                  );
                },
              ),
            ),
          ),
        ),
      ),
    );
  }
}
