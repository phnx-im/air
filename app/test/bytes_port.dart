// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:typed_data';

import 'package:air/core/core.dart';

final _sent = Expando<Uint8List>();

/// Stands in for `withBytes`: returns what the mocked call answered.
Future<Uint8List?> fakeWithBytes(
  Future<bool> Function(BytesPort sink) call,
) async {
  // A fresh instance per call, it keys the answer
  // ignore: prefer_const_constructors
  final sink = BytesPort(port: 0);
  final sent = await call(sink);
  return sent ? _sent[sink] : null;
}

/// Answers a mocked Rust call that sends [bytes] to its `sink` argument.
Future<bool> Function(Invocation) answerBytes(Uint8List? bytes) =>
    (invocation) async {
      if (bytes == null) return false;
      _sent[invocation.namedArguments[#sink] as BytesPort] = bytes;
      return true;
    };
