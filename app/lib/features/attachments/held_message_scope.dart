// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/core/core.dart';
import 'package:air/ds/components/transfer_badge/transfer_badge.dart';
import 'package:flutter/widgets.dart';

/// The held state of an own message, for the widgets in its row.
///
/// A message is held once its send failed, e.g. because an attachment could
/// not be uploaded. While it is still sending, [isHeld] is false.
class HeldMessageScope extends InheritedWidget {
  const HeldMessageScope({
    super.key,
    required this.messageId,
    required this.isUnsent,
    required this.isHeld,
    required this.canSendWithout,
    required this.openMenu,
    required super.child,
  });

  final MessageId messageId;

  /// Whether the message is an own one that is sending or held.
  final bool isUnsent;

  /// Whether the send failed.
  final bool isHeld;

  /// Whether the held menu offers to send without the failed attachments.
  final bool canSendWithout;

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
      messageId != oldWidget.messageId ||
      isUnsent != oldWidget.isUnsent ||
      isHeld != oldWidget.isHeld ||
      canSendWithout != oldWidget.canSendWithout;
}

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
