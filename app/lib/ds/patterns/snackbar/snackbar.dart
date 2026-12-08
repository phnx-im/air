// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/snackbar/snackbar_tokens.dart';
import 'package:flutter/widgets.dart';

/// Compact pill carrying the brief "it happened" feedback for an action that
/// needs no follow-up, such as a copy or a save.
///
/// Text only: a leading glyph and an action stay reserved for an undo-style
/// prompt, so a passive confirmation and something that wants a tap never blur
/// together. Placement, entry motion, and auto-dismiss belong to whatever
/// presents the pill.
class Snackbar extends StatelessWidget {
  const Snackbar({
    super.key,
    required this.label,
    this.tone = SnackbarTone.success,
  });

  final String label;
  final SnackbarTone tone;

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);

    final fill = switch (tone) {
      SnackbarTone.success => palette.function.success.primary,
      SnackbarTone.danger => palette.function.danger,
    };

    final pill = ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: SnackbarTokens.maxWidth),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: fill,
          borderRadius: BorderRadius.circular(SnackbarTokens.radius),
          boxShadow: Effect.elevation(SnackbarTokens.elevation),
        ),
        child: Padding(
          padding: SnackbarTokens.padding,
          child: Text(
            label,
            softWrap: true,
            maxLines: SnackbarTokens.maxLines,
            overflow: .ellipsis,
            // Both fills are saturated in either brightness, so the label
            // takes the mode-invariant white rather than a toggling one.
            style: typeScale.body.s.style(
              color: palette.function.neutral.white,
              tight: true,
            ),
          ),
        ),
      ),
    );
    // Announces the text to screen readers as the pill appears.
    return Semantics(container: true, liveRegion: true, child: pill);
  }
}
