// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:io';
import 'dart:typed_data';

import 'package:air/core/core.dart';
import 'package:air/platform/method_channel.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:file_selector/file_selector.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:logging/logging.dart';
import 'package:path/path.dart' as p;
import 'package:share_plus/share_plus.dart';

final _log = Logger('AttachmentActions');

/// Marks [child] as showing [attachment], for [attachmentAt].
class AttachmentHitTarget extends StatelessWidget {
  const AttachmentHitTarget({
    super.key,
    required this.attachment,
    required this.child,
  });

  final UiAttachment attachment;
  final Widget child;

  @override
  Widget build(BuildContext context) =>
      MetaData(metaData: attachment, behavior: .translucent, child: child);
}

/// The attachment shown at [globalPosition] in [context]'s view, if any.
UiAttachment? attachmentAt(BuildContext context, Offset globalPosition) {
  final result = HitTestResult();
  WidgetsBinding.instance.hitTestInView(
    result,
    globalPosition,
    View.of(context).viewId,
  );
  for (final entry in result.path) {
    if (entry.target case RenderMetaData(:final UiAttachment metaData)) {
      return metaData;
    }
  }
  return null;
}

/// Saves every one of the downloaded [attachments] to wherever the platform
/// prefers them, and reports the outcome in a snackbar.
Future<void> saveAttachments(
  BuildContext context,
  List<UiAttachment> attachments,
) async {
  if (attachments.isEmpty) return;
  final attachmentsRepository = context.read<AttachmentsRepository>();

  final files = <_AttachmentFile>[];
  for (final attachment in attachments) {
    final Uint8List? data;
    try {
      data = await attachmentsRepository.loadAttachment(
        attachmentId: attachment.attachmentId,
      );
    } catch (e, stackTrace) {
      _log.severe("Failed to load attachment: $e", e, stackTrace);
      showSnackBarStandalone((loc) => loc.attachmentSave_failed, tone: .danger);
      return;
    }
    if (data == null) {
      showSnackBarStandalone(
        (loc) => loc.attachmentSave_stillDownloading,
        tone: .danger,
      );
      return;
    }
    files.add((attachment: attachment, data: data));
  }

  final _SaveResult? result;
  if (Platform.isAndroid) {
    result = await _saveAndroid(files);
  } else if (Platform.isIOS) {
    result = await _saveIos(files);
  } else if (Platform.isWindows || Platform.isLinux || Platform.isMacOS) {
    result = await _saveDesktop(files);
  } else {
    throw UnsupportedError("Unsupported platform");
  }
  // Null when the user cancelled.
  if (result != null) _showSaveResult(result);
}

/// Hands [attachments] to the platform share sheet. Anything that fails to load
/// is left out rather than failing the whole share.
Future<void> shareAttachments(
  BuildContext context,
  List<UiAttachment> attachments,
) async {
  final attachmentsRepository = context.read<AttachmentsRepository>();

  final loaded = await Future.wait(
    attachments.map((attachment) async {
      final data = await attachmentsRepository.loadAttachment(
        attachmentId: attachment.attachmentId,
      );
      return data == null ? null : (attachment: attachment, data: data);
    }),
  );
  final files = loaded.nonNulls.toList();
  if (files.isEmpty) return;

  final params = ShareParams(
    files: [for (final file in files) XFile.fromData(file.data)],
    fileNameOverrides: [
      for (final file in files) p.basename(file.attachment.filename),
    ],
  );
  await SharePlus.instance.share(params);
}

typedef _AttachmentFile = ({UiAttachment attachment, Uint8List data});

/// How a save went, for its snackbar.
class _SaveResult {
  const _SaveResult({
    required this.saved,
    required this.total,
    this.savedPaths = const [],
  });

  final int saved;
  final int total;

  /// Where the saved files are, on desktop.
  final List<String> savedPaths;
}

Future<_SaveResult> _saveAndroid(List<_AttachmentFile> files) async {
  var saved = 0;
  for (final (:attachment, :data) in files) {
    try {
      await saveFileAndroid(
        fileName: p.basename(attachment.filename),
        mimeType: attachment.contentType,
        data: data,
      );
      saved++;
    } catch (e, stackTrace) {
      _log.severe("Failed to save attachment: $e", e, stackTrace);
    }
  }
  return _SaveResult(saved: saved, total: files.length);
}

