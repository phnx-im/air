// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async' show unawaited;

import 'package:air/core/core.dart';
import 'package:air/ds/components/menu/menu.dart';
import 'package:air/ds/components/transfer_badge/transfer_badge.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/popup_menu/popup_menu.dart';
import 'package:air/features/attachments/attachment_transfer.dart';
import 'package:air/features/chat/chat_details_cubit.dart';
import 'package:air/features/message_list/delete_for_me_dialog.dart';
import 'package:air/features/message_list/mobile_message_actions.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:logging/logging.dart';

import 'package:air/l10n/l10n.dart';

final _log = Logger('HeldMessageMenu');

const double _iconSize = 16;

/// The held state of an own message, for the widgets in its row.
///
/// A message is held once its send failed, e.g. because an attachment could
/// not be uploaded. While it is still sending, [isHeld] is false.
class HeldMessageScope extends InheritedWidget {
  const HeldMessageScope({
    super.key,
    required this.isUnsent,
    required this.isHeld,
    required this.actions,
    required this.openMenu,
    required super.child,
  });

  /// Whether the message is an own one that is sending or held.
  final bool isUnsent;

  /// Whether the send failed.
  final bool isHeld;

  /// The held menu: retry, send without the failed attachments, delete.
  final List<MessageAction> actions;

  /// Opens the held menu below [anchor], in global coordinates.
  final void Function(Rect anchor) openMenu;

  /// Whether the row [context] is in holds a failed message.
  ///
  /// A retry clears it, so a status stream keyed on it follows the restarted
  /// uploads.
  static bool isHeldOf(BuildContext context) =>
      maybeOf(context)?.isHeld ?? false;

  /// The scope of the row [context] is in, or null outside of a message row.
  static HeldMessageScope? maybeOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<HeldMessageScope>();

  @override
  bool updateShouldNotify(HeldMessageScope oldWidget) =>
      isUnsent != oldWidget.isUnsent ||
      isHeld != oldWidget.isHeld ||
      actions.length != oldWidget.actions.length;
}

/// Puts a [HeldMessageScope] around [child].
///
/// The scope is there for every message, so a message that gets sent keeps
/// its row. Only an unsent own message has [isUnsent] set.
///
/// Follows the attachment statuses of a held message only, to tell which of
/// them failed.
class HeldMessageHost extends HookWidget {
  const HeldMessageHost({
    super.key,
    required this.messageId,
    required this.attachments,
    required this.caption,
    required this.isUnsent,
    required this.isHeld,
    required this.child,
  });

  final MessageId messageId;
  final List<UiAttachment> attachments;

  /// The text of the message, the caption of the attachments.
  final String? caption;

  final bool isUnsent;
  final bool isHeld;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final statuses = useAttachmentStatuses(isHeld ? attachments : const []);

    final actions = isHeld
        ? heldMessageActions(
            context,
            messageId: messageId,
            attachments: attachments,
            statuses: statuses,
            caption: caption,
          )
        : const <MessageAction>[];

    void openMenu(Rect anchor) {
      if (actions.isEmpty) return;
      unawaited(
        showOverlayMenu(
          context: context,
          anchor: anchor,
          corner: MenuCorner.topRight,
          items: [
            for (final action in actions) ...[
              if (action.insertSeparatorBefore) const MenuItem.separator(),
              MenuItem(
                label: action.label,
                leading: action.leading,
                onPressed: action.onSelected,
                destructive: action.isDestructive,
              ),
            ],
          ],
        ),
      );
    }

    return HeldMessageScope(
      isUnsent: isUnsent,
      isHeld: isHeld,
      actions: actions,
      openMenu: openMenu,
      child: child,
    );
  }
}

/// The actions of a held message.
///
/// Sending without the failed attachments is offered only while something
/// would be left to send: an attachment that did not fail, or a caption.
List<MessageAction> heldMessageActions(
  BuildContext context, {
  required MessageId messageId,
  required List<UiAttachment> attachments,
  required Map<AttachmentId, UiAttachmentStatus> statuses,
  required String? caption,
}) {
  final loc = AppLocalizations.of(context);
  final palette = SemanticPalette.of(context);
  final cubit = context.read<ChatDetailsCubit>();

  final failed = [
    for (final a in attachments)
      if (_isFailed(statuses[a.attachmentId])) a,
  ];
  final hasCaption = caption != null && caption.trim().isNotEmpty;
  final somethingLeft = failed.length < attachments.length || hasCaption;
  final canSendWithout =
      attachments.isNotEmpty && failed.isNotEmpty && somethingLeft;

  Future<void> run(Future<void> Function() call) async {
    try {
      await call();
    } catch (e, st) {
      _log.severe('Failed to resend held message', e, st);
      showSnackBarStandalone(
        (loc) => loc.composer_error_sendMessage,
        tone: .danger,
      );
    }
  }

  return [
    MessageAction(
      label: loc.messageContextMenu_retrySending,
      leading: const AppIcon.refreshCw(size: _iconSize),
      onSelected: () => unawaited(run(() => cubit.retryMessage(messageId))),
    ),
    if (canSendWithout)
      MessageAction(
        label: loc.messageContextMenu_sendWithoutFailedAttachments,
        leading: const AppIcon.arrowUp(size: _iconSize),
        onSelected: () =>
            unawaited(run(() => cubit.sendWithoutFailedAttachments(messageId))),
      ),
    MessageAction(
      label: loc.messageContextMenu_delete,
      leading: AppIcon.trash(size: _iconSize, color: palette.function.danger),
      isDestructive: true,
      insertSeparatorBefore: true,
      onSelected: () =>
          showDeleteForMeDialog(context: context, messageId: messageId),
    ),
  ];
}

bool _isFailed(UiAttachmentStatus? status) =>
    status is UiAttachmentStatus_Pending || status is UiAttachmentStatus_Failed;

/// The badge to show for [transfer] of an attachment in the current row.
///
/// Inside a message that is still sending, a failed upload reads as work in
/// progress, since the failure only counts once the message is held.
TransferStatus? heldAwareTransfer(
  BuildContext context,
  TransferStatus? transfer,
) {
  if (transfer == null || transfer.phase != TransferPhase.uploadFailed) {
    return transfer;
  }
  final scope = HeldMessageScope.maybeOf(context);
  if (scope == null || !scope.isUnsent || scope.isHeld) return transfer;
  return const TransferStatus(TransferPhase.processing);
}
