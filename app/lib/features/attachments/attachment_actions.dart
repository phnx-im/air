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

  final files = [
    for (final attachment in attachments)
      _AttachmentFile(attachment, attachmentsRepository),
  ];
  try {
    for (final file in files) {
      if (!await file.isDownloaded()) {
        showSnackBarStandalone(
          (loc) => loc.attachmentSave_stillDownloading,
          tone: .danger,
        );
        return;
      }
    }
  } catch (e, stackTrace) {
    _log.severe("Failed to load attachment: $e", e, stackTrace);
    showSnackBarStandalone((loc) => loc.attachmentSave_failed, tone: .danger);
    return;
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

  final file = _AttachmentFile(attachment, attachmentsRepository);

  // The other app reads the file from disk.
  final dir = await _tempDir(_openDirName);
  WrittenAttachment? written;
  var kept = false;
  try {
    final path = (await _targetsIn(dir.path, [file])).single.path;
    written = await file.writeTo(path);
    // Still downloading, the transfer badge on the file shows how far along.
    if (written == null) return;
    if (Platform.isIOS) {
      await previewFileIos(written.path());
    } else if (Platform.isAndroid) {
      final opened = await openFileAndroid(
        path: written.path(),
        mimeType: attachment.contentType,
      );
      if (opened) {
        // The other app may read the file after this returns. The next open
        // deletes it.
        written.keep();
        kept = true;
      } else {
        showSnackBarStandalone(
          (loc) => loc.attachmentOpen_failed,
          tone: .danger,
        );
      }
    }
  } catch (e, stackTrace) {
    // A tap while the last file is still open.
    if (e is PlatformException && e.code == 'BUSY') return;
    _log.severe("Failed to open attachment: $e", e, stackTrace);
    showSnackBarStandalone((loc) => loc.attachmentOpen_failed, tone: .danger);
  } finally {
    written?.dispose();
    if (!kept) await _deleteTempDir(dir);
  }
}

/// Hands [attachments] to the platform share sheet. Anything that fails to load
/// is left out rather than failing the whole share.
Future<void> shareAttachments(
  BuildContext context,
  List<UiAttachment> attachments,
) async {
  final attachmentsRepository = context.read<AttachmentsRepository>();

  final files = [
    for (final attachment in attachments)
      _AttachmentFile(attachment, attachmentsRepository),
  ];
  // The share sheet reads from disk. Android copies the files for the
  // receiving app, and iOS returns once the receiving app is done.
  await _withTempFiles(_shareDirName, files, (written) async {
    if (written.isEmpty) return;
    final params = ShareParams(
      files: [
        for (final (:file, :handle) in written)
          XFile(handle.path(), mimeType: file.attachment.contentType),
      ],
    );
    await SharePlus.instance.share(params);
  });
}

/// An attachment to write to files. Its data goes from Rust to the file
/// without passing through Dart.
class _AttachmentFile {
  _AttachmentFile(this.attachment, this._attachmentsRepository);

  final UiAttachment attachment;
  final AttachmentsRepository _attachmentsRepository;

  String get fileName => p.basename(attachment.filename);

  String get _mimeType => attachment.contentType.toLowerCase();

  bool get isVideo => _mimeType.startsWith('video/');

  /// Whether Photos may take it. Photos still rejects formats it can't show.
  bool get isMedia => isVideo || _mimeType.startsWith('image/');

  Future<bool> isDownloaded() => _attachmentsRepository.isAttachmentDownloaded(
    attachmentId: attachment.attachmentId,
  );

  /// Writes the data to [path], replacing any file there. The file is deleted
  /// when the returned handle is disposed, unless it is kept. Null while the
  /// attachment is still downloading.
  Future<WrittenAttachment?> writeTo(String path) => _attachmentsRepository
      .writeAttachment(attachmentId: attachment.attachmentId, path: path);
}

/// Where an attachment is written to.
typedef _Target = ({_AttachmentFile file, String path});

/// An attachment written to a file.
typedef _Written = ({_AttachmentFile file, WrittenAttachment handle});

/// Writes [files] into a new folder under the temporary directory for [body],
/// and deletes them after. Files that fail to write or are still downloading
/// are left out.
Future<T> _withTempFiles<T>(
  String parentName,
  List<_AttachmentFile> files,
  Future<T> Function(List<_Written> written) body,
) async {
  final dir = await _tempDir(parentName);
  final written = <_Written>[];
  try {
    for (final target in await _targetsIn(dir.path, files)) {
      try {
        if (await target.file.writeTo(target.path) case final handle?) {
          written.add((file: target.file, handle: handle));
        }
      } catch (e, stackTrace) {
        _log.warning("Failed to write attachment: $e", e, stackTrace);
      }
    }
    return await body(written);
  } finally {
    for (final (:handle, file: _) in written) {
      handle.dispose();
    }
    await _deleteTempDir(dir);
  }
}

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

Future<_SaveResult> _saveAndroid(List<_AttachmentFile> files) =>
    // Android copies from disk.
    _withTempFiles(_saveDirName, files, (written) async {
      final saved = await _saveEach(
        written,
        (written) => saveFileAndroid(
          path: written.handle.path(),
          fileName: written.file.fileName,
          mimeType: written.file.attachment.contentType,
        ),
      );
      return _SaveResult(saved: saved.length, total: files.length);
    });

/// Adds photos and videos to Photos and offers the rest in the Files save
/// picker, along with anything Photos rejected.
Future<_SaveResult?> _saveIos(List<_AttachmentFile> files) =>
    // Photos and Files both read from disk.
    _withTempFiles(_saveDirName, files, (written) async {
      final inPhotos = await _saveEach(
        written.where((written) => written.file.isMedia),
        (written) => saveToPhotosIos(
          path: written.handle.path(),
          isVideo: written.file.isVideo,
        ),
      );
      final toFiles = [
        for (final written in written)
          if (!inPhotos.contains(written)) written.handle.path(),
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
    });

/// Where saves on mobile write their files, under the temporary directory.
const _saveDirName = 'attachment_saves';

/// Where opens on mobile write their files, under the temporary directory.
const _openDirName = 'attachment_opens';

/// Where shares write their files, under the temporary directory.
const _shareDirName = 'attachment_shares';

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

Future<_SaveResult?> _saveDesktop(List<_AttachmentFile> files) async {
  final targets = await _pickDesktopTargets(files);
  if (targets == null) return null;
  final saved = await _saveEach(targets, (target) async {
    final written = await target.file.writeTo(target.path);
    if (written == null) throw StateError("Attachment is not downloaded");
    written.keep();
    written.dispose();
  });
  return _SaveResult(
    saved: saved.length,
    total: files.length,
    savedPaths: [for (final target in saved) target.path],
  );
}

/// Asks for a file name for a single attachment, and for a folder for several.
/// Null if the user cancelled.
Future<List<_Target>?> _pickDesktopTargets(List<_AttachmentFile> files) async {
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
  List<_AttachmentFile> files,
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
