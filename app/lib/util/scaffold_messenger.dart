// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';
import 'dart:math' as math;

import 'package:air/l10n/l10n.dart';
import 'package:air/ds/patterns/snackbar/snackbar.dart';
import 'package:air/ds/patterns/snackbar/snackbar_tokens.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:logging/logging.dart';

final _log = Logger('Snackbar');

/// The app's only root [Scaffold], with the snackbar host on top of it.
///
/// It should be installed directly above the navigator so snackbars show above
/// every route, including modals and dialogs.
class RootScaffold extends StatelessWidget {
  const RootScaffold({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: Colors.transparent,
      resizeToAvoidBottomInset: false,
      body: Stack(
        children: [
          Positioned.fill(child: child),
          const _SnackbarHost(),
        ],
      ),
    );
  }
}

/// Shows a snackbar in the [RootScaffold], replacing the one on screen.
///
/// This function does not require a [BuildContext] to show a snackbar. The
/// label is resolved in the app's locale when the snackbar is shown.
///
/// [detail] adds a second line, and [onTap] makes that line a link. A tap on
/// it also hides the snackbar.
///
/// A danger snackbar, or one with a link, stays up until closed with its ×
/// or replaced by the next one. Any other hides after
/// [SnackbarTokens.duration], and hovering it pauses that timer.
void showSnackBarStandalone(
  String Function(AppLocalizations) label, {
  required SnackbarTone tone,
  String Function(AppLocalizations)? detail,
  VoidCallback? onTap,
}) {
  assert(onTap == null || detail != null, 'onTap needs a detail line');
  if (_hosts == 0) {
    _log.severe("No root scaffold when showing a snackbar");
    return;
  }
  _request.value = _SnackbarRequest(
    label: label,
    tone: tone,
    detail: detail,
    onTap: onTap,
    staysOpen: tone == .danger || onTap != null,
  );
}

/// Removes the snackbar on screen at once, without animating it out.
void clearSnackBarStandalone() => _request.value = null;

class _SnackbarRequest {
  _SnackbarRequest({
    required this.label,
    required this.tone,
    required this.detail,
    required this.onTap,
    required this.staysOpen,
  });

  final String Function(AppLocalizations) label;
  final SnackbarTone tone;
  final String Function(AppLocalizations)? detail;
  final VoidCallback? onTap;
  final bool staysOpen;
}

/// The snackbar to show, or null. Each request is a new instance, so showing
/// the same text twice still restarts the pill.
final _request = ValueNotifier<_SnackbarRequest?>(null);

/// Number of mounted [_SnackbarHost]s.
var _hosts = 0;

/// Slides the requested pill in above the bottom edge, and out again when it
/// times out, is closed, or is swiped down.
///
/// Only the pill takes pointer events. The space around and below it lets
/// them through to the route underneath, e.g. to the message composer.
class _SnackbarHost extends StatefulWidget {
  const _SnackbarHost();

  @override
  State<_SnackbarHost> createState() => _SnackbarHostState();
}

