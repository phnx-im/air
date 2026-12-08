// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/foundations/foundations.dart';
import 'package:flutter/widgets.dart';

/// Layout tokens for a dropdown trigger, per density.
///
/// Geometry only: colors come from the palette and the label style from the
/// typescale at paint time.
@immutable
class DropdownTokens {
  const DropdownTokens({required this.padding, required this.iconSize});

  /// Inset from the box's edge to the value and the chevron.
  final EdgeInsets padding;

  final double iconSize;

  static const double radius = CornerRadius.px16;

  /// Space between the value and the chevron.
  static const double gap = S.s4;

  static const DropdownTokens phone = DropdownTokens(
    padding: EdgeInsets.symmetric(horizontal: S.s12, vertical: S.s8),
    iconSize: S.s20,
  );

  static const DropdownTokens desktop = DropdownTokens(
    padding: EdgeInsets.symmetric(horizontal: S.s8, vertical: S.s4),
    iconSize: S.s16,
  );

  static DropdownTokens get current => DeviceType.isPhone ? phone : desktop;
}
