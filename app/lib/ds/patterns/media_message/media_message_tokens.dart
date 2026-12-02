// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/foundations/foundations.dart';
import 'package:flutter/widgets.dart';

/// Layout tokens for pictures and file tiles in a message bubble.
///
/// Geometry only: colors come from the palette at paint time.
///
/// One set for both densities: the picture and the window it sits in size the
/// bubble, neither of which follows pointer density.
abstract final class MediaMessageTokens {
  static const double radius = CornerRadius.px12;

  /// Both natural dimensions under this and the picture reads as a thumbnail:
  /// it keeps its own size inside a fixed square frame instead of growing to
  /// fill a bubble.
  static const double thumbnailMin = S.s96;

  /// Even inset between the thumbnail frame and the picture inside it.
  static const double thumbnailPadding = S.s8;

  /// Ceiling on the rendered height. A taller picture scales down until it
  /// fits, so one photo can never take the whole conversation window.
  static const double maxHeight = Measure.m400;

  /// Floor on the rendered width. A picture so tall that fitting it to
  /// [maxHeight] would leave it narrower than this is cropped to cover a
  /// [minScaleWidth] by [maxHeight] frame rather than shrinking to a sliver.
  static const double minScaleWidth = Measure.m200;

  /// Cap on the width of the whole picture block, single pictures included.
  static const double maxWidth = 430;

  /// Most pictures the block shows, the last one carries the "more" pill.
  static const int maxCells = 5;

  static const double galleryGap = S.s1;
  static const double galleryCellHeight = S.s96;

  /// The "more" pill over the last gallery cell.
  static const EdgeInsets galleryMorePadding = EdgeInsets.symmetric(
    horizontal: S.s16,
    vertical: S.s8,
  );
  static const double galleryMoreRadius = CornerRadius.full;

  /// Distance between a file tile and the bubble edge.
  static const double fileTileInset = S.s4;

  /// Distance between two file tiles.
  static const double fileTileGap = S.s4;

  /// Concentric with the bubble: its radius minus [fileTileInset].
  static const double fileTileRadius = CornerRadius.px8;
  static const EdgeInsets fileTilePadding = EdgeInsets.all(S.s8);

  /// Space between a file row's leading widget and its text.
  static const double fileLeadingGap = S.s8;

  /// Space between a file's name and its meta line.
  static const double fileTextGap = S.s2;
}
