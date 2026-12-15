// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/components/delivery_status/delivery_status.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/message_meta/message_meta_tokens.dart';
import 'package:flutter/widgets.dart';

export 'package:air/ds/components/delivery_status/delivery_status.dart'
    show MessageDeliveryStatus;

/// The stamp under a message bubble: when it was sent, whether it was edited,
/// and -- on an own message -- how far it got.
///
/// Every part is optional and the ones that are present are separated by dots,
/// so the stamp reads as one line whichever of them the host passes.
///
/// A pure view. The timestamp arrives formatted and localized, and so does
/// every label, so this pattern only decides the arrangement and the type.
class MessageMeta extends StatelessWidget {
  const MessageMeta({
    super.key,
    this.timestamp,
    this.alignEnd = false,
    this.status,
    this.statusLabel,
    this.editedLabel,
    this.contentOffset,
    this.actionLabel,
    this.onAction,
  });

  /// Formatted, localized time of the message, or null where the stamp reports
  /// only what the message has to say for itself.
  final String? timestamp;

  /// Hug the bubble's trailing edge rather than its leading one. The inset
  /// that lines the stamp up with the bubble's text follows the hugged side.
  final bool alignEnd;

  /// Delivery state, or null to leave the stamp at the timestamp. Null covers
  /// both an incoming message, which has no delivery state to report, and one
  /// whose state is withheld.
  final MessageDeliveryStatus? status;

  /// Label beside the delivery glyph, naming the state the glyph draws. Null
  /// leaves the glyph to speak on its own.
  final String? statusLabel;

  /// Marks the message as edited, drawn beside a pencil. Null leaves the
  /// marker off.
  final String? editedLabel;

  /// Label of an action closing the line, drawn as a link. Null leaves the
  /// action off, and so does a null [onAction].
  final String? actionLabel;

  /// Called with the label's bounds in global coordinates when the action is
  /// tapped.
  final ValueChanged<Rect>? onAction;

  /// Inset on the bubble's side. Defaults to
  /// [MessageMetaTokens.contentOffset].
  final double? contentOffset;

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);
    final labelStyle = typeScale.body.mini.style(
      color: palette.text.tertiary,
      tight: true,
    );
    final offset = contentOffset ?? MessageMetaTokens.contentOffset;
    final time = timestamp;
    final delivery = status;
    final edited = editedLabel;
    final action = actionLabel;
    final onAction = this.onAction;

    // The delivery state closes the line, so the reader finds how far a send
    // got in the same place whether or not the message was edited.
    final parts = <Widget>[
      if (time != null) Text(time, style: labelStyle),
      if (edited != null)
        _EditedStamp(
          label: edited,
          labelStyle: labelStyle,
          ink: palette.text.tertiary,
        ),
      if (delivery != null)
        _DeliveryStamp(
          status: delivery,
          label: statusLabel,
          labelStyle: labelStyle,
        ),
      if (action != null && onAction != null)
        _ActionStamp(
          label: action,
          labelStyle: labelStyle.copyWith(color: palette.function.link),
          onTap: onAction,
        ),
    ];
    if (parts.isEmpty) return const SizedBox.shrink();

    return SelectionContainer.disabled(
      child: Padding(
        padding: EdgeInsets.fromLTRB(
          alignEnd ? S.s0 : offset,
          MessageMetaTokens.bubbleGap,
          alignEnd ? offset : S.s0,
          MessageMetaTokens.bottomPadding,
        ),
        // The stamp is one line by definition, so a column too narrow to hold
        // it scales it down rather than wrapping or clipping it.
        child: FittedBox(
          fit: .scaleDown,
          alignment: alignEnd ? Alignment.centerRight : Alignment.centerLeft,
          child: SizedBox(
            height: MessageMetaTokens.lineHeightOf(context),
            child: Row(
              mainAxisSize: .min,
              children: [
                for (final (index, part) in parts.indexed) ...[
                  if (index > 0) const _Dot(),
                  part,
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Separates the parts of the stamp, so timestamp, status, and edited marker
/// read as one line rather than three loose labels.
class _Dot extends StatelessWidget {
  const _Dot();

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: MessageMetaTokens.dotGap),
      child: Container(
        width: MessageMetaTokens.dotSize,
        height: MessageMetaTokens.dotSize,
        decoration: BoxDecoration(
          color: SemanticPalette.of(context).text.quaternary,
          shape: .circle,
        ),
      ),
    );
  }
}

/// The pencil and the edited marker beside it, set like the delivery stamp so
/// the two read as the same kind of report.
///
/// Takes the stamp's own ink rather than one of its own. The ink is an alpha
/// off the text color, so it settles against whatever the row sits on, and a
/// fixed shade beside it would carry a different weight in either theme.
class _EditedStamp extends StatelessWidget {
  const _EditedStamp({
    required this.label,
    required this.labelStyle,
    required this.ink,
  });

  final String label;
  final TextStyle labelStyle;
  final Color ink;

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: .min,
      children: [
        AppIcon.pencil(size: MessageMetaTokens.iconSize, color: ink),
        const SizedBox(width: MessageMetaTokens.gap),
        Text(label, style: labelStyle),
      ],
    );
  }
}

/// The action link closing the stamp, underlined while the pointer is on it.
class _ActionStamp extends StatefulWidget {
  const _ActionStamp({
    required this.label,
    required this.labelStyle,
    required this.onTap,
  });

  final String label;
  final TextStyle labelStyle;
  final ValueChanged<Rect> onTap;

  @override
  State<_ActionStamp> createState() => _ActionStampState();
}

class _ActionStampState extends State<_ActionStamp> {
  bool _hovered = false;

  void _tap() {
    final box = context.findRenderObject();
    if (box is! RenderBox || !box.hasSize) return;
    widget.onTap(box.localToGlobal(Offset.zero) & box.size);
  }

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      cursor: SystemMouseCursors.click,
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: _tap,
        child: Text(
          widget.label,
          style: widget.labelStyle.copyWith(
            decoration: _hovered ? TextDecoration.underline : null,
            decorationColor: widget.labelStyle.color,
          ),
        ),
      ),
    );
  }
}

/// The delivery glyph and its label. The label arrives with the glyph, so a
/// send that lands right away leaves the stamp at the glyph alone.
class _DeliveryStamp extends StatelessWidget {
  const _DeliveryStamp({
    required this.status,
    required this.label,
    required this.labelStyle,
  });

  final MessageDeliveryStatus status;
  final String? label;
  final TextStyle labelStyle;

  @override
  Widget build(BuildContext context) {
    final label = this.label;

    return DeliveryStatus(
      status: status,
      size: MessageMetaTokens.iconSize,
      builder: (context, glyph, ink) => Row(
        mainAxisSize: .min,
        children: [
          glyph,
          if (label != null) ...[
            const SizedBox(width: MessageMetaTokens.gap),
            Text(label, style: labelStyle.copyWith(color: ink)),
          ],
        ],
      ),
    );
  }
}
