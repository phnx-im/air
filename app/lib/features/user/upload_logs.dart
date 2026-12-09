// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/features/user/user_cubit.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:logging/logging.dart';

final _log = Logger('UploadLogs');

/// Uploads the logs and returns the link to browse them, or null on failure.
Future<String?> uploadLogsOrReport(UserCubit userCubit) async {
  try {
    return await userCubit.uploadLogs();
  } catch (e) {
    _log.severe("Failed to upload logs: $e", e);
    showSnackBarStandalone(
      (loc) => loc.contactUsScreen_errorUploadingLogs,
      tone: .danger,
    );
    return null;
  }
}
