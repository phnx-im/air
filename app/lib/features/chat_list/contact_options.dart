// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:air/core/core.dart';
import 'package:air/ds/components/button/button.dart';
import 'package:air/ds/components/list_group/list_group.dart';
import 'package:air/ds/components/list_group/list_group_tokens.dart';
import 'package:air/ds/components/list_row/list_row.dart';
import 'package:air/ds/components/list_row/list_row_tokens.dart';
import 'package:air/ds/components/menu/menu.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/dialog/dialog_tokens.dart';
import 'package:air/ds/patterns/popup_menu/popup_menu.dart';
import 'package:air/ds/patterns/qr_code_card/qr_code_card.dart';
import 'package:air/ds/patterns/qr_code_card/qr_code_card_tokens.dart';
import 'package:air/ds/patterns/qr_share_image/qr_share_image.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/you/add_username_dialog.dart';
import 'package:air/l10n/app_localizations.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:flutter/services.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:logging/logging.dart';
import 'package:material_ui/material_ui.dart';
import 'package:share_plus/share_plus.dart';

final _log = Logger('ContactOptions');

/// The ways to add a contact, then the user's own QR code and the action that
/// hands it over.
///
/// The code holds the contact link of one of the user's usernames, the first
/// one until the user picks another. Without a username there is no code, and
/// the action adds a username instead.
class ContactOptionsView extends HookWidget {
  const ContactOptionsView({
    super.key,
    required this.onAddByUsername,
    required this.onScanQrCode,
  });

  final VoidCallback onAddByUsername;

  /// Opens the scanner, or null to leave the row out where there is no camera
  /// to scan with.
  final VoidCallback? onScanQrCode;

  @override
  Widget build(BuildContext context) {
    final usernames = context.select(
      (UserCubit cubit) => cubit.state.usernames,
    );
    // Null, or a username removed since, falls back to the first username.
    final picked = useState<UiUsername?>(null);
    final username = usernames.contains(picked.value)
        ? picked.value
        : usernames.firstOrNull;

    return Column(
      mainAxisSize: .min,
      crossAxisAlignment: .stretch,
      children: [
        _OptionRows(
          onAddByUsername: onAddByUsername,
          onScanQrCode: onScanQrCode,
        ),
        const SizedBox(height: S.s24),
        if (username == null)
          const _NoUsername()
        else
          _OwnQrCode(
            username: username,
            usernames: usernames,
            onPick: (option) => picked.value = option,
          ),
      ],
    );
  }
}

class _OptionRows extends StatelessWidget {
  const _OptionRows({
    required this.onAddByUsername,
    required this.onScanQrCode,
  });

  final VoidCallback onAddByUsername;
  final VoidCallback? onScanQrCode;

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final onScanQrCode = this.onScanQrCode;
    return ListGroup(
      tokens: ListGroupTokens.current,
      color: ListGroup.noFill,
      radius: CornerRadius.px12,
      children: [
        _OptionRow(
          icon: AppIconType.atSign,
          label: loc.newConnectionDialog_addByUsername,
          onTap: onAddByUsername,
        ),
        if (onScanQrCode != null) ...[
          // A hairline gap separates the rows of a group without fill.
          const SizedBox(height: StrokeWidth.px1),
          _OptionRow(
            icon: AppIconType.qrCode,
            label: loc.newConnectionDialog_scanQrCode,
            onTap: onScanQrCode,
          ),
        ],
      ],
    );
  }
}

class _OptionRow extends StatelessWidget {
  const _OptionRow({this.icon, required this.label, required this.onTap});

  final AppIconType? icon;
  final String label;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);
    final icon = this.icon;
    return ListRow(
      tokens: ListRowTokens.current,
      fill: palette.backgroundBase.secondary,
      radius: CornerRadius.px0,
      separator: false,
      label: label,
      // Most languages need more room than English to say "Add by username".
      labelMaxLines: 2,
      leading: icon == null
          ? null
          : AppIcon(type: icon, size: 20, color: palette.text.secondary),
      trailing: AppIcon.chevronRight(size: 16, color: palette.text.tertiary),
      onTap: onTap,
    );
  }
}

/// The user's QR code for [username], and the action that hands it over.
class _OwnQrCode extends HookWidget {
  const _OwnQrCode({
    required this.username,
    required this.usernames,
    required this.onPick,
  });

