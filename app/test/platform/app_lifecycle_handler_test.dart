// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/core/core.dart';
import 'package:air/platform/app_lifecycle_handler.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('app state stream can be listened to by each user cubit', () async {
    final handler = AppLifecycleHandler(coreClient: CoreClient());
    final stream = handler.appStateStream;

    expect(await stream.first, AppState.foreground);
    expect(await stream.first, AppState.foreground);
  });
}
