// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:air/core/core.dart';
import 'package:air/ds/components/button/button.dart';
import 'package:air/ds/components/text_input/text_input.dart';
import 'package:air/ds/components/text_input/text_input_tokens.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/dialog/app_dialog.dart';
import 'package:air/ds/patterns/modal/modal.dart';
import 'package:air/ds/patterns/modal/modal_tokens.dart';
import 'package:air/features/chat/chats_repository.dart';
import 'package:air/features/chat_list/contact_options.dart';
import 'package:air/features/qr_scanner/qr_scanner.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/util/scaffold_messenger.dart';
import 'package:air/util/username_input_formatter.dart';
import 'package:flutter/widgets.dart';
import 'package:logging/logging.dart';
import 'package:provider/provider.dart';

final _log = Logger("AddContactDialog");

Future<ScannedContactCode?> _decodeContactQrCode(
  BuildContext context,
  LumaFrame frame,
) => decodeContactQrCode(frame: frame);

enum _Step { options, username, scan }

/// What the username form waits for.
enum _Pending { lookup, request }

/// How long a failed lookup of a scanned code stands before we try again. The
/// camera sees the code many times a second, and a retry per frame would
/// flood a network that is down.
const _lookupRetryDelay = Duration(seconds: 3);

/// Adds a contact: by username, by scanning their QR code, or by showing them
/// the user's own QR code.
///
/// Opens on the options. With [username], as from an opened contact link, it
/// opens on the username form instead, with the username filled in and looked
/// up. A scanned QR code leads to the same place.
class AddContactDialog extends StatefulWidget {
  const AddContactDialog({
    super.key,
    this.username,
    this.openCamera = openScannerCamera,
    this.decodeQrCode = _decodeContactQrCode,
  });

  /// A username from an opened contact link.
  final UiUsername? username;

  final ScannerCameraOpener openCamera;
  final QrFrameDecoder<ScannedContactCode> decodeQrCode;

  @override
  State<AddContactDialog> createState() => _AddContactDialogState();
}

class _AddContactDialogState extends State<AddContactDialog> {
  late _Step _step = widget.username == null ? .options : .username;

  late final _controller = TextEditingController(
    text: widget.username?.plaintext,
  );
  final _focusNode = FocusNode();

  /// The hash of the username in the field, once the lookup found it.
  UsernameHash? _hash;
  _Pending? _pending;

  /// Identifies the submit that [_pending] waits for. Only that submit clears
  /// [_pending], not an older lookup that still runs.
  int _pendingId = 0;

  String? _error;

  /// Whether the username form focuses its field when it opens. Only a user
  /// who chose to type gets the keyboard. A username from a link or a scanned
  /// code needs no typing.
  bool _autofocus = false;

