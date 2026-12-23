// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:air/core/core.dart';
import 'package:air/ds/components/button/button.dart';
import 'package:air/ds/components/button_icon/button_icon.dart';
import 'package:air/ds/components/menu/menu.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/popup_menu/popup_menu.dart';
import 'package:air/features/developer/developer_settings_section.dart';
import 'package:air/features/developer/developer_unlock.dart';
import 'package:air/features/navigation/navigation_state.dart';
import 'package:air/features/user/avatar.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/user/user_session_cubit.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/features/user/users_cubit.dart';
import 'package:air/features/you/add_username_dialog.dart';
import 'package:air/features/you/change_display_name_dialog.dart';
import 'package:air/features/you/contact_us_modal.dart';
import 'package:air/features/you/delete_account_dialog.dart';
import 'package:air/features/you/invitation_codes_cubit.dart';
import 'package:air/features/you/invitation_codes_modal.dart';
import 'package:air/features/you/licenses_modal.dart';
import 'package:air/features/you/linked_devices_screen.dart';
import 'package:air/features/you/profile_actions.dart';
import 'package:air/features/you/remove_username_dialog.dart';
import 'package:air/features/you/you_fields.dart';
import 'package:air/l10n/language_options.dart';
import 'package:air/l10n/language_picker_menu.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/platform/background_connection.dart';
import 'package:air/platform/updater.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:logging/logging.dart';

final _log = Logger('YouSections');

/// Title of a section, as shown in the header above its content.
String youSectionTitle(AppLocalizations loc, YouSection section) =>
    switch (section) {
      YouSection.profile => loc.youSection_profile,
      YouSection.devices => loc.userSettingsScreen_devices,
      YouSection.account => loc.userSettingsScreen_accountSection,
      YouSection.preferences => loc.youSection_preferences,
      YouSection.help => loc.userSettingsScreen_helpSection,
      YouSection.developer => loc.youSection_developer,
    };

/// The body of one profile section, shared by the two-pane detail pane and the
/// phone's pushed section screen. The header naming the section belongs to the
/// host, so a section never repeats its own title.
class YouSectionContent extends StatelessWidget {
  const YouSectionContent({super.key, required this.section});

  final YouSection section;

  @override
  Widget build(BuildContext context) => switch (section) {
    YouSection.profile => const ProfileSection(),
    YouSection.devices => const LinkedDevicesSection(),
    YouSection.account => const AccountSection(),
    YouSection.preferences => const PreferencesSection(),
    YouSection.help => const HelpSection(),
    YouSection.developer => const DeveloperSettingsContent(),
  };
}

/// Identity: profile picture, display name, and the usernames others can reach
/// you by.
class ProfileSection extends StatelessWidget {
  const ProfileSection({super.key});

  @override
  Widget build(BuildContext context) {
    return const Column(
      crossAxisAlignment: .start,
      children: [
        _UserAvatar(),
        SizedBox(height: S.s12),
        _DisplayName(),
        SizedBox(height: S.s24),
        _UsernamesSection(),
      ],
    );
  }
}

class _UserAvatar extends StatelessWidget {
  const _UserAvatar();

  @override
  Widget build(BuildContext context) {
    final profile = context.select(
      (UsersCubit cubit) => cubit.state.profile(userId: null),
    );
    return Center(
      child: UserAvatar(
        profile: profile,
        size: S.s192,
        onPressed: () => pickOwnProfilePicture(context.read<UserCubit>()),
      ),
    );
  }
}

class _DisplayName extends StatelessWidget {
  const _DisplayName();

  @override
  Widget build(BuildContext context) {
    String displayName;
    try {
      displayName = context.select(
        (UsersCubit cubit) => cubit.state.displayName(),
      );
    } on ProviderNotFoundException {
      return const SizedBox.shrink();
    }

    final loc = AppLocalizations.of(context);

    return Column(
      crossAxisAlignment: .start,
      children: [
        FieldLabel(loc.userSettingsScreen_displayNameLabel),

        const SizedBox(height: S.s12),

        FieldContainer(
          onTap: () => {
            showDialog(
              context: context,
              builder: (context) =>
                  ChangeDisplayNameDialog(displayName: displayName),
            ),
          },
          child: Row(children: [Text(displayName)]),
        ),

        const SizedBox(height: S.s12),

        FieldLabel(loc.userSettingsScreen_profileDescription),
      ],
    );
  }
}

