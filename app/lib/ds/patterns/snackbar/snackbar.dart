// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/components/state_layer/state_layer.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/snackbar/snackbar_tokens.dart';
import 'package:flutter/widgets.dart';

/// Compact pill carrying the brief "it happened" feedback for an action that
/// needs no follow-up, such as a copy or a save.
///
/// Text first: the label is the message. An optional second line, [detail],
/// says what clicking it does, and [onTap] makes that line the click target.
/// It is the only part of the pill with a hover state. [onDismiss] adds an ×
/// in the top-right corner that closes the pill by hand. A leading glyph stays
/// reserved for an undo-style prompt. Placement, entry motion, and
/// auto-dismiss belong to whatever presents the pill.
class Snackbar extends StatelessWidget {
  const Snackbar({
    super.key,
    required this.label,
    this.tone = SnackbarTone.success,
    this.detail,
    this.onTap,
    this.onDismiss,
    this.dismissLabel,
  });

  final String label;
  final SnackbarTone tone;

  /// Optional second line below [label], typically what [onTap] does.
  final String? detail;

  /// Makes the [detail] line tappable.
  final VoidCallback? onTap;

  /// Adds a trailing × that closes the pill.
  final VoidCallback? onDismiss;

  /// The ×'s screen-reader label.
  final String? dismissLabel;

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);

    final fill = switch (tone) {
      SnackbarTone.success => palette.function.success.primary,
      SnackbarTone.danger => palette.function.danger,
    };
    // Both fills are saturated in either brightness, so the text takes the
    // mode-invariant white rather than a toggling one.
    final textColor = palette.function.neutral.white;
    final labelStyle = typeScale.body.s.style(color: textColor, tight: true);

    final detail = this.detail;
    final onTap = this.onTap;
    final onDismiss = this.onDismiss;

    final labelText = Text(
      label,
      softWrap: true,
      maxLines: SnackbarTokens.maxLines,
      overflow: .ellipsis,
      style: labelStyle,
    );
    final Widget text = detail == null
        ? labelText
        : Column(
            mainAxisSize: .min,
            crossAxisAlignment: .start,
            children: [
              labelText,
              const SizedBox(height: SnackbarTokens.detailGap),
              _DetailLine(
                text: detail,
                style: typeScale.body.xs.style(color: textColor, tight: true),
                onTap: onTap,
              ),
            ],
          );

    // The × sits in the top-right corner and the text keeps clear of it.
    final content = Padding(
      padding: onDismiss == null
          ? SnackbarTokens.padding
          : SnackbarTokens.padding.copyWith(
              right:
                  SnackbarTokens.dismissInset +
                  SnackbarTokens.dismissButtonSize +
                  SnackbarTokens.textDismissGap,
            ),
      child: text,
    );

    final pill = ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: SnackbarTokens.maxWidth),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: fill,
          borderRadius: BorderRadius.circular(SnackbarTokens.radius),
          boxShadow: Effect.elevation(SnackbarTokens.elevation),
        ),
        child: onDismiss == null
            ? content
            : Stack(
                children: [
                  content,
                  Positioned(
                    top: SnackbarTokens.dismissInset,
                    right: SnackbarTokens.dismissInset,
                    child: Semantics(
                      // Its own node, not merged into the live region.
                      container: true,
                      button: true,
                      label: dismissLabel,
                      excludeSemantics: true,
                      child: StateLayer(
                        onTap: onDismiss,
                        // The detail line is the pill's only hover target.
                        hover: false,
                        borderRadius: SnackbarTokens.dismissButtonSize / 2,
                        surface: fill,
                        child: SizedBox.square(
                          dimension: SnackbarTokens.dismissButtonSize,
                          child: Center(
                            child: AppIcon.x(
                              size: SnackbarTokens.dismissIconSize,
                              color: textColor,
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
      ),
    );
    // Announces the text to screen readers as the pill appears.
    return Semantics(container: true, liveRegion: true, child: pill);
  }
}

/// The second line. With [onTap] it underlines under the pointer, like a link.
class _DetailLine extends StatefulWidget {
  const _DetailLine({
    required this.text,
    required this.style,
    required this.onTap,
  });

  final String text;
  final TextStyle style;
  final VoidCallback? onTap;

  @override
  State<_DetailLine> createState() => _DetailLineState();
}

class _DetailLineState extends State<_DetailLine> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final text = Text(
      widget.text,
      maxLines: 1,
      softWrap: false,
      overflow: .ellipsis,
      style: _hovered
          ? widget.style.copyWith(
              decoration: .underline,
              decorationColor: widget.style.color,
            )
          : widget.style,
    );
    final onTap = widget.onTap;
    if (onTap == null) return text;

    return Semantics(
      link: true,
      child: MouseRegion(
        cursor: SystemMouseCursors.click,
        onEnter: (_) => setState(() => _hovered = true),
        onExit: (_) => setState(() => _hovered = false),
        child: GestureDetector(behavior: .opaque, onTap: onTap, child: text),
      ),
    );
  }
}