Future<_SaveResult?> _saveIos(List<_AttachmentFile> files) async {
  // Photos and Files both read from disk, so the files go to a temporary
  // folder first.
  final dir = await Directory.systemTemp.createTemp('save_attachments');
  try {
    var saved = 0;
    var total = files.length;
    final exportPaths = <String>[];
    final taken = <String>{};
    for (final (:attachment, :data) in files) {
      final path = await _freePath(
        dir.path,
        p.basename(attachment.filename),
        taken,
      );
      try {
        await File(path).writeAsBytes(data);
      } catch (e, stackTrace) {
        _log.severe("Failed to write attachment: $e", e, stackTrace);
        continue;
      }
      final mimeType = attachment.contentType.toLowerCase();
      final isVideo = mimeType.startsWith('video/');
      if (!isVideo && !mimeType.startsWith('image/')) {
        exportPaths.add(path);
        continue;
      }
      try {
        await saveToPhotosIos(path: path, isVideo: isVideo);
        saved++;
      } catch (e, stackTrace) {
        // Photos rejects formats it can't show, and everything without the
        // permission. Those go to Files instead.
        _log.warning("Failed to save attachment to Photos: $e", e, stackTrace);
        exportPaths.add(path);
      }
    }
    if (exportPaths.isNotEmpty) {
      try {
        if (await exportFilesIos(exportPaths)) {
          saved += exportPaths.length;
        } else {
          // Cancelled: the files were not meant to be saved after all.
          total -= exportPaths.length;
        }
      } catch (e, stackTrace) {
        _log.severe("Failed to export attachments: $e", e, stackTrace);
      }
    }
    return total == 0 ? null : _SaveResult(saved: saved, total: total);
  } finally {
    dir.delete(recursive: true).ignore();
  }
}

Future<_SaveResult?> _saveDesktop(List<_AttachmentFile> files) async {
  final List<String> paths;
  if (files.length == 1) {
    final location = await getSaveLocation(
      suggestedName: p.basename(files.single.attachment.filename),
    );
    if (location == null) return null;
    paths = [location.path];
  } else {
    final dir = await getDirectoryPath();
    if (dir == null) return null;
    final taken = <String>{};
    paths = [
      for (final file in files)
        await _freePath(dir, p.basename(file.attachment.filename), taken),
    ];
  }

  final savedPaths = <String>[];
  for (final (i, file) in files.indexed) {
    try {
      await File(paths[i]).writeAsBytes(file.data, flush: true);
      savedPaths.add(paths[i]);
    } catch (e, stackTrace) {
      _log.severe("Failed to save attachment: $e", e, stackTrace);
    }
  }
  return _SaveResult(
    saved: savedPaths.length,
    total: files.length,
    savedPaths: savedPaths,
  );
}

/// A path for [fileName] in [dir] that names no existing file nor one in
/// [taken], numbered like "photo (1).jpg" if needed. Adds it to [taken].
Future<String> _freePath(String dir, String fileName, Set<String> taken) async {
  final stem = p.basenameWithoutExtension(fileName);
  final extension = p.extension(fileName);
  var path = p.join(dir, fileName);
  for (var i = 1; taken.contains(path) || await File(path).exists(); i++) {
    path = p.join(dir, '$stem ($i)$extension');
  }
  taken.add(path);
  return path;
}

void _showSaveResult(_SaveResult result) {
  final _SaveResult(:saved, :total, :savedPaths) = result;
  if (saved == 0) {
    showSnackBarStandalone((loc) => loc.attachmentSave_failed, tone: .danger);
  } else if (saved < total) {
    showSnackBarStandalone(
      (loc) => loc.attachmentSave_partial(saved, total),
      tone: .danger,
    );
  } else if (savedPaths.isEmpty) {
    showSnackBarStandalone(
      (loc) => loc.attachmentSave_saved(saved),
      tone: .success,
    );
  } else {
    showSnackBarStandalone(
      (loc) => loc.attachmentSave_saved(saved),
      tone: .success,
      detail: (loc) => Platform.isMacOS
          ? loc.attachmentSave_showInFinder
          : loc.attachmentSave_showInFolder,
      onTap: () => unawaited(showInFileManager(savedPaths)),
      dismissible: true,
    );
  }
}
