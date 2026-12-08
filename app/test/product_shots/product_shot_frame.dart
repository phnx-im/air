// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:math' as math;

import 'package:air/features/home/home_screen.dart';
import 'package:device_preview/presets.dart';
import 'package:material_ui/material_ui.dart';

import 'product_shot_device.dart';
import 'status_bar.dart';

/// Where and how large the device sits on a canvas, in canvas pixels.
///
/// Everything is a fraction of the canvas width, so the phone canvases of
/// different stores look alike. A phone too tall for its canvas (Android's is
/// 9:16) is shrunk to end [_bottomMargin] above the bottom edge.
class ProductShotGeometry {
  ProductShotGeometry({required Size canvasSize, required this.device})
    : _w = canvasSize.width,
      _h = canvasSize.height;

  /// The device at [scale] output pixels per logical pixel, as it would sit
  /// unshrunk on a canvas wide enough for that.
  factory ProductShotGeometry.atScale({
    required ProductShotDevice device,
    required double scale,
  }) {
    final widthFraction = _isPhone(device) ? 0.75 : 0.66;
    final canvasWidth = device.screenSize.width * scale / widthFraction;
    return ProductShotGeometry(
      canvasSize: Size(canvasWidth, double.infinity),
      device: device,
    );
  }

  final double _w;
  final double _h;
  final ProductShotDevice device;

  double get _bottomMargin => _w * 0.08;

  bool get isPhone => _isPhone(device);

  static bool _isPhone(ProductShotDevice device) => switch (device.platform) {
    ProductShotPlatform.android || ProductShotPlatform.ios => true,
    _ => false,
  };

  /// Canvas pixels per logical pixel of the device.
  double get scale => screenWidth / device.screenSize.width;

  double get screenWidth {
    final width = _w * (isPhone ? 0.75 : 0.66);
    if (!isPhone) return width;
    // The scale at which the screen and its bottom bezel end at the margin.
    final fitScale =
        (_h - _bottomMargin - screenTop) /
        (device.screenSize.height + device.bezelWidth);
    return math.min(width, fitScale * device.screenSize.width);
  }

  /// Top of the screen, below the headline.
  double get screenTop => _w * (isPhone ? 0.40 : 0.15);

  Size get screenSize => device.screenSize * scale;

  double get bezel => device.bezelWidth * scale;

  /// 0.0915 w for a phone at full size, shrinking with the screen. A window's
  /// corners are concentric with the app's panels inside it.
  double get screenRadius => isPhone
      ? screenWidth * 0.0915 / 0.75
      : HomeScreenDesktopLayout.windowCornerRadius *
            (device.interfaceScale ?? 1.0) *
            scale;

  /// The device's outer size, bezel included.
  Size get size =>
      Size(screenSize.width + bezel * 2, screenSize.height + bezel * 2);

  /// A window's hairline edge. Phones have a bezel instead.
  double get hairline => isPhone ? 0 : _w * 0.0008;

  BoxShadow get shadow => isPhone
      ? _cssShadow(_w * 0.02, _w * 0.06, const Color(0x24000000))
      : _cssShadow(_w * 0.015, _w * 0.045, const Color(0x3D000000));
}

/// A CSS `box-shadow: 0 offsetY blur color`. CSS blurs with a sigma of half
/// the blur, Flutter derives its sigma from [BoxShadow.blurRadius].
BoxShadow _cssShadow(double offsetY, double blur, Color color) => BoxShadow(
  color: color,
  offset: Offset(0, offsetY),
  blurRadius: (blur / 2 - 0.5) / 0.57735,
);

/// The device drawn around [child]: a black bezel for phones, a window with a
/// hairline edge for desktops. Sized in canvas pixels.
class ProductShotDeviceFrame extends StatelessWidget {
  const ProductShotDeviceFrame({
    super.key,
    required this.geometry,
    required this.brightness,
    required this.child,
    this.withShadow = true,
  });

  final ProductShotGeometry geometry;
  final Brightness brightness;
  final bool withShadow;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final g = geometry;
    return Container(
      width: g.size.width,
      height: g.size.height,
      padding: EdgeInsets.all(g.bezel),
      decoration: BoxDecoration(
        color: g.bezel > 0 ? Colors.black : null,
        borderRadius: BorderRadius.circular(g.screenRadius + g.bezel),
        boxShadow: [
          if (withShadow) g.shadow,
          if (g.hairline > 0)
            BoxShadow(color: const Color(0x33000000), spreadRadius: g.hairline),
        ],
      ),
      child: ClipRRect(
        borderRadius: BorderRadius.circular(g.screenRadius),
        clipBehavior: .antiAlias,
        child: FittedBox(
          child: ProductShotScreen(
            device: g.device,
            brightness: brightness,
            child: child,
          ),
        ),
      ),
    );
  }
}

/// [child] at the device's logical screen size, with the device's metrics,
/// status bar and (on iOS) home indicator.
class ProductShotScreen extends StatelessWidget {
  const ProductShotScreen({
    super.key,
    required this.device,
    required this.brightness,
    required this.child,
  });

  final ProductShotDevice device;
  final Brightness brightness;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final statusBarHeight = device.statusBarHeight ?? 0.0;
    final mediaQuery = (MediaQuery.maybeOf(context) ?? const MediaQueryData())
        .copyWith(
          size: device.screenSize,
          padding: device.safeArea,
          viewPadding: device.safeArea,
          viewInsets: EdgeInsets.zero,
          devicePixelRatio: device.pixelRatio,
          systemGestureInsets: EdgeInsets.zero,
        );
    final chromeColor = brightness == Brightness.light
        ? Colors.black
        : Colors.white;
    final statusBar = _statusBarFor(device.platform, chromeColor);

    return SizedBox.fromSize(
      size: device.screenSize,
      child: Stack(
        fit: .expand,
        children: [
          MediaQuery(data: mediaQuery, child: child),
          if (statusBarHeight > 0 && statusBar != null)
            Positioned(
              top: 0,
              left: 0,
              right: 0,
              height: statusBarHeight,
              child: statusBar,
            ),
          if (device.platform == ProductShotPlatform.ios)
            Positioned(
              bottom: 8,
              left: (device.screenSize.width - 134) / 2,
              width: 134,
              height: 5,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  color: chromeColor,
                  borderRadius: BorderRadius.circular(2.5),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

Widget? _statusBarFor(ProductShotPlatform platform, Color color) {
  final preset = switch (platform) {
    ProductShotPlatform.android => DevicePresets.pixel9,
    ProductShotPlatform.ios => DevicePresets.iPhone17,
    _ => null,
  };
  final bar = preset == null ? null : fullBatteryStatusBar(preset);
  if (bar == null) return null;
  return StatusBarArtwork(bar: bar, color: color);
}