  @override
  void initState() {
    super.initState();
    if (widget.username != null) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) unawaited(_submit());
      });
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    _focusNode.dispose();
    super.dispose();
  }

  void _goTo(_Step step) => setState(() => _step = step);

  void _typeUsername() => setState(() {
    _autofocus = true;
    _step = .username;
  });

  /// Steps back to the options, unless a request is on its way.
  ///
  /// A request that goes through closes the dialog. It must not close the form
  /// of another contact that the user went on to. A lookup needs no such
  /// guard, since its result is dropped once the field holds another username.
  void _back() {
    if (_pending != .request) _goTo(.options);
  }

  /// Steps back on the system back like the header's back button. On the
  /// options it leaves the system back to the router, which closes the dialog.
  ///
  /// A `PopScope` would also catch Escape and a tap outside. Those close the
  /// dialog from any step, as they do for every other dialog.
  Future<bool> _onSystemBack() async {
    if (_step == .options) return false;
    _back();
    return true;
  }

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final palette = SemanticPalette.of(context);
    return BackButtonListener(
      onBackButtonPressed: _onSystemBack,
      child: AppDialog(
        header: DialogHeader(
          tokens: DialogHeaderTokens.of(context),
          title: _step == .scan
              ? loc.newConnectionDialog_scanQrCode
              : loc.newConnectionDialog_newConnectionTitle,
          onLeading: _step == .options ? null : _back,
          onTrailing: () => Navigator.of(context).pop(),
          fill: palette.backgroundElevated.primary,
        ),
        child: switch (_step) {
          .options => ContactOptionsView(
            onAddByUsername: _typeUsername,
            onScanQrCode: isQrScannerSupported ? () => _goTo(.scan) : null,
          ),
          .username => _UsernameForm(
            controller: _controller,
            focusNode: _focusNode,
            autofocus: _autofocus,
            hasHash: _hash != null,
            inputValid: _isValidUsername(_controller.text),
            submitting: _pending != null,
            error: _error,
            onChanged: _onUsernameChanged,
            onSubmit: () => unawaited(_submit()),
          ),
          .scan => _ScanStep(
            openCamera: widget.openCamera,
            decode: widget.decodeQrCode,
            onAccepted: _openUsernameForm,
            onAddByUsername: _typeUsername,
          ),
        },
      ),
    );
  }

  // Username form

  void _onUsernameChanged(String value) => setState(() {
    _error = null;
    _hash = null;
  });

  bool _isValidUsername(String value) {
    final normalized = UsernameInputFormatter.normalize(value);
    if (normalized.isEmpty) return false;
    return UiUsername(plaintext: normalized).validationError() == null;
  }

  Future<void> _submit() async {
    if (_pending != null) return;
    final normalized = UsernameInputFormatter.normalize(_controller.text);
    if (normalized.isEmpty) {
      setState(
        () =>
            _error = AppLocalizations.of(context)
                .newConnectionDialog_error_emptyUsername,
      );
      return;
    }
    final username = UiUsername(plaintext: normalized);
    final hash = _hash;
    final id = ++_pendingId;
    setState(() => _pending = hash == null ? .lookup : .request);
    try {
      if (hash == null) {
        await _checkUsername(username);
      } else {
        await _sendRequest(username, hash);
      }
    } finally {
      if (mounted && id == _pendingId) setState(() => _pending = null);
    }
  }

  Future<void> _checkUsername(UiUsername username) async {
    final loc = AppLocalizations.of(context);
    final userCubit = context.read<UserCubit>();
    if (userCubit.state.usernames.contains(username)) {
      setState(() => _error = loc.newConnectionDialog_error_ownUsername);
      return;
    }
    try {
      final hash = await userCubit.checkUsernameExists(username: username);
      // The field may hold another username by now, typed or scanned while
      // the lookup ran. A request to that username would then go to the owner
      // of this hash.
      if (!mounted || !_fieldHolds(username)) return;
      setState(() {
        _hash = hash;
        if (hash == null) {
          _error = loc.newConnectionDialog_error_usernameNotFound(
            username.plaintext,
          );
        }
      });
    } catch (e, stackTrace) {
      _log.severe("Failed to check username: $e", e, stackTrace);
      if (!mounted || !_fieldHolds(username)) return;
      showSnackBarStandalone(
        (loc) => loc.newConnectionDialog_error(username.plaintext),
        tone: .danger,
      );
    }
  }

  bool _fieldHolds(UiUsername username) =>
      UsernameInputFormatter.normalize(_controller.text) == username.plaintext;

  Future<void> _sendRequest(UiUsername username, UsernameHash hash) async {
    final loc = AppLocalizations.of(context);
    final chatsRepository = context.read<ChatsRepository>();
    try {
      final error = await chatsRepository.createContactChat(
        username: username,
        hash: hash,
      );
      if (!mounted) return;
      final message = switch (error) {
        AddUsernameContactError.usernameNotFound =>
          loc.newConnectionDialog_error_usernameNotFound(username.plaintext),
        AddUsernameContactError.duplicateRequest =>
          loc.newConnectionDialog_error_duplicateRequest,
        AddUsernameContactError.ownUsername =>
          loc.newConnectionDialog_error_ownUsername,
        AddUsernameContactError.rateLimited =>
          loc.newConnectionDialog_error_rateLimited,
        null => null,
      };
      if (message == null) {
        Navigator.of(context).pop();
      } else {
        setState(() => _error = message);
      }
    } catch (e, stackTrace) {
      _log.severe("Failed to create connection: $e", e, stackTrace);
      showSnackBarStandalone(
        (loc) => loc.newConnectionDialog_error(username.plaintext),
        tone: .danger,
      );
    }
  }

  /// Shows [username] in the username form, already looked up, the same as
  /// a typed username after "Check".
  ///
  /// A lookup that still runs is for the username the field held before. The
  /// form does not wait for it.
  void _openUsernameForm(UiUsername username, UsernameHash hash) =>
      setState(() {
        _controller.text = username.plaintext;
        _hash = hash;
        _error = null;
        _pending = null;
        _autofocus = false;
        _step = .username;
      });
}

