// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:air/core/core.dart';
import 'package:air/ds/components/button/button.dart';
import 'package:air/ds/components/dropdown/dropdown.dart';
import 'package:air/ds/components/menu/menu.dart';
import 'package:air/ds/components/panel/panel_surface.dart';
import 'package:air/ds/components/state_layer/state_layer.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/adaptive_modal/adaptive_modal.dart';
import 'package:air/ds/patterns/modal/modal.dart';
import 'package:air/ds/patterns/modal/modal_route.dart';
import 'package:air/ds/patterns/modal/modal_tokens.dart';
import 'package:air/ds/patterns/popup_menu/popup_menu.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/you/add_username_dialog.dart';
import 'package:air/l10n/app_localizations.dart';
import 'package:air/l10n/language_options.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:flutter/services.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:logging/logging.dart';
import 'package:material_ui/material_ui.dart';
import 'package:share_plus/share_plus.dart';

final _log = Logger('InviteSheet');

/// Opens the sheet that prepares a message inviting someone to Air.
Future<void> showInviteSheet(BuildContext context) {
  if (ModalShellTokens.isFullBleed(context)) {
    return showAdaptiveModal<void>(
      context: context,
      contentPadding: EdgeInsets.zero,
      builder: (_) => const InviteSheet(),
    );
  }
  return showAppModal<void>(
    context: context,
    builder: (_) => const InviteModal(),
  );
}

/// The invite on a phone: a sheet with its own header.
class InviteSheet extends StatelessWidget {
  const InviteSheet({super.key});

  @override
  Widget build(BuildContext context) {
    final surface = SemanticPalette.of(context).backgroundElevated.primary;
    return PanelSurface(
      color: surface,
      child: Column(
        mainAxisSize: .min,
        crossAxisAlignment: .stretch,
        children: [
          DialogHeader(
            tokens: DialogHeaderTokens.of(context),
            title: AppLocalizations.of(context).inviteSheet_title,
            onTrailing: () => Navigator.of(context).pop(),
            fill: surface,
          ),
          const Padding(
            padding: EdgeInsets.fromLTRB(S.s16, S.s16, S.s16, S.s24),
            child: InviteView(),
          ),
        ],
      ),
    );
  }
}

/// The invite on a larger screen: a modal card.
class InviteModal extends StatelessWidget {
  const InviteModal({super.key});

  @override
  Widget build(BuildContext context) {
    return ModalScaffold(
      title: AppLocalizations.of(context).inviteSheet_title,
      onDismiss: () => Navigator.of(context).pop(),
      child: const ModalBody(top: S.s16, child: InviteView()),
    );
  }
}

/// The message that invites someone to Air, with the choices that shape it and
/// the ways to hand it over.
///
/// The message is built from one of the user's usernames, in a language the
/// user picks. Without a username there is no link to share, and the view
/// offers to add one instead.
class InviteView extends HookWidget {
  const InviteView({super.key});

  @override
  Widget build(BuildContext context) {
    final usernames = context.select(
      (UserCubit cubit) => cubit.state.usernames,
    );
    // Null, or a username removed since, falls back to the first username.
    final pickedUsername = useState<UiUsername?>(null);
    // Null is the app's language.
    final pickedLocale = useState<Locale?>(null);

    if (usernames.isEmpty) return const _NoUsername();

    final username = usernames.contains(pickedUsername.value)
        ? pickedUsername.value!
        : usernames.first;
    final locale =
        pickedLocale.value ??
        resolveSupportedLocale(Localizations.localeOf(context));
    final languages = buildLanguageOptions();
    final language = languages.firstWhere(
      (option) => option.locale == locale,
      orElse: () => languages.first,
    );
    final link = contactLink(username: username);
    final message = lookupAppLocalizations(locale).inviteSheet_message(link);

    final loc = AppLocalizations.of(context);

    return Column(
      mainAxisSize: .min,
      crossAxisAlignment: .stretch,
      children: [
        _Option(
          label: loc.inviteSheet_username,
          value: username.plaintext,
          items: [
            for (final option in usernames)
              MenuItem(
                label: option.plaintext,
                selected: option == username,
                onPressed: () => pickedUsername.value = option,
              ),
          ],
        ),
        const SizedBox(height: S.s12),
        _Message(message: message, link: link),
        const SizedBox(height: S.s12),
        _Option(
          label: loc.inviteSheet_language,
          value: language.label,
          items: [
            for (final option in languages)
              MenuItem(
                label: option.label,
                selected: option.locale == language.locale,
                onPressed: () => pickedLocale.value = option.locale,
              ),
          ],
        ),
        // A computer has no share sheet worth handing the message to, which
        // leaves copying as the only way out there.
        if (DeviceType.isPhone) ...[
          const SizedBox(height: S.s16),
          Builder(
            builder: (buttonContext) => Button(
              size: ButtonSize.current,
              type: .primary,
              label: loc.inviteSheet_share,
              onPressed: () => _share(buttonContext, message),
            ),
          ),
        ],
      ],
    );
  }

