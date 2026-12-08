// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:flutter/widgets.dart';

import 'package:air/ds/components/panel/panel_surface.dart';
import 'package:air/ds/foundations/foundations.dart';

/// Everything [DropOverlay] needs to paint itself, fully resolved.
@immutable
class DropOverlayTokens {
  const DropOverlayTokens({
    required this.margin,
    required this.outerRadius,
    required this.fill,
    required this.inset,
    required this.radius,
    required this.borderColor,
    required this.borderWidth,
    required this.dashLength,
    required this.dashGap,
    required this.iconSize,
    required this.iconColor,
    required this.gap,
    required this.labelStyle,
  });

  /// Space around the card, its corner radius and its fill. All three match the
  /// chats list panel, which makes the card read as a sibling panel.
  final EdgeInsets margin;
  final double outerRadius;
  final Color fill;

  /// Inset of the outlined drop area from the card's edges.
  final EdgeInsets inset;
  final double radius;
  final Color borderColor;
  final double borderWidth;

  /// Length of each dash of the outline, and of the space after it.
  final double dashLength;
  final double dashGap;
  final double iconSize;
  final Color iconColor;

  /// Gap between the glyph and the label.
  final double gap;
  final TextStyle labelStyle;

  factory DropOverlayTokens.defaults(SemanticPalette colors) {
    return DropOverlayTokens(
      margin: const EdgeInsets.all(Chrome.windowInset),
      outerRadius: Chrome.panelRadius,
      fill: PanelSurface.shellPanelColor(colors),
      inset: const EdgeInsets.all(S.s16),
      radius: CornerRadius.px8,
      borderColor: colors.separator.primary,
      borderWidth: StrokeWidth.px2,
      dashLength: S.s8,
      dashGap: S.s4,
      iconSize: S.s32,
      iconColor: colors.text.secondary,
      gap: S.s12,
      labelStyle: typeScale.body.regular.style(
        color: colors.text.primary,
        weight: Weight.emphasized,
      ),
    );
  }
}
