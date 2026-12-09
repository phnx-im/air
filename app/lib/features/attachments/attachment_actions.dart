// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:io';

import 'package:air/core/core.dart';
import 'package:air/platform/method_channel.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:file_selector/file_selector.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:logging/logging.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';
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

  final files = <_LoadedAttachment>[];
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
    files.add(_LoadedAttachment(attachment, data));
  }

  final save = Platform.isAndroid
      ? _saveAndroid
      : Platform.isIOS
      ? _saveIos
      : _saveDesktop;
  // Null when the user cancelled.
  if (await save(files) case final result?) _showSaveResult(result);
}

/// Opens [attachment] in another app on mobile, and saves it on desktop.
///
/// Desktop never opens files outside Air, so it never runs a dangerous file.
Future<void> openAttachment(
  BuildContext context,
  UiAttachment attachment,
) async {
  if (!Platform.isAndroid && !Platform.isIOS) {
    return saveAttachments(context, [attachment]);
  }
  final attachmentsRepository = context.read<AttachmentsRepository>();

  final Uint8List? data;
  try {
    data = await attachmentsRepository.loadAttachment(
      attachmentId: attachment.attachmentId,
    );
  } catch (e, stackTrace) {
    _log.severe("Failed to load attachment: $e", e, stackTrace);
    showSnackBarStandalone((loc) => loc.attachmentOpen_failed, tone: .danger);
    return;
  }
  // Still downloading, the transfer badge on the file shows how far along.
  if (data == null) return;

  // The other app reads the file from disk.
  final dir = await _tempDir(_openDirName);
  final file = _LoadedAttachment(attachment, data);
  final path = (await _targetsIn(dir.path, [file])).single.path;
  try {
    await File(path).writeAsBytes(data);
    if (Platform.isIOS) {
      await previewFileIos(path);
      await _deleteTempDir(dir);
    } else if (Platform.isAndroid) {
      final opened = await openFileAndroid(
        path: path,
        mimeType: attachment.contentType,
      );
      // Else the file stays while the other app may read it. The next open
      // deletes it.
      if (!opened) {
        await _deleteTempDir(dir);
        showSnackBarStandalone(
          (loc) => loc.attachmentOpen_failed,
          tone: .danger,
        );
      }
    }
  } catch (e, stackTrace) {
    await _deleteTempDir(dir);
    // A tap while the last file is still open.
    if (e is PlatformException && e.code == 'BUSY') return;
    _log.severe("Failed to open attachment: $e", e, stackTrace);
    showSnackBarStandalone((loc) => loc.attachmentOpen_failed, tone: .danger);
  }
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
      return data == null ? null : _LoadedAttachment(attachment, data);
    }),
  );
  final files = loaded.nonNulls.toList();
  if (files.isEmpty) return;

  final params = ShareParams(
    files: [for (final file in files) XFile.fromData(file.data)],
    fileNameOverrides: [for (final file in files) file.fileName],
  );
  await SharePlus.instance.share(params);
}

/// An attachment with its bytes, ready to be saved.
class _LoadedAttachment {
  _LoadedAttachment(this.attachment, this.data);

  final UiAttachment attachment;
  final Uint8List data;

  String get fileName => p.basename(attachment.filename);

  String get _mimeType => attachment.contentType.toLowerCase();

  bool get isVideo => _mimeType.startsWith('video/');

  /// Whether Photos may take it. Photos still rejects formats it can't show.
  bool get isMedia => isVideo || _mimeType.startsWith('image/');
}

/// Where an attachment is written to.
typedef _Target = ({_LoadedAttachment file, String path});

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

/// Runs [save] on each of [items] and returns the ones it saved. Failures are
/// logged and skipped.
Future<List<T>> _saveEach<T>(
  Iterable<T> items,
  Future<void> Function(T item) save,
) async {
  final saved = <T>[];
  for (final item in items) {
    try {
      await save(item);
      saved.add(item);
    } catch (e, stackTrace) {
      _log.warning("Failed to save attachment: $e", e, stackTrace);
    }
  }
  return saved;
}

Future<_SaveResult> _saveAndroid(List<_LoadedAttachment> files) async {
  final saved = await _saveEach(
    files,
    (file) => saveFileAndroid(
      fileName: file.fileName,
      mimeType: file.attachment.contentType,
      data: file.data,
    ),
  );
  return _SaveResult(saved: saved.length, total: files.length);
}

