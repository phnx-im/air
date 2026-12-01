// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:ffi';
import 'dart:isolate';

import 'package:air/core/api/bytes_port.dart';
import 'package:flutter/foundation.dart';

/// Runs a Rust call that may send one buffer to the given port.
///
/// The call returns whether it sent the buffer. Returns the buffer, or `null`
/// if none was sent. Errors of the call are rethrown.
///
/// Rust posts the bytes as an unmodifiable external `Uint8List` that views the
/// memory of a Rust owner. The VM drops the owner in a finalizer once the view
/// is collected.
Future<Uint8List?> withBytes(Future<bool> Function(BytesPort sink) call) {
  final override = debugWithBytesOverride;
  return override != null ? override(call) : _receive(call);
}

/// Replaces [withBytes] in tests, which have no Rust side to post the bytes.
@visibleForTesting
Future<Uint8List?> Function(Future<bool> Function(BytesPort sink) call)?
debugWithBytesOverride;

Future<Uint8List?> _receive(Future<bool> Function(BytesPort sink) call) async {
  final receiver = _BytesReceiver();
  try {
    final sent = await call(receiver.sink);
    return sent ? await receiver.bytes : null;
  } finally {
    receiver.close();
  }
}

/// Receives one zero-copy buffer from Rust.
final class _BytesReceiver {
  _BytesReceiver() {
    _port.handler = (Object? message) => _complete(message as Uint8List);
  }

  final _port = RawReceivePort(null, 'BytesReceiver');
  final _completer = Completer<Uint8List?>();

  /// Port to pass to the Rust call.
  BytesPort get sink => BytesPort(port: _port.sendPort.nativePort);

  /// Completes with the received buffer, or `null` once closed without one.
  Future<Uint8List?> get bytes => _completer.future;

  /// Stops listening.
  void close() => _complete(null);

  void _complete(Uint8List? bytes) {
    if (_completer.isCompleted) return;
    _port.close();
    _completer.complete(bytes);
  }
}
