// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:air/core/core.dart';
import 'package:air/ds/components/qr_code/qr_code.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_svg/flutter_svg.dart';

/// Geometry and colors of the image of a QR code that the user shares.
///
/// The colors are those of the light theme in every theme. A dark code on a
/// light background scans wherever the image ends up.
abstract final class QrShareImageTokens {
  static const double width = 320;

  /// Device pixels per logical pixel of the image file.
  static const double pixelRatio = 3;

  static const EdgeInsets padding = EdgeInsets.all(S.s24);
  static const double markSize = S.s48;
  static const double markGap = S.s24;
  static const double qrSize = 240;
  static const double labelGap = S.s20;
  static const int labelMaxLines = 2;
  static const double captionGap = S.s8;

  static Color get background => lightSemanticPalette.backgroundBase.primary;
  static Color get markColor => lightSemanticPalette.text.primary;
  static Color get labelColor => lightSemanticPalette.text.primary;
  static Color get captionColor => lightSemanticPalette.text.secondary;
}

/// The Air mark: a disc in the SVG's `currentColor` with a white wave.
const _markAsset = 'assets/images/mark.svg';

/// Renders the image of a QR code that the user shares, and returns it as PNG
/// bytes.
///
/// The image shows the Air mark, the code, the [label] that names what the
/// code stands for, and a [caption] that says what to do with it. We draw it
/// on a canvas rather than build it as a widget, since it is never on screen.
Future<Uint8List> renderQrShareImage(
  BuildContext context, {
  required QrCodeModules modules,
  required String label,
  required String caption,
}) async {
  final base = DefaultTextStyle.of(context).style;
  final direction = Directionality.of(context);
  // We lay out the text only once the mark has loaded, since a failed load
  // would skip the disposal of the text painters.
  final mark = await vg.loadPicture(
    SvgAssetLoader(
      _markAsset,
      theme: SvgTheme(currentColor: QrShareImageTokens.markColor),
    ),
    null,
  );
  final labelText = _layoutText(
    label,
    base.merge(typeScale.body.l.style(color: QrShareImageTokens.labelColor)),
    direction,
    maxLines: QrShareImageTokens.labelMaxLines,
  );
  final captionText = _layoutText(
    caption,
    base.merge(typeScale.body.s.style(color: QrShareImageTokens.captionColor)),
    direction,
  );
  try {
    return await _encode(
      modules: modules,
      mark: mark,
      label: labelText,
      caption: captionText,
    );
  } finally {
    mark.picture.dispose();
    labelText.dispose();
    captionText.dispose();
  }
}

final double _contentWidth =
    QrShareImageTokens.width - QrShareImageTokens.padding.horizontal;

TextPainter _layoutText(
  String text,
  TextStyle style,
  TextDirection direction, {
  int? maxLines,
}) => TextPainter(
  text: TextSpan(text: text, style: style),
  textAlign: .center,
  textDirection: direction,
  maxLines: maxLines,
  ellipsis: maxLines == null ? null : '…',
)..layout(minWidth: _contentWidth, maxWidth: _contentWidth);

Future<Uint8List> _encode({
  required QrCodeModules modules,
  required PictureInfo mark,
  required TextPainter label,
  required TextPainter caption,
}) async {
  const padding = QrShareImageTokens.padding;
  const width = QrShareImageTokens.width;
  final height =
      padding.top +
      QrShareImageTokens.markSize +
      QrShareImageTokens.markGap +
      QrShareImageTokens.qrSize +
      QrShareImageTokens.labelGap +
      label.height +
      QrShareImageTokens.captionGap +
      caption.height +
      padding.bottom;

  final recorder = ui.PictureRecorder();
  final canvas = Canvas(recorder)..scale(QrShareImageTokens.pixelRatio);
  canvas.drawRect(
    Offset.zero & Size(width, height),
    Paint()..color = QrShareImageTokens.background,
  );

  var top = padding.top;
  _drawMark(
    canvas,
    mark,
    Offset((width - QrShareImageTokens.markSize) / 2, top),
  );
  top += QrShareImageTokens.markSize + QrShareImageTokens.markGap;

  canvas.save();
  canvas.translate((width - QrShareImageTokens.qrSize) / 2, top);
  QrCodePainter(
    modules: modules,
    color: QrCodeTokens.dark,
  ).paint(canvas, const Size.square(QrShareImageTokens.qrSize));
  canvas.restore();
  top += QrShareImageTokens.qrSize + QrShareImageTokens.labelGap;

  label.paint(canvas, Offset(padding.left, top));
  top += label.height + QrShareImageTokens.captionGap;
  caption.paint(canvas, Offset(padding.left, top));

  final picture = recorder.endRecording();
  try {
    final image = await picture.toImage(
      (width * QrShareImageTokens.pixelRatio).ceil(),
      (height * QrShareImageTokens.pixelRatio).ceil(),
    );
    try {
      final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
      if (bytes == null) {
        throw StateError('failed to encode the QR share image as PNG');
      }
      return bytes.buffer.asUint8List();
    } finally {
      image.dispose();
    }
  } finally {
    picture.dispose();
  }
}

void _drawMark(Canvas canvas, PictureInfo mark, Offset origin) {
  final scale = QrShareImageTokens.markSize / mark.size.longestSide;
  canvas.save();
  canvas.translate(origin.dx, origin.dy);
  canvas.scale(scale);
  canvas.drawPicture(mark.picture);
  canvas.restore();
}
