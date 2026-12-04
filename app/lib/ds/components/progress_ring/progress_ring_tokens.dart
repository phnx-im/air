// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/foundations/foundations.dart';

/// Motion tokens of the progress ring.
abstract final class ProgressRingTokens {
  /// Fraction of the circle the spinning arc covers while indeterminate.
  static const double indeterminateSweep = 0.25;

  /// Time for one full turn while indeterminate.
  static Duration get spinDuration => MotionPreset.slomo.duration;
}