/// What the check of a scanned code found.
sealed class _ScanCheck {
  const _ScanCheck();
}

/// A code for a username that can take a request.
final class _Accepted extends _ScanCheck {
  const _Accepted(this.username, this.hash);

  final UiUsername username;
  final UsernameHash hash;
}

/// A code that cannot take a request, and why.
final class _Rejected extends _ScanCheck {
  const _Rejected(this.error, {this.canRetry = false});

  final String error;

  /// Whether the lookup failed, rather than found a reason to reject.
  final bool canRetry;
}

/// Takes a username, looks it up, and sends the request.
class _UsernameForm extends StatelessWidget {
  const _UsernameForm({
    required this.controller,
    required this.focusNode,
    required this.autofocus,
    required this.hasHash,
    required this.inputValid,
    required this.submitting,
    required this.error,
    required this.onChanged,
    required this.onSubmit,
  });

  final TextEditingController controller;
  final FocusNode focusNode;
  final bool autofocus;
  final bool hasHash;
  final bool inputValid;
  final bool submitting;
  final String? error;
  final ValueChanged<String> onChanged;
  final VoidCallback onSubmit;

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    // Enter submits only when the button would.
    final canSubmit = !submitting && inputValid && error == null;
    return Column(
      mainAxisSize: .min,
      crossAxisAlignment: .stretch,
      children: [
        AppTextInput(
          tokens: AppTextInputTokens.current,
          autocorrect: false,
          autofocus: autofocus,
          controller: controller,
          focusNode: focusNode,
          inputFormatters: const [UsernameInputFormatter()],
          hintText: loc.newConnectionDialog_usernamePlaceholder,
          // The line below the field is [_Description]'s, since it also
          // speaks a success state the field has no slot for, so the field
          // takes the outline only.
          hasError: error != null,
          onChanged: onChanged,
          onSubmitted: (_) {
            focusNode.requestFocus();
            if (canSubmit) onSubmit();
          },
        ),
        const SizedBox(height: S.s12),
        Container(
          constraints: const BoxConstraints(minHeight: 38),
          padding: const EdgeInsets.symmetric(horizontal: S.s8),
          child: _Description(
            hasUsernameHash: hasHash,
            errorMessage: error,
            username: controller.text,
          ),
        ),
        const SizedBox(height: S.s24),
        Button(
          size: ButtonSize.current,
          labelToken: typeScale.body.s,
          onPressed: onSubmit,
          state: submitting
              ? .pending
              : canSubmit
              ? .active
              : .disabled,
          label: hasHash
              ? loc.newConnectionDialog_confirm2
              : loc.newConnectionDialog_confirm1,
        ),
      ],
    );
  }
}

class _Description extends StatelessWidget {
  const _Description({
    required this.hasUsernameHash,
    required this.errorMessage,
    required this.username,
  });

  final bool hasUsernameHash;
  final String? errorMessage;
  final String username;

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final palette = SemanticPalette.of(context);

    final (text, color) = switch ((errorMessage, hasUsernameHash)) {
      (final errorMessage?, _) => (errorMessage, palette.function.danger),
      (null, true) => (
        DeviceType.isDesktop
            ? loc.newConnectionDialog_handleExists_desktop(username)
            : loc.newConnectionDialog_handleExists(username),
        palette.function.success.primary,
      ),
      (null, false) => (
        loc.newConnectionDialog_newConnectionDescription,
        palette.text.tertiary,
      ),
    };

    return Text(text, style: typeScale.body.s.style(color: color));
  }
}

