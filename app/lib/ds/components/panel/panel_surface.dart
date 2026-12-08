// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/foundations/foundations.dart';
import 'package:flutter/widgets.dart';

/// The opaque color a desktop shell panel or pane effectively paints on.
///
/// A panel fill is translucent, so anything inside it that has to match the
/// surface it sits on -- a scroll fade gradient, text blended toward the
/// background -- can't use the fill directly: it has to composite over the
/// window beneath it. The shell publishes that composite here, and panes read
/// it instead of reaching for an opaque background tier that isn't what the
/// user sees. The content pane gets the window color the same way, as it runs
/// full-bleed on the window with no fill of its own.
class PanelSurface extends InheritedWidget {
  const PanelSurface({super.key, required this.color, required super.child});

  final Color color;

  /// The composite a desktop shell panel paints, its translucent fill over the
  /// window.
  ///
  /// Nothing blurs behind a panel, which lets the panes paint the composite
  /// instead. The pixels are the same, and gradients and blended text get a
  /// color they can match.
  static Color shellPanelColor(SemanticPalette palette) =>
      Color.alphaBlend(palette.fill.tertiary, palette.backgroundBase.quinary);

  /// The surrounding surface, or null outside the desktop shell (a full-screen
  /// phone layout).
  static Color? maybeOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PanelSurface>()?.color;

  /// The surrounding surface, falling back to the base background tier where
  /// nothing publishes one.
  static Color colorOf(BuildContext context) =>
      maybeOf(context) ?? SemanticPalette.of(context).backgroundBase.primary;

  /// The text slots blended onto [colorOf], so each one is fully opaque.
  static TextPalette textOf(BuildContext context) {
    final palette = SemanticPalette.of(context);
    return palette.text.on(maybeOf(context) ?? palette.backgroundBase.primary);
  }

  @override
  bool updateShouldNotify(PanelSurface oldWidget) => oldWidget.color != color;
}
