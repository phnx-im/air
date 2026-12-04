// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:ui' show ImageFilter;

import 'package:air/ds/components/progress_ring/progress_ring.dart';
import 'package:air/ds/components/state_layer/state_layer.dart';
import 'package:air/ds/components/transfer_badge/transfer_badge_tokens.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:flutter/widgets.dart';

/// Where an attachment's transfer stands.
///
/// A finished transfer has no phase, the host shows no badge.
enum TransferPhase {
  /// Being prepared before upload, e.g. an image re-encoding.
  processing,
  uploading,
  uploadFailed,

  /// Received, but not on this device yet.
  notDownloaded,
  downloading,
  downloadFailed,

  /// The server copy is gone.
  expired,
}

/// A [TransferPhase] plus how far along it is.
@immutable
class TransferStatus {
  const TransferStatus(this.phase, {this.progress = 0});

  final TransferPhase phase;

  /// Fraction complete, 0..1. Only read while uploading or downloading.
  final double progress;

  /// Moving bytes, or preparing to.
  bool get inFlight => switch (phase) {
    TransferPhase.processing ||
    TransferPhase.uploading ||
    TransferPhase.downloading => true,
    _ => false,
  };

  @override
  bool operator ==(Object other) =>
      other is TransferStatus &&
      other.phase == phase &&
      other.progress == progress;

  @override
  int get hashCode => Object.hash(phase, progress);
}

/// The look of a [TransferBadge].
enum TransferBadgeStyle {
  /// Frosted pill over media.
  overlay,

  /// Solid circle leading a file row.
  plain,
}

/// An attachment's transfer state as one round, tappable badge.
///
/// | Phase | Shows |
/// |---|---|
/// | processing | indeterminate ring |
/// | uploading, downloading | progress ring and x |
/// | uploadFailed | alert glyph |
/// | notDownloaded, downloadFailed | download glyph |
/// | expired | bare, larger alert glyph |
///
/// What a tap does is the host's call, reported through [onTap]. A badge
/// without a glyph (processing) ignores pointers.
class TransferBadge extends StatelessWidget {
  const TransferBadge({
    super.key,
    required this.status,
    required this.style,
    this.cancelable = true,
    this.onTap,
  });

  final TransferStatus status;
  final TransferBadgeStyle style;

  /// Whether the in-flight ring shows the x. Off where another control
  /// cancels instead.
  final bool cancelable;
  final VoidCallback? onTap;

  AppIconType? get _glyph => switch (status.phase) {
    TransferPhase.processing => null,
    TransferPhase.uploading ||
    TransferPhase.downloading => cancelable ? AppIconType.x : null,
    TransferPhase.uploadFailed ||
    TransferPhase.expired => AppIconType.circleAlert,
    TransferPhase.notDownloaded ||
    TransferPhase.downloadFailed => AppIconType.download,
  };

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);
    final t = switch (style) {
      TransferBadgeStyle.overlay => TransferBadgeTokens.overlay,
      TransferBadgeStyle.plain => TransferBadgeTokens.plain,
    };
    final overlay = style == TransferBadgeStyle.overlay;
    final fill = overlay
        ? palette.backgroundMaterial.tertiary
        : palette.backgroundBase.tertiary;
    final trackColor = overlay
        ? const Color(0x00000000)
        : palette.fill.secondary;
    final idleGlyphColor = overlay
        ? palette.text.primary
        : palette.text.secondary;

    final phase = status.phase;
    final inFlight = status.inFlight;
    final expired = phase == TransferPhase.expired;
    final glyph = _glyph;

    Widget ring(double? value) => ProgressRing(
      value: value,
      size: t.ringSize,
      strokeWidth: t.ringStrokeWidth,
      trackColor: trackColor,
      progressColor: palette.text.primary,
    );

    final Widget? ringWidget = switch (phase) {
      TransferPhase.processing => ring(null),
      TransferPhase.uploading ||
      TransferPhase.downloading => TweenAnimationBuilder<double>(
        tween: Tween(end: status.progress.clamp(0.0, 1.0)),
        duration: TransferBadgeTokens.progressDuration,
        builder: (_, value, _) => ring(value),
      ),
      _ => null,
    };

    final (glyphSize, glyphColor) = expired
        ? (t.expiredIconSize, palette.text.primary)
        : inFlight
        ? (t.cancelIconSize, palette.text.primary)
        : (t.iconSize, idleGlyphColor);

    Widget content = SizedBox.square(
      dimension: t.size,
      child: Stack(
        alignment: Alignment.center,
        children: [
          ?ringWidget,
          if (glyph != null)
            AppIcon(type: glyph, size: glyphSize, color: glyphColor),
        ],
      ),
    );

    if (expired) {
      // Bare glyph, no pill and no fill.
    } else if (t.pill) {
      content = ClipRRect(
        borderRadius: BorderRadius.circular(CornerRadius.full),
        child: BackdropFilter(
          filter: ImageFilter.blur(
            sigmaX: Effect.blur(BlurLevel.medium),
            sigmaY: Effect.blur(BlurLevel.medium),
          ),
          child: ColoredBox(
            color: fill,
            child: Padding(padding: t.padding, child: content),
          ),
        ),
      );
    } else if (!inFlight) {
      content = ClipOval(
        child: ColoredBox(color: fill, child: content),
      );
    }

    if (onTap == null || glyph == null) return IgnorePointer(child: content);
    return StateLayer(
      onTap: onTap,
      borderRadius: CornerRadius.full,
      surface: fill,
      child: content,
    );
  }
}