class _UsernamesSection extends StatelessWidget {
  const _UsernamesSection();

  @override
  Widget build(BuildContext context) {
    List<UiUsername> usernames;
    try {
      usernames = context.select((UserCubit cubit) => cubit.state.usernames);
    } on ProviderNotFoundException {
      return const SizedBox.shrink();
    }

    final loc = AppLocalizations.of(context);

    final palette = SemanticPalette.of(context);

    return Column(
      crossAxisAlignment: .start,
      children: [
        SectionHeader(text: loc.userSettingsScreen_usernamesSection),

        ...usernames.expand(
          (username) => [
            const SizedBox(height: S.s12),
            _UsernameRow(username: username),
          ],
        ),

        if (usernames.isEmpty || usernames.length < 5) ...[
          const SizedBox(height: S.s12),
          FieldContainer(
            onTap: () => showDialog(
              context: context,
              builder: (context) => const AddUsernameDialog(),
            ),
            child: Row(
              children: [
                Text(
                  loc.userSettingsScreen_usernamePlaceholder,
                  style: TextStyle(color: palette.text.quaternary),
                ),
              ],
            ),
          ),

          const SizedBox(height: S.s12),
          FieldLabel(loc.userSettingsScreen_userNamesDescription),
        ],
      ],
    );
  }
}

/// A username with buttons to copy its contact link and to remove it.
class _UsernameRow extends StatelessWidget {
  const _UsernameRow({required this.username});

  final UiUsername username;

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final palette = SemanticPalette.of(context);
    final buttonSize = ButtonSize.current;
    // The remove button matches the height of Copy link, which makes the two
    // read as one row of actions.
    final buttonHeight = ButtonTokens.of(buttonSize).height;

    return FieldContainer(
      height: buttonHeight + 2 * S.s8,
      child: Row(
        children: [
          Expanded(
            child: Text(username.plaintext, maxLines: 1, overflow: .ellipsis),
          ),
          const SizedBox(width: S.s8),
          Button(
            size: buttonSize,
            type: .secondary,
            label: loc.userSettingsScreen_copyUsernameLink,
            onPressed: _copyLink,
          ),
          const SizedBox(width: S.s8),
          ButtonIcon(
            variant: .solid,
            size: buttonHeight,
            fill: palette.fill.secondary,
            icon: .trash,
            iconColor: palette.function.danger,
            onPressed: () => showDialog(
              context: context,
              builder: (context) => RemoveUsernameDialog(username: username),
            ),
          ),
        ],
      ),
    );
  }

  void _copyLink() {
    Clipboard.setData(ClipboardData(text: contactLink(username: username)));
    showSnackBarStandalone(
      (loc) => loc.settingsScreen_copiedToClipboard,
      tone: .success,
    );
  }
}

