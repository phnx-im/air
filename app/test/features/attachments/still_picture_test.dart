// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:air/features/attachments/still_picture.dart';
import 'package:flutter/painting.dart';
import 'package:flutter_test/flutter_test.dart';

Future<void> _writePng(String path, ui.Color color) async {
  final recorder = ui.PictureRecorder();
  ui.Canvas(recorder)
      .drawRect(const ui.Rect.fromLTWH(0, 0, 8, 8), ui.Paint()..color = color);
  final picture = recorder.endRecording();
  final image = await picture.toImage(8, 8);
  final png = await image.toByteData(format: ui.ImageByteFormat.png);
  image.dispose();
  picture.dispose();
  await File(path).writeAsBytes(png!.buffer.asUint8List());
}

Future<List<int>> _cachedPixel(StillFileImage key) async {
  final completer = PaintingBinding.instance.imageCache.putIfAbsent(
    key,
    () => throw StateError('Preview not cached'),
  )!;
  final info = Completer<ImageInfo>();
  completer.addListener(ImageStreamListener((i, _) => info.complete(i)));
  final image = (await info.future).image;
  final bytes = await image.toByteData(format: ui.ImageByteFormat.rawRgba);
  return bytes!.buffer.asUint8List(0, 4);
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('restaging a changed file replaces its cached preview', () async {
    final dir = await Directory.systemTemp.createTemp('still_picture_test');
    addTearDown(() => dir.delete(recursive: true));
    final path = '${dir.path}/picture.png';
    const edge = 4;
    final key = StillFileImage(path, shortEdge: edge);

    await _writePng(path, const ui.Color(0xFFFF0000));
    await decodePictureToAttach(path, previewShortEdge: edge);
    expect(await _cachedPixel(key), [255, 0, 0, 255]);

    await _writePng(path, const ui.Color(0xFF0000FF));
    await decodePictureToAttach(path, previewShortEdge: edge);
    expect(await _cachedPixel(key), [0, 0, 255, 255]);
  });
}
