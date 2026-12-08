// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'package:air/core/api/message_content.dart';
import 'package:air/ds/components/button_icon/button_icon.dart';
import 'package:air/ds/components/button_icon/button_icon_tokens.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/message_input/message_input_tokens.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';

/// A staged attachment in the composer: a picture, or a file by its name.
@immutable
class MessageInputMediaItem {
  const MessageInputMediaItem({
    required this.id,
    this.image,
    required this.fileName,
    this.fileMeta,
  });

  /// Tells the item apart from the others, also from one of the same file.
  final AttachmentId id;

  /// The picture, shown still. Null for a file, which stages as a chip.
  final ImageProvider? image;

  final String fileName;

  /// The chip's second line, "{EXT} • {size}".
  final String? fileMeta;
}

/// The strip of staged attachments shown above the field before sending.
///
/// Scrolls sideways by touch, trackpad, mouse wheel and mouse drag. An added
/// item scrolls into view.
class MessageInputMedia extends StatefulWidget {
  const MessageInputMedia({super.key, required this.items, this.onRemove});

  final List<MessageInputMediaItem> items;

  /// Unstages the item at the index.
  final void Function(int index)? onRemove;

  @override
  State<MessageInputMedia> createState() => _MessageInputMediaState();
}

class _MessageInputMediaState extends State<MessageInputMedia> {
  final _scroll = ScrollController();

  @override
  void didUpdateWidget(MessageInputMedia old) {
    super.didUpdateWidget(old);
    // New items join at the end, also when one replaces the oldest
    final last = widget.items.lastOrNull;
    if (last != null && !old.items.any((item) => item.id == last.id)) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!_scroll.hasClients) return;
        const motion = MessageInputMediaTokens.scrollToNewMotion;
        _scroll.animateTo(
          _scroll.position.maxScrollExtent,
          duration: motion.duration,
          curve: Effect.easeOutQuart,
        );
      });
    }
  }

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  /// Turns a mouse wheel's vertical steps into sideways travel.
  void _onPointerSignal(PointerSignalEvent event) {
    if (event is! PointerScrollEvent || !_scroll.hasClients) return;
    final delta = event.scrollDelta.dx != 0
        ? event.scrollDelta.dx
        : event.scrollDelta.dy;
    if (delta == 0) return;
    GestureBinding.instance.pointerSignalResolver.register(event, (_) {
      final position = _scroll.position;
      _scroll.jumpTo(
        (position.pixels + delta).clamp(
          position.minScrollExtent,
          position.maxScrollExtent,
        ),
      );
    });
  }

  @override
  Widget build(BuildContext context) {
    final onRemove = widget.onRemove;
    final behavior = ScrollConfiguration.of(context);
    return Padding(
      padding: const EdgeInsets.only(
        top: MessageInputMediaTokens.gapAbove,
        bottom: MessageInputMediaTokens.gapBelow,
      ),
      child: Listener(
        onPointerSignal: _onPointerSignal,
        child: ScrollConfiguration(
          behavior: behavior.copyWith(
            dragDevices: {...behavior.dragDevices, PointerDeviceKind.mouse},
          ),
          // The scroll runs the full width of the chrome and the side inset
          // lives inside it, so items scroll out under the edge and are not
          // cropped short of it.
          child: SingleChildScrollView(
            controller: _scroll,
            scrollDirection: .horizontal,
            padding: const EdgeInsets.symmetric(
              horizontal: MessageInputMediaTokens.gapSide,
            ),
            child: Row(
              mainAxisSize: .min,
              spacing: MessageInputMediaTokens.gap,
              children: [
                for (final (index, item) in widget.items.indexed)
                  _MediaItem(
                    key: ValueKey(item.id),
                    item: item,
                    onRemove: onRemove == null ? null : () => onRemove(index),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _MediaItem extends StatelessWidget {
  const _MediaItem({super.key, required this.item, this.onRemove});

  final MessageInputMediaItem item;
  final VoidCallback? onRemove;

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);
    final radius = BorderRadius.circular(MessageInputMediaTokens.radius);
    final image = item.image;
    final onRemove = this.onRemove;

    final content = image != null
        ? ClipRRect(
            borderRadius: radius,
            child: SizedBox.square(
              dimension: MessageInputMediaTokens.thumbnailSize,
              // The fill shows until the picture loads, and if it fails to.
              child: Image(
                image: image,
                fit: .cover,
                frameBuilder: (_, child, frame, _) => frame == null
                    ? ColoredBox(color: palette.fill.tertiary)
                    : child,
                errorBuilder: (_, _, _) =>
                    ColoredBox(color: palette.fill.tertiary),
              ),
            ),
          )
        : _FileChip(item: item, radius: radius);

    return Stack(
      children: [
        content,
        if (onRemove != null)
          Positioned(
            top: MessageInputMediaTokens.removeOffset,
            right: MessageInputMediaTokens.removeOffset,
            child: ButtonIcon(
              variant: ButtonIconVariant.solid,
              icon: AppIconType.x,
              size: MessageInputMediaTokens.removeSize,
              iconSize: MessageInputMediaTokens.removeIconSize,
              fill: palette.backgroundElevated.primary,
              hitTargetSize: MessageInputMediaTokens.removeHitTarget,
              onPressed: onRemove,
            ),
          ),
      ],
    );
  }
}

/// A staged file: icon on the left, name over "{EXT} • {size}" on the right.
class _FileChip extends StatelessWidget {
  const _FileChip({required this.item, required this.radius});

  final MessageInputMediaItem item;
  final BorderRadius radius;

  @override
  Widget build(BuildContext context) {
    final palette = SemanticPalette.of(context);
    final meta = item.fileMeta;
    return Container(
      height: MessageInputMediaTokens.thumbnailSize,
      constraints: const BoxConstraints(
        minWidth: MessageInputMediaTokens.fileMinWidth,
        maxWidth: MessageInputMediaTokens.fileMaxWidth,
      ),
      padding: MessageInputMediaTokens.filePadding,
      decoration: BoxDecoration(
        color: palette.fill.tertiary,
        borderRadius: radius,
      ),
      child: Row(
        mainAxisSize: .min,
        children: [
          AppIcon.fileText(
            size: MessageInputMediaTokens.fileIconSize,
            color: palette.text.secondary,
          ),
          const SizedBox(width: MessageInputMediaTokens.fileIconGap),
          Flexible(
            child: Column(
              mainAxisSize: .min,
              mainAxisAlignment: .center,
              crossAxisAlignment: .start,
              children: [
                Text(
                  item.fileName,
                  maxLines: 1,
                  overflow: .ellipsis,
                  style: typeScale.body.s.style(
                    color: palette.text.primary,
                    weight: Weight.emphasized,
                  ),
                ),
                if (meta != null && meta.isNotEmpty) ...[
                  const SizedBox(height: MessageInputMediaTokens.fileTextGap),
                  Text(
                    meta,
                    maxLines: 1,
                    overflow: .ellipsis,
                    style: typeScale.body.mini.style(
                      color: palette.text.secondary,
                    ),
                  ),
                ],
              ],
            ),
          ),
          // Keeps the text clear of the remove button floating over the chip.
          const SizedBox(width: MessageInputMediaTokens.fileRemoveReserve),
        ],
      ),
    );
  }
}