/// Account: what you can hand out, and what you can give up.
class AccountSection extends StatelessWidget {
  const AccountSection({super.key});

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);

    return Column(
      crossAxisAlignment: .start,
      children: [
        const _InviteCodes(),

        const SizedBox(height: S.s12),
        FieldContainer(
          onTap: () {
            showDialog(
              context: context,
              builder: (context) => const DeleteAccountDialog(),
            );
          },
          child: Row(
            children: [
              Text(
                loc.userSettingsScreen_deleteAccount,
                style: typeScale.body.regular.style(
                  color: SemanticPalette.of(context).function.danger,
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}

class _InviteCodes extends StatelessWidget {
  const _InviteCodes();

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final palette = SemanticPalette.of(context);

    return FieldContainer(
      onTap: () => showInvitationCodes(context),
      child: Row(
        children: [
          AppIcon.users(color: palette.text.secondary, size: S.s24),

          const SizedBox(width: S.s12),

          Expanded(child: Text(loc.userSettingsScreen_inviteCodes)),

          const _InvitationCodesBadge(),
        ],
      ),
    );
  }
}

class _InvitationCodesBadge extends StatelessWidget {
  const _InvitationCodesBadge();

  @override
  Widget build(BuildContext context) {
    final availableInvitationCodes = context.select(
      (InvitationCodesCubit cubit) => cubit.state.codes
          .where(
            (code) => switch (code) {
              UiInvitationCode_Token() => true,
              UiInvitationCode_Code(field0: final code) => !code.copied,
            },
          )
          .length,
    );

    if (availableInvitationCodes == 0) {
      return const SizedBox.shrink();
    }

    final palette = SemanticPalette.of(context);

    return Container(
      width: S.s40,
      height: S.s24,
      decoration: BoxDecoration(
        color: palette.function.success.primary,
        borderRadius: BorderRadius.circular(CornerRadius.full),
      ),
      child: Center(
        child: Text(
          availableInvitationCodes.toString(),
          style: typeScale.body.xs.style(color: palette.function.neutral.white),
        ),
      ),
    );
  }
}

/// Preferences: the switches and pickers that shape day-to-day use.
class PreferencesSection extends StatelessWidget {
  const PreferencesSection({super.key});

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);

    return Column(
      crossAxisAlignment: .start,
      spacing: S.s12,
      children: [
        const _LanguageSettings(),
        FieldLabel(loc.userSettingsScreen_languageSettingsDescription),

        const _ThemeSetting(),
        FieldLabel(loc.userSettingsScreen_themeDescription),

        _SyncedSettingSwitch(
          select: (settings) => settings.readReceipts,
          submit: (cubit, value) => cubit.setReadReceipts(value: value),
          label: loc.userSettingsScreen_readReceipts,
          description: loc.userSettingsScreen_readReceiptsDescription,
        ),

        _SyncedSettingSwitch(
          select: (settings) => settings.generateLinkPreviews,
          submit: (cubit, value) => cubit.setGenerateLinkPreviews(value: value),
          label: loc.userSettingsScreen_generateLinkPreviews,
          description: loc.userSettingsScreen_generateLinkPreviewsDescription,
        ),

        _SyncedSettingSwitch(
          select: (settings) => settings.deleteExpiredContactRequests,
          submit: (cubit, value) =>
              cubit.setDeleteExpiredContactRequests(value: value),
          label: loc.userSettingsScreen_deleteExpiredContactRequests,
          description:
              loc.userSettingsScreen_deleteExpiredContactRequestsDescription,
        ),

        if (DeviceType.isPhone) const _SendOnEnterSetting(),

        if (backgroundConnectionSupported) const _BackgroundConnectionSetting(),

        const _LimitAnimatedImagesLoopsSetting(),
      ],
    );
  }
}

/// A switch for a setting that syncs across the user's devices, with its
/// description below.
class _SyncedSettingSwitch extends HookWidget {
  const _SyncedSettingSwitch({
    required this.select,
    required this.submit,
    required this.label,
    required this.description,
  });

  final bool Function(UserSettings settings) select;
  final Future<void> Function(UserSettingsCubit cubit, bool value) submit;
  final String label;
  final String description;

  @override
  Widget build(BuildContext context) {
    final settingsCubit = context.read<UserSettingsCubit>();
    final setting = context.select(
      (UserSettingsCubit cubit) => select(cubit.state),
    );
    // The subscription above also provides the initial value: useState only
    // reads its argument on the first build.
    final switchValue = useState(setting);
    // Converge the local switch onto the cubit state. This moves the switch
    // for out-of-band changes (a sibling device update or a rollback) and
    // confirms it after a successful submit. The optimistic local flip
    // survives because the cubit state only changes on success.
    useEffect(() {
      switchValue.value = setting;
      return null;
    }, [setting]);

    return Column(
      crossAxisAlignment: .start,
      spacing: S.s12,
      children: [
        SwitchField(
          onSubmit: (value) async {
            try {
              await submit(settingsCubit, value);
            } catch (e) {
              // The submit failed, so the cubit state did not move. Revert the
              // optimistic local flip to match it.
              _log.severe("Failed to set the setting '$label': $e", e);
              // The flush on dispose submits a pending tap during unmount, so
              // this can fail after the notifier is gone. There is no UI left
              // to revert then, and writing to a disposed notifier throws.
              if (context.mounted) {
                switchValue.value = select(settingsCubit.state);
              }
            }
          },
          value: switchValue,
          label: label,
        ),
        FieldLabel(description),
      ],
    );
  }
}

class _LanguageSettings extends StatelessWidget {
  const _LanguageSettings();

  @override
  Widget build(BuildContext context) {
    return LanguagePickerMenu(
      onLocaleSelected: (locale) async {
        context.read<AppLocaleCubit>().setLocale(locale);
        // Before login there is no user to persist the locale to.
        if (context.read<UserSessionCubit>().state.activeUser == null) {
          return;
        }
        await context.read<UserSettingsCubit>().setLocale(
          value: localeToTag(locale),
        );
      },
      childBuilder: (context, option, onTap) {
        final palette = SemanticPalette.of(context);
        return FieldContainer(
          onTap: onTap,
          child: Row(
            children: [
              AppIcon.globe(color: palette.text.secondary, size: S.s24),
              const SizedBox(width: S.s12),
              Expanded(child: Text(option.label)),
            ],
          ),
        );
      },
    );
  }
}

class _ThemeSetting extends StatelessWidget {
  const _ThemeSetting();

  @override
  Widget build(BuildContext context) {
    final themeMode = context.select(
      (UserSettingsCubit cubit) => cubit.state.themeMode,
    );
    final loc = AppLocalizations.of(context);
    final palette = SemanticPalette.of(context);

    return Builder(
      builder: (anchorContext) => FieldContainer(
        onTap: () => _open(anchorContext, themeMode),
        child: Row(
          children: [
            AppIcon.sunMoon(color: palette.text.secondary, size: S.s24),
            const SizedBox(width: S.s12),
            Expanded(child: Text(loc.userSettingsScreen_theme)),
            const SizedBox(width: S.s12),
            Text(
              _label(loc, themeMode),
              style: TextStyle(color: palette.text.secondary),
            ),
            const SizedBox(width: S.s4),
            AppIcon.chevronDown(color: palette.text.secondary, size: S.s16),
          ],
        ),
      ),
    );
  }

  String _label(AppLocalizations loc, AppThemeMode mode) => switch (mode) {
    .system => loc.userSettingsScreen_themeSystem,
    .light => loc.userSettingsScreen_themeLight,
    .dark => loc.userSettingsScreen_themeDark,
  };

  void _open(BuildContext anchorContext, AppThemeMode current) {
    final render = anchorContext.findRenderObject();
    if (render is! RenderBox || !render.hasSize) return;

    final loc = AppLocalizations.of(anchorContext);
    final settingsCubit = anchorContext.read<UserSettingsCubit>();

    unawaited(
      showOverlayMenu(
        context: anchorContext,
        // Both corners are converted, since the interface scale also scales the
        // size of the row.
        anchor: Rect.fromPoints(
          render.localToGlobal(Offset.zero),
          render.localToGlobal(render.size.bottomRight(Offset.zero)),
        ),
        // Opens under the current value at the end of the row.
        corner: .topRight,
        items: [
          for (final mode in AppThemeMode.values)
            MenuItem(
              label: _label(loc, mode),
              selected: mode == current,
              onPressed: () =>
                  unawaited(settingsCubit.setThemeMode(value: mode)),
            ),
        ],
      ),
    );
  }
}

/// Local to the device, Android stores it so that the connection also starts
/// after a reboot.
class _BackgroundConnectionSetting extends HookWidget {
  const _BackgroundConnectionSetting();

  @override
  Widget build(BuildContext context) {
    final enabled = useState(backgroundConnectionEnabled);
    final loc = AppLocalizations.of(context);

    return Column(
      crossAxisAlignment: .start,
      spacing: S.s12,
      children: [
        SwitchField(
          label: loc.userSettingsScreen_backgroundConnection,
          value: enabled,
          onSubmit: setBackgroundConnectionEnabled,
        ),
        FieldLabel(loc.userSettingsScreen_backgroundConnectionDescription),
      ],
    );
  }
}

class _SendOnEnterSetting extends HookWidget {
  const _SendOnEnterSetting();

  @override
  Widget build(BuildContext context) {
    final settingsCubit = context.read<UserSettingsCubit>();
    final sendOnEnter = useState(
      useMemoized(() => settingsCubit.state.sendOnEnter),
    );

    final loc = AppLocalizations.of(context);

    return Column(
      crossAxisAlignment: .start,
      children: [
        SwitchField(
          label: loc.userSettingsScreen_sendWithEnter,
          value: sendOnEnter,
          onSubmit: (value) {
            settingsCubit.setSendOnEnter(value: value);
          },
        ),

        const SizedBox(height: S.s12),

        FieldLabel(loc.userSettingsScreen_sendWithEnterDescription),
      ],
    );
  }
}

class _LimitAnimatedImagesLoopsSetting extends HookWidget {
  const _LimitAnimatedImagesLoopsSetting();

  @override
  Widget build(BuildContext context) {
    final settingsCubit = context.read<UserSettingsCubit>();
    final limitAnimatedImagesLoopsSetting = context.select(
      (UserSettingsCubit cubit) => cubit.state.limitAnimatedImagesLoops,
    );
    final limitAnimatedImagesLoops = useState(limitAnimatedImagesLoopsSetting);
    // Converge onto the cubit state, see `PreferencesSection`.
    useEffect(() {
      limitAnimatedImagesLoops.value = limitAnimatedImagesLoopsSetting;
      return null;
    }, [limitAnimatedImagesLoopsSetting]);

    final loc = AppLocalizations.of(context);

    return Column(
      crossAxisAlignment: .start,
      children: [
        SwitchField(
          label: loc.userSettingsScreen_limitAnimatedImagesLoops,
          value: limitAnimatedImagesLoops,
          onSubmit: (value) async {
            try {
              await settingsCubit.setLimitAnimatedImagesLoops(value: value);
            } catch (e) {
              _log.severe("Failed to set limit animated images loops: $e", e);
              if (context.mounted) {
                limitAnimatedImagesLoops.value =
                    settingsCubit.state.limitAnimatedImagesLoops;
              }
            }
          },
        ),

        const SizedBox(height: S.s12),

        FieldLabel(loc.userSettingsScreen_limitAnimatedImagesLoopsDescription),
      ],
    );
  }
}

/// Help: reaching us, and telling us which build you are on.
class HelpSection extends HookWidget {
  const HelpSection({super.key});

  @override
  Widget build(BuildContext context) {
    final version = appVersion();

    final loc = AppLocalizations.of(context);
    final onVersionTap = useDeveloperUnlock();
    final hasUpdater = useFuture(useMemoized(updaterAvailable)).data ?? false;

    return Column(
      crossAxisAlignment: .start,
      children: [
        FieldContainer(
          onTap: () => showContactUs(context),
          child: Row(
            children: [
              Text(
                loc.helpScreen_contactUs,
                style: typeScale.body.regular.style(),
              ),
            ],
          ),
        ),

        const SizedBox(height: S.s12),
        FieldContainer(
          onTap: () {
            Clipboard.setData(ClipboardData(text: version));
            // The row carries the unlock gesture, whose countdown already says
            // what a run of taps is doing.
            if (onVersionTap()) return;
            showSnackBarStandalone(
              (loc) => loc.settingsScreen_copiedToClipboard,
              tone: .success,
            );
          },
          child: Row(
            children: [
              Text(
                loc.helpScreen_versionInfo,
                style: typeScale.body.regular.style(),
              ),
              const Spacer(),
              Text(version, style: typeScale.body.regular.style()),
            ],
          ),
        ),

        if (hasUpdater) ...[
          const SizedBox(height: S.s12),
          FieldContainer(
            onTap: checkForUpdates,
            child: Row(
              children: [
                Text(
                  loc.helpScreen_checkForUpdates,
                  style: typeScale.body.regular.style(),
                ),
              ],
            ),
          ),
        ],

        const SizedBox(height: S.s12),
        FieldContainer(
          onTap: () => showLicenses(context),
          child: Row(
            children: [
              Text(
                loc.helpScreen_licenses,
                style: typeScale.body.regular.style(),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
