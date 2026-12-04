// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/media_message/media_message_tokens.dart';
import 'package:flutter/widgets.dart';

/// A file in a message bubble: a leading widget, the file name and a meta line.
///
/// With [tile] the row sits on its own inset tile. Without, it has no
/// decoration and no padding, the host places it in the bubble.
class FileMessage extends StatelessWidget {
  const FileMessage({
    super.key,
    required this.filename,
    required this.meta,
    required this.leading,
    required this.tile,
  });

  final String filename;

  /// Preformatted second line, e.g. "PDF • 2.4 MB". Empty hides it.
  final String meta;

  /// A file glyph or a transfer badge.
  final Widget leading;

  final bool tile;

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);
    final row = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        leading,
        const SizedBox(width: MediaMessageTokens.fileLeadingGap),
        Flexible(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                filename,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: typeScale.body.s.style(
                  color: palette.text.primary,
                  weight: Weight.emphasized,
                ),
              ),
              if (meta.isNotEmpty) ...[
                const SizedBox(height: MediaMessageTokens.fileTextGap),
                Text(
                  meta,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: typeScale.body.mini.style(
                    color: palette.text.secondary,
                  ),
                ),
              ],
            ],
          ),
        ),
      ],
    );
    if (!tile) return row;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: palette.fill.tertiary,
        borderRadius: BorderRadius.circular(MediaMessageTokens.fileTileRadius),
      ),
      child: Padding(padding: MediaMessageTokens.fileTilePadding, child: row),
    );
  }
}