/// Adds photos and videos to Photos and offers the rest in the Files save
/// picker, along with anything Photos rejected.
Future<_SaveResult?> _saveIos(List<_LoadedAttachment> files) async {
  // Photos and Files both read from disk.
  final dir = await _tempDir(_saveDirName);
  try {
    final written = await _saveEach(
      await _targetsIn(dir.path, files),
      (target) => File(target.path).writeAsBytes(target.file.data),
    );
    final inPhotos = await _saveEach(
      written.where((target) => target.file.isMedia),
      (target) =>
          saveToPhotosIos(path: target.path, isVideo: target.file.isVideo),
    );
    final toFiles = [
      for (final target in written)
        if (!inPhotos.contains(target)) target.path,
    ];

    var saved = inPhotos.length;
    var total = files.length;
    if (toFiles.isNotEmpty) {
      try {
        if (await exportFilesIos(toFiles)) {
          saved += toFiles.length;
        } else {
          // Cancelled, so they don't count as failed.
          total -= toFiles.length;
        }
      } catch (e, stackTrace) {
        _log.warning("Failed to export attachments: $e", e, stackTrace);
      }
    }
    return total == 0 ? null : _SaveResult(saved: saved, total: total);
  } finally {
    await _deleteTempDir(dir);
  }
}

/// Where saves on iOS write their files, under the temporary directory.
const _saveDirName = 'attachment_saves';

/// Where opens on mobile write their files, under the temporary directory.
const _openDirName = 'attachment_opens';

/// A new folder for one save or open, under a parent named [parentName] that
/// is shared by all of them.
///
/// Folders a killed save or a past open left behind are deleted first. They
/// hold decrypted attachments, so they are not left for the OS to clear out
/// some day. Only folders older than an hour go, so a save still in progress
/// keeps its own, and so does a file another app has just opened.
Future<Directory> _tempDir(String parentName) async {
  final parent = Directory(
    p.join((await getTemporaryDirectory()).path, parentName),
  );
  if (await parent.exists()) {
    final cutoff = DateTime.now().subtract(const Duration(hours: 1));
    await for (final entry in parent.list()) {
      if (entry is Directory &&
          (await entry.stat()).modified.isBefore(cutoff)) {
        await _deleteTempDir(entry);
      }
    }
  } else {
    await parent.create(recursive: true);
  }
  return parent.createTemp();
}

Future<void> _deleteTempDir(Directory dir) async {
  try {
    await dir.delete(recursive: true);
  } catch (e, stackTrace) {
    _log.severe("Failed to delete ${dir.path}: $e", e, stackTrace);
  }
}

Future<_SaveResult?> _saveDesktop(List<_LoadedAttachment> files) async {
  final targets = await _pickDesktopTargets(files);
  if (targets == null) return null;
  final saved = await _saveEach(
    targets,
    (target) => File(target.path).writeAsBytes(target.file.data, flush: true),
  );
  return _SaveResult(
    saved: saved.length,
    total: files.length,
    savedPaths: [for (final target in saved) target.path],
  );
}

/// Asks for a file name for a single attachment, and for a folder for several.
/// Null if the user cancelled.
Future<List<_Target>?> _pickDesktopTargets(
  List<_LoadedAttachment> files,
) async {
  if (files case [final file]) {
    final location = await getSaveLocation(suggestedName: file.fileName);
    return location == null ? null : [(file: file, path: location.path)];
  }
  final dir = await getDirectoryPath();
  return dir == null ? null : _targetsIn(dir, files);
}

/// Places [files] in [dir] under their own names, numbered like
/// "photo (1).jpg" where a name is taken.
Future<List<_Target>> _targetsIn(
  String dir,
  List<_LoadedAttachment> files,
) async {
  final targets = <_Target>[];
  final taken = <String>{};
  for (final file in files) {
    final stem = p.basenameWithoutExtension(file.fileName);
    final extension = p.extension(file.fileName);
    var path = p.join(dir, file.fileName);
    for (var i = 1; taken.contains(path) || await File(path).exists(); i++) {
      path = p.join(dir, '$stem ($i)$extension');
    }
    taken.add(path);
    targets.add((file: file, path: path));
  }
  return targets;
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
