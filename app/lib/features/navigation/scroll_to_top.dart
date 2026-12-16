// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/foundations/foundations.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:material_ui/material_ui.dart';

/// Scrolls [controller] to the top whenever [trigger] notifies.
///
/// Each view owns its controller and listens to a shared trigger, since the
/// tab switch keeps the outgoing view attached while the incoming one fades
/// in, and a controller must not be attached to both.
void useScrollToTop(Listenable? trigger, ScrollController controller) {
  useEffect(() {
    if (trigger == null) return null;
    void scrollToTop() {
      if (!controller.hasClients) return;
      // Jump near the top so long lists don't animate through every item.
      final position = controller.position;
      final near = position.viewportDimension * 2;
      if (position.pixels > near) controller.jumpTo(near);
      controller.animateTo(
        0,
        duration: Effect.duration(MotionPreset.regular),
        curve: Effect.easeOutQuart,
      );
    }

    trigger.addListener(scrollToTop);
    return () => trigger.removeListener(scrollToTop);
  }, [trigger, controller]);
}
