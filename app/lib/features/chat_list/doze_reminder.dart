// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/chat_list/chat_list_item_tokens.dart';
import 'package:air/ds/patterns/chat_list/chat_list_tokens.dart';
import 'package:air/ds/patterns/reminder_banner/reminder_banner.dart';
import 'package:air/ds/patterns/reminder_banner/reminder_banner_tokens.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/platform/background_connection.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_hooks/flutter_hooks.dart';

/// Whether to ask for the battery optimization exemption, which keeps the
/// background connection alive while the device is idle.
///
/// Checked again when the app resumes, e.g. after the system dialog.
ValueNotifier<bool> useShowDozeReminder() {
  final show = useState(false);
  final context = useContext();

  Future<void> refresh() async {
    final value = backgroundConnectionSupported && await showDozeBanner();
    if (context.mounted) show.value = value;
  }

  useEffect(() {
    refresh();
    return null;
  }, const []);
  useOnAppLifecycleStateChange((_, state) {
    if (state == AppLifecycleState.resumed) refresh();
  });
  return show;
}

/// Asks to exempt Air from battery optimization, see [useShowDozeReminder].
class DozeReminder extends StatelessWidget {
  const DozeReminder({super.key, required this.onDismiss});

  final VoidCallback onDismiss;

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final base = ReminderBannerTokens.defaults(SemanticPalette.of(context));
    final row = ChatListItemTokens.current;

    return ReminderBanner(
      // Line up the icon with the avatar below and the text with the chat titles.
      tokens: base.copyWith(
        padding: base.padding.copyWith(
          left:
              row.containerPadding.left - ChatListTokens.topBannerPadding.left,
        ),
        leadingColumnWidth: row.avatarSize,
        gap: ChatListItemTokens.avatarPadding.right,
      ),
      type: .circleAlert,
      title: loc.dozeReminder_title,
      body: loc.dozeReminder_body,
      onTap: requestIgnoreBatteryOptimizations,
      onDismiss: () {
        dismissDozeBanner();
        onDismiss();
      },
    );
  }
}