/// The camera, with what to point it at above it and why the last code was
/// rejected under it.
///
/// Hands a code that can take a request to [onAccepted]. The state of a visit
/// lives here and ends when the user leaves the step.
class _ScanStep extends StatefulWidget {
  const _ScanStep({
    required this.openCamera,
    required this.decode,
    required this.onAccepted,
    required this.onAddByUsername,
  });

  final ScannerCameraOpener openCamera;
  final QrFrameDecoder<ScannedContactCode> decode;
  final void Function(UiUsername username, UsernameHash hash) onAccepted;
  final VoidCallback onAddByUsername;

  @override
  State<_ScanStep> createState() => _ScanStepState();
}

class _ScanStepState extends State<_ScanStep> {
  /// Edge of the camera view, which stays square.
  static const double _maxSize = 280;

  /// Why the last scanned code was rejected, under the camera view.
  String? _error;

  /// The rejected codes of this visit. The camera sees a code in frame after
  /// frame, and we look each one up only once.
  final _rejected = <ScannedContactCode, String>{};

  /// Timers that drop a code whose lookup failed from [_rejected], to look it
  /// up again once the network may be back.
  final _retryTimers = <Timer>[];

  @override
  void dispose() {
    for (final timer in _retryTimers) {
      timer.cancel();
    }
    super.dispose();
  }

  /// Hands a code that can take a request to the dialog, and keeps the
  /// scanner open with the reason under it for any other code.
  Future<bool> _onScanned(ScannedContactCode code) async {
    final rejected = _rejected[code];
    if (rejected != null) {
      if (_error != rejected) setState(() => _error = rejected);
      return false;
    }
    final check = await _check(code);
    // The user left the scanner while the code was looked up.
    if (!mounted) return true;
    switch (check) {
      case _Accepted(:final username, :final hash):
        widget.onAccepted(username, hash);
        return true;
      case _Rejected(:final error, :final canRetry):
        _rejected[code] = error;
        if (canRetry) {
          _retryTimers.add(
            Timer(_lookupRetryDelay, () => _rejected.remove(code)),
          );
        }
        setState(() => _error = error);
        return false;
    }
  }

  Future<_ScanCheck> _check(ScannedContactCode code) async {
    final loc = AppLocalizations.of(context);
    final userCubit = context.read<UserCubit>();
    final UiUsername username;
    switch (code) {
      case ScannedContactCode_Other():
        return _Rejected(loc.newConnectionDialog_scanError_notAirCode);
      case ScannedContactCode_Link(field0: final linked):
        username = linked;
    }
    if (userCubit.state.usernames.contains(username)) {
      return _Rejected(loc.newConnectionDialog_scanError_ownCode);
    }
    try {
      if (await userCubit.hasPendingContactRequest(username: username)) {
        return _Rejected(
          loc.newConnectionDialog_scanError_pendingRequest(username.plaintext),
        );
      }
      final hash = await userCubit.checkUsernameExists(username: username);
      if (hash == null) {
        return _Rejected(
          loc.newConnectionDialog_scanError_usernameNotFound(
            username.plaintext,
          ),
        );
      }
      return _Accepted(username, hash);
    } catch (e, stackTrace) {
      _log.severe("Failed to check a scanned username: $e", e, stackTrace);
      return _Rejected(
        loc.newConnectionDialog_error(username.plaintext),
        canRetry: true,
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final palette = SemanticPalette.of(context);
    final error = _error;
    return Column(
      mainAxisSize: .min,
      crossAxisAlignment: .stretch,
      children: [
        Text(
          loc.newConnectionDialog_scanInstruction,
          textAlign: .center,
          style: typeScale.body.s.style(color: palette.text.secondary),
        ),
        const SizedBox(height: S.s16),
        Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: _maxSize),
            child: QrScannerView(
              openCamera: widget.openCamera,
              decode: widget.decode,
              onScanned: _onScanned,
              manualEntryLabel: loc.newConnectionDialog_addByUsername,
              onManualEntry: widget.onAddByUsername,
            ),
          ),
        ),
        if (error != null) ...[
          const SizedBox(height: S.s8),
          Text(
            error,
            textAlign: .center,
            style: typeScale.body.s.style(color: palette.function.danger),
          ),
        ],
      ],
    );
  }
}
