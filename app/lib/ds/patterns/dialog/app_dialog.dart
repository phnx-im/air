// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/dialog/dialog_tokens.dart';
import 'package:material_ui/material_ui.dart';

/// The centered dialog card, hosted on a [Dialog] route.
///
/// Material's [Dialog] is the host rather than the look: it lifts the card
/// clear of the keyboard, which matters for the dialogs that carry a field.
/// Every visible dimension comes from [DialogTokens].
class AppDialog extends StatelessWidget {
  const AppDialog({
    super.key,
    this.backgroundColor,
    this.maxWidth,
    this.header,
    required this.child,
  });

  final Widget child;
  final Color? backgroundColor;

  /// Widens the card past [DialogTokens.maxWidth] for content that needs it.
  final double? maxWidth;

  /// A row across the top edge of the card, such as a `DialogHeader` for a
  /// dialog with steps.
  ///
  /// [child] then keeps the side and bottom insets only, and scrolls below the
  /// header when the card is taller than the room left, as on a short phone
  /// with the keyboard up.
  final Widget? header;

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);
    final header = this.header;

    return Dialog(
      backgroundColor: backgroundColor ?? palette.backgroundElevated.primary,
      insetPadding: DialogTokens.margin,
      constraints: BoxConstraints(
        minWidth: DialogTokens.minWidth,
        maxWidth: maxWidth ?? DialogTokens.maxWidth,
      ),
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(DialogTokens.radius),
      ),
      // The header paints a square fill that would cover the rounded corners.
      clipBehavior: header == null ? .none : .antiAlias,
      child: header == null
          ? Padding(padding: DialogTokens.contentPadding, child: child)
          : _WithHeader(header: header, child: child),
    );
  }
}

class _WithHeader extends StatelessWidget {
  const _WithHeader({required this.header, required this.child});

  final Widget header;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    const padding = DialogTokens.contentPadding;
    return Padding(
      padding: EdgeInsets.only(bottom: padding.bottom),
      child: Column(
        mainAxisSize: .min,
        crossAxisAlignment: .stretch,
        children: [
          header,
          SizedBox(height: DialogTokens.current.headerBodyGap),
          Flexible(
            child: SingleChildScrollView(
              padding: EdgeInsets.only(
                left: padding.left,
                right: padding.right,
              ),
              child: child,
            ),
          ),
        ],
      ),
    );
  }
}
