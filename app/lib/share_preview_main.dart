// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

/// Debug entrypoint running the share UI outside the iOS share extension.
///
/// ```sh
/// flutter run -t lib/share_preview_main.dart \
///   --dart-define=SHARE_TEXT=https://example.com \
///   --dart-define=SHARE_FILES=/tmp/a.jpg,/tmp/b.pdf \
///   --dart-define=PHONE=true
/// ```
///
/// Closing the sheet fails with a missing plugin error, since only the
/// extension answers the share channel. `SHARE_FILES` lists files to share,
/// comma separated, typed by their extension. A button on the right edge shows and
/// hides a fake software keyboard. `PHONE` renders the phone layout on a
/// desktop host, with backspace and delete handled in Flutter.
library;

import 'package:air/core/core.dart' show UiSharedAttachment;
import 'package:air/share/share.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

const _shareText = String.fromEnvironment(
  'SHARE_TEXT',
  defaultValue: 'https://air.ms',
);
const _shareFiles = String.fromEnvironment('SHARE_FILES');
const _phone = bool.fromEnvironment('PHONE');

/// Image types by extension. Anything else goes without a type, as a file.
const _imageTypes = {
  'jpg': 'image/jpeg',
  'jpeg': 'image/jpeg',
  'png': 'image/png',
  'gif': 'image/gif',
  'webp': 'image/webp',
  'heic': 'image/heic',
};

List<UiSharedAttachment> _attachments() => [
  for (final path in _shareFiles.split(','))
    if (path.trim().isNotEmpty)
      UiSharedAttachment(
        path: path.trim(),
        mimeType: _imageTypes[path.split('.').last.toLowerCase()],
      ),
];

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  if (_phone) {
    // Device type and typescale follow the target platform.
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
  }
  final app = ShareApp(
    payloadOverride: SharePayload(
      text: _shareText,
      attachments: _attachments(),
    ),
    builder: _phone ? _desktopDeleteKeys : null,
  );
  runApp(_FakeKeyboard(child: app));
}

/// Handles backspace and delete in Flutter.
///
/// On iOS, text fields leave these keys to the platform's input method, which a
/// desktop host does not run, so the keys would do nothing.
Widget _desktopDeleteKeys(BuildContext context, Widget? child) => Shortcuts(
  shortcuts: const {
    SingleActivator(LogicalKeyboardKey.backspace): DeleteCharacterIntent(
      forward: false,
    ),
    SingleActivator(LogicalKeyboardKey.delete): DeleteCharacterIntent(
      forward: true,
    ),
  },
  child: child ?? const SizedBox.shrink(),
);

/// A fake software keyboard, toggled by a button on the right edge.
///
/// Reports the keyboard's height as the bottom view inset and paints where it
/// would be, so content laid out behind it shows as covered.
class _FakeKeyboard extends StatefulWidget {
  const _FakeKeyboard({required this.child});

  final Widget child;

  /// An iPhone's portrait keyboard with its suggestion bar.
  static const double _height = 336;

  @override
  State<_FakeKeyboard> createState() => _FakeKeyboardState();
}

class _FakeKeyboardState extends State<_FakeKeyboard> {
  bool _shown = false;

  @override
  Widget build(BuildContext context) {
    final data = MediaQuery.of(context);
    const label = TextStyle(color: Color(0xFFFFFFFF), fontSize: 15);
    return Stack(
      textDirection: TextDirection.ltr,
      children: [
        // Hidden, a real keyboard's inset passes through.
        MediaQuery(
          data: _shown
              ? data.copyWith(
                  viewInsets: data.viewInsets.copyWith(
                    bottom: _FakeKeyboard._height,
                  ),
                )
              : data,
          child: widget.child,
        ),
        // Opaque like a real keyboard, and above the app, so a field it hides
        // stays hidden.
        if (_shown)
          const Positioned(
            left: 0,
            right: 0,
            bottom: 0,
            height: _FakeKeyboard._height,
            child: ColoredBox(
              color: Color(0xFF8E8E93),
              child: Center(
                child: Text(
                  'Keyboard',
                  textDirection: TextDirection.ltr,
                  style: label,
                ),
              ),
            ),
          ),
        Positioned(
          right: 0,
          top: data.size.height / 2,
          child: GestureDetector(
            onTap: () => setState(() => _shown = !_shown),
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
              decoration: const BoxDecoration(
                color: Color(0xCC007AFF),
                borderRadius: BorderRadius.horizontal(left: Radius.circular(8)),
              ),
              child: Text(
                _shown ? 'Hide keyboard' : 'Show keyboard',
                textDirection: TextDirection.ltr,
                style: label,
              ),
            ),
          ),
        ),
      ],
    );
  }
}