  /// [buttonContext] is the Share button's own. An iPad anchors its share
  /// popover to that rect.
  void _share(BuildContext buttonContext, String message) {
    final render = buttonContext.findRenderObject();
    final origin = render is RenderBox && render.hasSize
        ? render.localToGlobal(Offset.zero) & render.size
        : null;
    unawaited(
      SharePlus.instance
          .share(ShareParams(text: message, sharePositionOrigin: origin))
          .then(
            (_) {},
            onError: (Object error, StackTrace stackTrace) =>
                _log.severe('Failed to share the invite', error, stackTrace),
          ),
    );
  }
}

/// A choice that shapes the message: its label, then a dropdown that opens
/// [items].
///
/// The dropdown moves to its own line when it does not fit after the label.
/// Some languages word the label as a long phrase leading into the dropdown.
class _Option extends StatelessWidget {
  const _Option({
    required this.label,
    required this.value,
    required this.items,
  });

  final String label;
  final String value;
  final List<MenuItem> items;

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: S.s8),
      child: Wrap(
        spacing: S.s8,
        runSpacing: S.s8,
        crossAxisAlignment: .center,
        children: [
          Text(
            label,
            style: typeScale.body.regular.style(color: palette.text.secondary),
          ),
          Builder(
            builder: (anchor) =>
                Dropdown(value: value, onTap: () => _openMenu(anchor)),
          ),
        ],
      ),
    );
  }

  /// [anchor] is the dropdown's own context, which hangs the menu off the box
  /// rather than off the row around it.
  void _openMenu(BuildContext anchor) {
    final render = anchor.findRenderObject();
    if (render is! RenderBox || !render.hasSize) return;
    unawaited(
      showOverlayMenu(
        context: anchor,
        anchor: render.localToGlobal(Offset.zero) & render.size,
        items: items,
      ),
    );
  }
}

/// The message exactly as it gets shared, with tap-to-copy inside it like the
/// safety code's. Copying leaves the sheet open, as the user may still want to
/// share the message.
class _Message extends StatelessWidget {
  const _Message({required this.message, required this.link});

  final String message;

  /// The link inside [message], styled apart from the prose around it.
  final String link;

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final palette = SemanticPalette.of(context);
    final fill = palette.backgroundBase.secondary;
    final style = typeScale.body.regular.style(color: palette.text.primary);
    final start = message.indexOf(link);

    return StateLayer(
      borderRadius: CornerRadius.px12,
      surface: fill,
      onTap: () => _copy(message),
      background: DecoratedBox(
        decoration: BoxDecoration(
          color: fill,
          borderRadius: BorderRadius.circular(CornerRadius.px12),
        ),
      ),
      child: Padding(
        padding: const EdgeInsets.all(S.s16),
        child: Column(
          crossAxisAlignment: .stretch,
          children: [
            Text.rich(
              start < 0
                  ? TextSpan(text: message)
                  : TextSpan(
                      children: [
                        TextSpan(text: message.substring(0, start)),
                        TextSpan(
                          text: link,
                          style: TextStyle(color: palette.function.link),
                        ),
                        TextSpan(text: message.substring(start + link.length)),
                      ],
                    ),
              style: style,
            ),
            const SizedBox(height: S.s16),
            Row(
              mainAxisAlignment: .center,
              children: [
                AppIcon.copy(color: palette.text.tertiary, size: 16),
                const SizedBox(width: S.s8),
                Text(
                  DeviceType.isDesktop
                      ? loc.inviteSheet_copyHint_desktop
                      : loc.inviteSheet_copyHint,
                  style: typeScale.body.s.style(color: palette.text.tertiary),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  void _copy(String message) {
    Clipboard.setData(ClipboardData(text: message));
    showSnackBarStandalone(
      (loc) => loc.inviteSheet_copiedToClipboard,
      tone: .success,
    );
  }
}

/// Stands in for the message while the user has no username to link to.
class _NoUsername extends StatelessWidget {
  const _NoUsername();

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final palette = SemanticPalette.of(context);
    return Column(
      mainAxisSize: .min,
      crossAxisAlignment: .stretch,
      children: [
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: S.s8),
          child: Text(
            loc.inviteSheet_noUsername,
            style: typeScale.body.regular.style(color: palette.text.secondary),
          ),
        ),
        const SizedBox(height: S.s16),
        // The sheet stays open and fills in once the username is added.
        Button(
          size: ButtonSize.current,
          type: .primary,
          label: loc.inviteSheet_addUsername,
          onPressed: () => showDialog(
            context: context,
            builder: (context) => const AddUsernameDialog(),
          ),
        ),
      ],
    );
  }
}
