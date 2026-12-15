// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/foundations/foundations.dart';
import 'package:flutter/widgets.dart';

/// Visual tone of a [Snackbar]. The tone picks the fill, so a call site never
/// assembles a look by hand.
enum SnackbarTone {
  /// Confirmation pill. For an action that went through and needs no
  /// follow-up.
  success,

  /// Error pill. For an action that didn't go through.
  danger,
}

/// Layout tokens for the snackbar pill, plus where it sits on screen.
///
/// Geometry only: colors come from the palette at paint time, picked by
/// [SnackbarTone].
abstract final class SnackbarTokens {
  static const double radius = CornerRadius.px8;
  static const EdgeInsets padding = EdgeInsets.symmetric(
    horizontal: S.s16,
    vertical: S.s8,
  );

  /// Caps the pill width so a long label wraps rather than spanning the
  /// viewport.
  static const double maxWidth = Measure.m360;

  /// Caps how far the pill grows downwards, so a label no one budgeted for
  /// ellipsizes rather than climbing the screen.
  static const int maxLines = 3;

  static const Elevation elevation = Elevation.small;

  /// Space between the label and the optional second line.
  static const double detailGap = S.s2;

  /// The × on a pill that can be closed by hand, in its top-right corner.
  static const double dismissButtonSize = S.s24;
  static const double dismissIconSize = S.s16;

  /// Inset of the × from the pill's top-right corner.
  static const double dismissInset = S.s4;

  /// Space between the text and the ×.
  static const double textDismissGap = S.s8;

  /// Clearance above the keyboard while no [SnackBarClearance] is on the
  /// current route.
  static const double keyboardGap = S.s16;

  /// Where the pill sits relative to the viewport edges. The bottom clearance
  /// carries the message composer, so a pill raised from a chat never lands on
  /// top of the input.
  static const EdgeInsets insets = EdgeInsets.only(
    left: S.s16,
    right: S.s16,
    bottom: S.s96,
  );

  /// Clearance above the bottom safe area.
  static const double safeAreaClearance = S.s64;

  /// How long the pill takes to slide in and out.
  static const Duration motionDuration = Duration(milliseconds: 240);

  /// How far below its resting place the pill starts, as a fraction of its
  /// height.
  static const double slideOffset = 0.4;

  static const Duration duration = Duration(seconds: 4);

  /// How long a pill with a close button stays up.
  static const Duration stickyDuration = Duration(seconds: 8);
}