  final UiUsername username;
  final List<UiUsername> usernames;
  final ValueChanged<UiUsername> onPick;

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final (link, modules) = useMemoized(() {
      final link = contactLink(username: username);
      return (link, encodeQrCode(text: link));
    }, [username]);
    final isDesktop = DeviceType.isDesktop;
    void copyLink() => unawaited(_copyLink(link));

    return Column(
      mainAxisSize: .min,
      crossAxisAlignment: .stretch,
      children: [
        QrCodeCard(
          tokens: QrCodeCardTokens.current,
          modules: modules,
          label: username.plaintext,
          onLabelTap: _openMenu,
          linkPrefix: link.substring(
            0,
            link.length - username.plaintext.length,
          ),
          // On a computer the button under the card copies the link.
          copyLabel: isDesktop ? null : loc.newConnectionDialog_copyLink,
          onCopy: isDesktop ? null : copyLink,
          help: loc.newConnectionDialog_qrCodeHelp,
        ),
        SizedBox(height: DialogTokens.current.bodyActionsGap),
        // A computer has no share sheet worth handing the image to.
        if (isDesktop)
          Button(
            size: ButtonSize.current,
            labelToken: typeScale.body.s,
            label: loc.newConnectionDialog_copyLinkButton,
            onPressed: copyLink,
          )
        else
          Builder(
            builder: (buttonContext) => Button(
              size: ButtonSize.current,
              label: loc.newConnectionDialog_share,
              onPressed: () => unawaited(_share(buttonContext, modules)),
            ),
          ),
      ],
    );
  }

  /// [anchor] is the dropdown's own context, which hangs the menu off the box
  /// rather than off the line around it.
  void _openMenu(BuildContext anchor) {
    final render = anchor.findRenderObject();
    if (render is! RenderBox || !render.hasSize) return;
    unawaited(
      showOverlayMenu(
        context: anchor,
        anchor: render.localToGlobal(Offset.zero) & render.size,
        items: [
          for (final option in usernames)
            MenuItem(
              label: option.plaintext,
              selected: option == username,
              onPressed: () => onPick(option),
            ),
        ],
      ),
    );
  }

  /// Copying leaves the dialog open, as the invite sheet does.
  Future<void> _copyLink(String link) async {
    try {
      await Clipboard.setData(ClipboardData(text: link));
    } on Object catch (error, stackTrace) {
      _log.severe('Failed to copy the contact link', error, stackTrace);
      return;
    }
    showSnackBarStandalone(
      (loc) => loc.newConnectionDialog_linkCopied,
      tone: .success,
    );
  }

  /// [buttonContext] is the Share button's own. An iPad anchors its share
  /// popover to that rect.
  Future<void> _share(BuildContext buttonContext, QrCodeModules modules) async {
    final render = buttonContext.findRenderObject();
    final origin = render is RenderBox && render.hasSize
        ? render.localToGlobal(Offset.zero) & render.size
        : null;
    try {
      final image = await renderQrShareImage(
        buttonContext,
        modules: modules,
        label: username.plaintext,
        caption: AppLocalizations.of(buttonContext)
            .newConnectionDialog_shareImageCaption,
      );
      await SharePlus.instance.share(
        ShareParams(
          files: [XFile.fromData(image, mimeType: 'image/png')],
          fileNameOverrides: ['air-${username.plaintext}.png'],
          sharePositionOrigin: origin,
        ),
      );
    } on Object catch (error, stackTrace) {
      _log.severe('Failed to share the QR code', error, stackTrace);
    }
  }
}

/// Stands in for the QR code while the user has no username to link to.
class _NoUsername extends StatelessWidget {
  const _NoUsername();

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    return Column(
      mainAxisSize: .min,
      crossAxisAlignment: .stretch,
      children: [
        QrCodeCardPlaceholder(text: loc.newConnectionDialog_noUsername),
        SizedBox(height: DialogTokens.current.bodyActionsGap),
        // The dialog stays open and shows the code once the username is
        // added.
        Button(
          size: ButtonSize.current,
          label: loc.newConnectionDialog_addUsername,
          onPressed: () => showDialog<void>(
            context: context,
            builder: (context) => const AddUsernameDialog(),
          ),
        ),
      ],
    );
  }
}
