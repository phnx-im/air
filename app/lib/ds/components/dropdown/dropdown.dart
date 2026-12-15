// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/components/dropdown/dropdown_tokens.dart';
import 'package:air/ds/components/state_layer/state_layer.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:flutter/widgets.dart';

/// The trigger for a set of options: the selected [value] in a filled box with
/// a trailing chevron.
///
/// The dropdown owns no options. The host opens the shared overlay menu from
/// [onTap] and anchors it to this box, the way the language picker does.
///
/// Given less width than it asks for, the value ends in an ellipsis and the
/// chevron stays.
class Dropdown extends StatelessWidget {
  const Dropdown({super.key, required this.value, required this.onTap});

  /// The selected option, as the host wants it shown.
  final String value;

  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final tokens = DropdownTokens.current;
    final palette = SemanticPalette.of(context);
    final fill = palette.fill.tertiary;

    return StateLayer(
      borderRadius: DropdownTokens.radius,
      surface: fill,
      onTap: onTap,
      background: DecoratedBox(
        decoration: BoxDecoration(
          color: fill,
          borderRadius: BorderRadius.circular(DropdownTokens.radius),
        ),
      ),
      child: Padding(
        padding: tokens.padding,
        child: Row(
          mainAxisSize: .min,
          children: [
            Flexible(
              child: Text(
                value,
                maxLines: 1,
                softWrap: false,
                overflow: .ellipsis,
                style: typeScale.body.regular.style(
                  color: palette.text.primary,
                  tight: true,
                ),
              ),
            ),
            const SizedBox(width: DropdownTokens.gap),
            AppIcon.chevronDown(
              size: tokens.iconSize,
              color: palette.text.secondary,
            ),
          ],
        ),
      ),
    );
  }
}