class _SnackbarHostState extends State<_SnackbarHost>
    with SingleTickerProviderStateMixin {
  late final _controller = AnimationController(
    vsync: this,
    duration: SnackbarTokens.motionDuration,
  );
  late final _curve = CurvedAnimation(
    parent: _controller,
    curve: Curves.easeOutCubic,
  );
  late final _slide = Tween(
    begin: const Offset(0, SnackbarTokens.slideOffset),
    end: Offset.zero,
  ).animate(_curve);

  _SnackbarRequest? _shown;
  Timer? _timer;
  bool _hovered = false;

  @override
  void initState() {
    super.initState();
    _hosts++;
    _request.addListener(_onRequest);
  }

  @override
  void dispose() {
    _request.removeListener(_onRequest);
    _hosts--;
    // Nothing is left to show it, and a later host must not pick it up.
    if (_hosts == 0) _request.value = null;
    _timer?.cancel();
    _curve.dispose();
    _controller.dispose();
    super.dispose();
  }

  void _onRequest() {
    final request = _request.value;
    _timer?.cancel();
    setState(() => _shown = request);
    if (request == null) {
      _hovered = false;
      _controller.value = 0;
      return;
    }
    _controller.forward(from: 0);
    _startTimer();
  }

  /// Starts a fresh auto-hide timer for the pill on screen, unless it stays
  /// open or is hovered.
  void _startTimer() {
    _timer?.cancel();
    final request = _shown;
    if (!mounted || request == null || request.staysOpen || _hovered) return;
    _timer = Timer(SnackbarTokens.duration, () => _hide(request));
  }

  void _onHover(bool hovered) {
    _hovered = hovered;
    if (hovered) {
      _timer?.cancel();
    } else {
      _startTimer();
    }
  }

  void _hide(_SnackbarRequest request) {
    _timer?.cancel();
    _controller.reverse().whenCompleteOrCancel(() {
      // A newer pill may have replaced this one meanwhile.
      if (_request.value == request) _request.value = null;
    });
  }

  @override
  Widget build(BuildContext context) {
    final request = _shown;
    final loc = AppLocalizations.of(context);
    final keyboard = MediaQuery.viewInsetsOf(context).bottom;
    final clearance = math.max(
      SnackbarTokens.insets.bottom,
      MediaQuery.paddingOf(context).bottom + SnackbarTokens.safeAreaClearance,
    );
    return ValueListenableBuilder(
      valueListenable: _clearanceWidgets,
      builder: (context, clearanceWidgets, _) => Positioned(
        left: SnackbarTokens.insets.left,
        right: SnackbarTokens.insets.right,
        // RootScaffold does not resize for the keyboard. Clear it by the
        // composer's height while one is on top, and by a small gap
        // otherwise. Without a keyboard, clear the tab bar or composer, which
        // sit above the bottom safe area.
        bottom: keyboard > 0 && clearanceWidgets == 0
            ? keyboard + SnackbarTokens.keyboardGap
            : keyboard + clearance,
        child: request == null
            ? const SizedBox.shrink()
            // Centers the pill without stretching it, so the space beside it
            // takes no pointer events.
            : Align(
                heightFactor: 1,
                child: FadeTransition(
                  opacity: _curve,
                  child: SlideTransition(
                    position: _slide,
                    // Outside the keyed Dismissible, so the hover carries over
                    // to a replacing pill.
                    child: MouseRegion(
                      onEnter: (_) => _onHover(true),
                      onExit: (_) => _onHover(false),
                      child: Semantics(
                        onDismiss: () => _hide(request),
                        child: Dismissible(
                          key: ObjectKey(request),
                          direction: .down,
                          onDismissed: (_) => clearSnackBarStandalone(),
                          child: Snackbar(
                            label: request.label(loc),
                            tone: request.tone,
                            detail: request.detail?.call(loc),
                            onTap: switch (request.onTap) {
                              null => null,
                              final onTap => () {
                                _hide(request);
                                onTap();
                              },
                            },
                            onDismiss: request.staysOpen
                                ? () => _hide(request)
                                : null,
                            dismissLabel: loc.snackbar_dismiss,
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
      ),
    );
  }
}

final _clearanceWidgets = ValueNotifier<int>(0);

/// Keeps the snackbar's full bottom clearance while the keyboard is up.
///
/// With the keyboard up, the snackbar sits [SnackbarTokens.keyboardGap] above
/// it. While this widget is mounted on the current route, it keeps
/// [SnackbarTokens.insets] bottom instead, which clears a [child] up to that
/// height.
class SnackBarClearance extends HookWidget {
  const SnackBarClearance({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    final isCurrent = ModalRoute.isCurrentOf(context) ?? true;
    useEffect(() {
      if (!isCurrent) return null;
      _afterFrame(() => _clearanceWidgets.value++);
      return () => _afterFrame(() => _clearanceWidgets.value--);
    }, [isCurrent]);
    return child;
  }
}

void _afterFrame(VoidCallback callback) {
  WidgetsBinding.instance.addPostFrameCallback((_) => callback());
}
