// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:flutter/widgets.dart';

/// Supported platforms for product shot devices.
enum ProductShotPlatform { android, ios, macos, windows, linux }

/// Minimal device description used for rendering product shots.
class ProductShotDevice {
  const ProductShotDevice({
    required this.platform,
    required this.name,
    required this.screenSize,
    required this.pixelRatio,
    this.safeArea = EdgeInsets.zero,
    this.statusBarHeight,
    this.interfaceScale,
    this.bezelWidth = 0,
  });

  final ProductShotPlatform platform;
  final String name;
  final Size screenSize;
  final double pixelRatio;
  final EdgeInsets safeArea;
  final double? statusBarHeight;

  /// UI scale shots of this device render the interface at, for legibility.
  final double? interfaceScale;

  /// The phone bezel, in logical pixels of the device. Desktop windows have
  /// none.
  final double bezelWidth;
}

/// Predefined devices that roughly match popular configurations.
abstract final class ProductShotDevices {
  static const ProductShotDevice androidPhone = ProductShotDevice(
    platform: ProductShotPlatform.android,
    name: 'Pixel 9 Pro',
    screenSize: Size(412.0, 915.0),
    pixelRatio: 3.8,
    safeArea: EdgeInsets.only(top: 54.0),
    statusBarHeight: 54.0,
    bezelWidth: 9.0,
  );

  static const ProductShotDevice iosPhone = ProductShotDevice(
    platform: ProductShotPlatform.ios,
    name: 'iPhone 17',
    screenSize: Size(402.0, 874.0),
    pixelRatio: 3.0,
    safeArea: EdgeInsets.only(top: 53.0, bottom: 36.0),
    statusBarHeight: 36.0,
    bezelWidth: 8.1,
  );

  static const ProductShotDevice macOsWindow = ProductShotDevice(
    platform: ProductShotPlatform.macos,
    name: 'macOS',
    screenSize: Size(1280.0, 832.0),
    pixelRatio: 2.0,
    interfaceScale: 1.25,
  );

  static const ProductShotDevice windowsWindow = ProductShotDevice(
    platform: ProductShotPlatform.windows,
    name: 'Windows',
    screenSize: Size(1280.0, 800.0),
    pixelRatio: 1.5,
    interfaceScale: 1.25,
  );

  static const ProductShotDevice linuxWindow = ProductShotDevice(
    platform: ProductShotPlatform.linux,
    name: 'Linux',
    // The macOS layout size at the default interface scale, at 175% to stay
    // within 2000x1400.
    screenSize: Size(1024.0, 666.0),
    pixelRatio: 1.75,
  );

  static ProductShotDevice forPlatform(ProductShotPlatform platform) {
    switch (platform) {
      case ProductShotPlatform.android:
        return androidPhone;
      case ProductShotPlatform.ios:
        return iosPhone;
      case ProductShotPlatform.macos:
        return macOsWindow;
      case ProductShotPlatform.windows:
        return windowsWindow;
      case ProductShotPlatform.linux:
        return linuxWindow;
    }
  }
}
