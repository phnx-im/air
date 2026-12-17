// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/foundations/foundations.dart';
import 'package:flutter/widgets.dart';

/// Layout tokens for a framed QR code, per density.
///
/// Geometry only: colors come from the palette and text styles from the
/// typescale at paint time.
@immutable
class QrCodeCardTokens {
  const QrCodeCardTokens({required this.qrSize});

  /// Edge of the code's modules, without its quiet zone.
  final double qrSize;

  static const EdgeInsets framePadding = EdgeInsets.all(S.s20);
  static const double frameRadius = CornerRadius.px16;

  /// Gap between the code and the label under it.
  static const double labelGap = S.s12;

  /// Gap between the start of the link and the label that ends it. When both
  /// do not fit on one line, the label wraps under the start, [prefixRunGap]
  /// below it.
  static const double prefixGap = S.s4;
  static const double prefixRunGap = S.s8;

  /// Gap between the label and the line to copy it.
  static const double copyGap = S.s12;
  static const double copyIconGap = S.s8;

  /// Gap between the frame and the help text under it.
  static const double helpGap = S.s8;
  static const EdgeInsets helpPadding = EdgeInsets.symmetric(horizontal: S.s8);

  static const QrCodeCardTokens phone = QrCodeCardTokens(qrSize: 160);

  /// Smaller than [phone], in line with the denser desktop layout.
  static const QrCodeCardTokens desktop = QrCodeCardTokens(qrSize: 140);

  static QrCodeCardTokens get current => DeviceType.isPhone ? phone : desktop;
}
