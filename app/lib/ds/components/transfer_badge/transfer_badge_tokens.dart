// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/foundations/foundations.dart';
import 'package:flutter/widgets.dart';

/// Geometry of a transfer badge look.
///
/// Geometry only: colors come from the palette at paint time.
@immutable
class TransferBadgeTokens {
  const TransferBadgeTokens({
    required this.size,
    required this.pill,
    required this.padding,
    required this.iconSize,
    required this.cancelIconSize,
    required this.expiredIconSize,
    required this.ringSize,
    required this.ringStrokeWidth,
  });

  /// The hit target, every glyph and ring is centered in it.
  final double size;

  /// Whether every state but expired sits in a frosted pill. Otherwise only
  /// the idle states get a solid circle.
  final bool pill;

  /// Pill padding around the hit target.
  final EdgeInsets padding;

  /// Glyph of the failed upload and download states.
  final double iconSize;

  /// The x over the ring while in flight.
  final double cancelIconSize;
  final double expiredIconSize;
  final double ringSize;
  final double ringStrokeWidth;

  /// Frosted pill over media, about 80 px across.
  static const TransferBadgeTokens overlay = TransferBadgeTokens(
    size: S.s48,
    pill: true,
    padding: EdgeInsets.all(S.s16),
    iconSize: S.s24,
    cancelIconSize: S.s24,
    expiredIconSize: S.s32,
    ringSize: S.s36,
    ringStrokeWidth: StrokeWidth.px2,
  );

  /// Solid circle leading a file row.
  static const TransferBadgeTokens plain = TransferBadgeTokens(
    size: S.s48,
    pill: false,
    padding: EdgeInsets.zero,
    iconSize: S.s32,
    cancelIconSize: S.s24,
    expiredIconSize: S.s32,
    ringSize: S.s36,
    ringStrokeWidth: StrokeWidth.px2,
  );

  /// Time the ring glides between two progress values.
  static Duration get progressDuration => MotionPreset.regular.duration;
}
