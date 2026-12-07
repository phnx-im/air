// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:desktop_drop/desktop_drop.dart';
import 'package:flutter/foundation.dart';

/// Bridges the chat's file drop target and the composer, which stages the
/// dropped files.
class FileDropController {
  ValueSetter<List<DropItem>>? _onDrop;

  set onDrop(ValueSetter<List<DropItem>>? callback) => _onDrop = callback;

  void drop(List<DropItem> items) => _onDrop?.call(items);
}
