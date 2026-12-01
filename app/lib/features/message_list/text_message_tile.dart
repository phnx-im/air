// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async' show unawaited;
import 'dart:io';
import 'dart:math' as math;

import 'package:air/core/core.dart';
import 'package:air/ds/components/button/button.dart';
import 'package:air/ds/components/hover_action/hover_action.dart';
import 'package:air/ds/components/hover_action/hover_action_tokens.dart';
import 'package:air/ds/components/menu/menu.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/adaptive_modal/adaptive_modal.dart';
import 'package:air/ds/patterns/link_preview/link_preview.dart';
import 'package:air/ds/patterns/link_preview/link_preview_tokens.dart';
import 'package:air/ds/patterns/media_message/media_message.dart';
import 'package:air/ds/patterns/media_message/media_message_tokens.dart';
import 'package:air/ds/patterns/message_bubble/message_bubble.dart';
import 'package:air/ds/patterns/message_bubble/message_bubble_tokens.dart';
import 'package:air/ds/patterns/message_meta/message_meta.dart';
import 'package:air/ds/patterns/message_row/message_row.dart';
import 'package:air/ds/patterns/message_row/message_row_tokens.dart';
import 'package:air/ds/patterns/message_text/message_text.dart';
import 'package:air/ds/patterns/popup_menu/popup_menu.dart';
import 'package:air/ds/patterns/reply_block/reply_block.dart';
import 'package:air/features/attachments/attachment_actions.dart';
import 'package:air/features/attachments/attachment_file.dart';
import 'package:air/features/attachments/attachment_image.dart';
import 'package:air/features/chat/chat_details_cubit.dart';
import 'package:air/features/emoji/emoji_picker.dart';
import 'package:air/features/emoji/emoji_repository.dart';
import 'package:air/features/emoji/jumbo_emoji.dart';
import 'package:air/features/message_list/delete_for_me_dialog.dart';
import 'package:air/features/message_list/image_viewer.dart';
import 'package:air/features/message_list/jump_highlight.dart';
import 'package:air/features/message_list/link_preview_data.dart';
import 'package:air/features/message_list/message_band.dart';
import 'package:air/features/message_list/message_details.dart';
import 'package:air/features/message_list/message_list_cubit.dart';
import 'package:air/features/message_list/message_reactions.dart';
import 'package:air/features/message_list/message_renderer.dart';
import 'package:air/features/message_list/message_hover_time.dart';
import 'package:air/features/message_list/mobile_message_actions.dart';
import 'package:air/features/message_list/swipe_to_reply.dart';
import 'package:air/features/message_list/time_reveal.dart';
import 'package:air/features/message_list/timestamp.dart';
import 'package:air/features/navigation/navigation_cubit.dart';
import 'package:air/features/user/avatar.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/features/user/users_cubit.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/platform/haptics.dart';
import 'package:air/util/time/app_clock.dart';
import 'package:flutter/gestures.dart'
    show EagerGestureRecognizer, kSecondaryMouseButton;
import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_hooks/flutter_hooks.dart';

/// One message in a conversation: the row it sits in, the bubble carrying its
/// content, and everything the reader can do with it.
class TextMessageTile extends HookWidget {
  const TextMessageTile({
    required this.messageId,
    required this.contentMessage,
    required this.inReplyToMessage,
    required this.timestamp,
    required this.startsMessageGroup,
    required this.endsMessageGroup,
    required this.status,
    required this.isSender,
    required this.showSender,
    required this.reactions,
    required this.mentions,
    required this.ownUserId,
    required this.isNewest,
    required this.isNewestOwn,
    super.key,
  });

  final MessageId messageId;
  final UiContentMessage contentMessage;
  final UiInReplyToMessage? inReplyToMessage;
  final DateTime timestamp;

  /// The oldest message of a run the list shows as one block.
  final bool startsMessageGroup;

  /// The newest message of that run.
  final bool endsMessageGroup;

  final UiMessageStatus status;
  final bool isSender;
  final bool showSender;
  final List<UiReaction> reactions;

  final List<UiUserId> mentions;
  final UiUserId ownUserId;

  /// The newest message in the chat.
  final bool isNewest;

  /// The newest message the user sent.
  final bool isNewestOwn;

  @override
  Widget build(BuildContext context) {
    final tokens = MessageRowTokens.current;
    // Held here rather than beside the bubble it keys: the time reveal wraps
    // the whole row and lines its label up with the bubble inside it.
    final bubbleKey = useMemoized(() => GlobalKey());
    // An own message needs no avatar column, and a 1:1 chat has nobody to
    // name: the other party is already on screen.
    final withParticipant = showSender && !isSender;
    // The name opens a group and the avatar closes it: the row foots its
    // avatar column, so an earlier row would leave it stranded mid-group.
    final withName = withParticipant && startsMessageGroup;
    final withAvatar = withParticipant && endsMessageGroup;
    final profile = withName || withAvatar
        ? context.select(
            (UsersCubit cubit) =>
                cubit.state.profile(userId: contentMessage.sender),
          )
        : null;

    void openMemberDetails() {
      context.read<NavigationCubit>().openMemberDetails(contentMessage.sender);
    }

    // The time belongs to the end of the chat alone. The reader's own last
    // message reports how far it got instead, in words, so a row that has been
    // replied to since trades its clock for a delivery state.
    final showsTime = isNewest;
    // The end of the chat and the reader's own last word in it. The latter
    // keeps reporting even once someone has replied since.
    final stamp = _stamp(
      context,
      showsTime: showsTime,
      isPrimary: isNewest || isNewestOwn,
    );

    // Outside the row rather than around the bubble: the timestamp column hangs
    // off the list's trailing edge, which is the row's own edge and not the
    // bubble's.
    return TimeRevealRow(
      timestamp: timestamp,
      bubbleKey: bubbleKey,
      child: MessageRow(
        tokens: tokens,
        outgoing: isSender,
        reserveAvatar: withParticipant,
        avatar: withAvatar && profile != null
            ? UserAvatar(
                profile: profile,
                size: tokens.avatarSize,
                onPressed: openMemberDetails,
              )
            : null,
        senderName: withName ? profile?.displayName : null,
        onTapSender: withName && profile != null ? openMemberDetails : null,
        child: _MessageView(
          stamp: stamp,
          messageId: messageId,
          contentMessage: contentMessage,
          inReplyToMessage: inReplyToMessage,
          isSender: isSender,
          status: status,
          reactions: reactions,
          mentions: mentions,
          ownUserId: ownUserId,
          timestamp: timestamp,
          showsTime: showsTime,
          bubbleKey: bubbleKey,
          detailsPreview: ({required isHidden}) =>
              _DetailsPreview(tile: this, isHidden: isHidden),
        ),
      ),
    );
  }

  /// The stamp under the bubble, or null where the message carries none.
  ///
  /// [showsTime] marks the end of the chat, which is the one row that still
  /// reads as a clock. Everywhere else the time is a gesture away, from the
  /// hover label or the drag-to-reveal column, and the rows stay quiet.
  ///
  /// What a row does carry is what the reader may have to act on: how far an
  /// own send got, and whether the message was edited. The reader's own last
  /// message reports its delivery state whatever that state is. Older rows do
  /// so only while the send is in flight or failed, so a run of own messages
  /// reports its state once, on its last row.
  Widget? _stamp(
    BuildContext context, {
    required bool showsTime,
    required bool isPrimary,
  }) {
    // A deleted message reports neither: what it once said and how far it got
    // are both gone with it. Rows deleted before deletions stopped stamping an
    // edit time still carry one, so the marker goes by the status.
    final isEdited = contentMessage.edited && status != UiMessageStatus.deleted;
    final wantsAttention =
        isSender &&
        switch (status) {
          UiMessageStatus.sending || UiMessageStatus.error => true,
          UiMessageStatus.sent ||
          UiMessageStatus.delivered ||
          UiMessageStatus.read ||
          UiMessageStatus.hidden ||
          UiMessageStatus.deleted => false,
        };
    if (!isPrimary && !isEdited && !wantsAttention) return null;

    final loc = AppLocalizations.of(context);
    final readReceipts = context.select(
      (UserSettingsCubit cubit) => cubit.state.readReceipts,
    );
    // An edited message elsewhere in the history surfaces its marker without
    // resurfacing a delivery tick the reader had already left behind.
    final delivery = isSender && (isPrimary || wantsAttention)
        ? _deliveryStatus(status, readReceipts: readReceipts)
        : null;

    return _MessageStamp(
      timestamp: showsTime ? timestamp : null,
      // The stamp hugs the bubble's trailing edge wherever [MessageBand]
      // anchors it there, which is on own messages and beside reaction chips.
      alignEnd: isSender || reactions.isNotEmpty,
      status: delivery,
      statusLabel: switch (delivery) {
        MessageDeliveryStatus.sending => loc.messageBubble_sending,
        MessageDeliveryStatus.sent => loc.messageBubble_sent,
        MessageDeliveryStatus.delivered => loc.messageBubble_delivered,
        MessageDeliveryStatus.read => loc.messageBubble_read,
        MessageDeliveryStatus.failed => loc.messageBubble_failedToSend,
        null => null,
      },
      editedLabel: isEdited ? loc.textMessage_edited : null,
    );
  }
}

/// The message as its row shows it at the end of the chat, for the message
/// details. Read-only, and laid out without the row's inset from the edges of
/// the conversation.
class _DetailsPreview extends StatelessWidget {
  const _DetailsPreview({required this.tile, required this.isHidden});

  final TextMessageTile tile;
  final bool isHidden;

  @override
  Widget build(BuildContext context) {
    final current = MessageRowTokens.current;
    final tokens = MessageRowTokens(
      padding: EdgeInsets.zero,
      avatarSize: current.avatarSize,
      groupGap: current.groupGap,
    );
    final contentMessage = tile.contentMessage;
    final withParticipant = tile.showSender && !tile.isSender;
    final profile = withParticipant
        ? context.select(
            (UsersCubit cubit) =>
                cubit.state.profile(userId: contentMessage.sender),
          )
        : null;

    return IgnorePointer(
      child: MessageRow(
        tokens: tokens,
        outgoing: tile.isSender,
        reserveAvatar: withParticipant,
        avatar: profile != null
            ? UserAvatar(profile: profile, size: tokens.avatarSize)
            : null,
        senderName: profile?.displayName,
        child: LayoutBuilder(
          builder: (context, constraints) => MessageBand(
            outgoing: tile.isSender,
            bubble: _MessageContent(
              messageId: tile.messageId,
              content: contentMessage.content,
              inReplyToMessage: tile.inReplyToMessage,
              isSender: tile.isSender,
              senderId: contentMessage.sender,
              mentions: tile.mentions,
              ownUserId: tile.ownUserId,
              isHidden: isHidden,
              enableSelection: false,
              maxWidth: constraints.maxWidth,
            ),
            stamp: tile._stamp(context, showsTime: true, isPrimary: true),
            affordance: null,
            reactions: tile.reactions,
            ownUserId: tile.ownUserId,
            onTapReaction: (_) {},
          ),
        ),
      ),
    );
  }
}

/// How far an own message got, as the stamp reports it. A hidden message
/// reports nothing: its delivery is not the reader's business. Neither does a
/// deleted one: there is no longer a message to have arrived.
MessageDeliveryStatus? _deliveryStatus(
  UiMessageStatus status, {
  required bool readReceipts,
}) => switch (status) {
  UiMessageStatus.sending => MessageDeliveryStatus.sending,
  UiMessageStatus.sent => MessageDeliveryStatus.sent,
  UiMessageStatus.delivered => MessageDeliveryStatus.delivered,
  UiMessageStatus.read =>
    readReceipts ? MessageDeliveryStatus.read : MessageDeliveryStatus.delivered,
  UiMessageStatus.error => MessageDeliveryStatus.failed,
  UiMessageStatus.hidden || UiMessageStatus.deleted => null,
};

/// The stamp under a message bubble: the time it was sent, and how far it got.
///
/// A null [timestamp] leaves the stamp to the delivery state and the edited
/// marker, and costs the row its live clock along with the time.
class _MessageStamp extends StatelessWidget {
  const _MessageStamp({
    required this.timestamp,
    required this.alignEnd,
    required this.status,
    required this.statusLabel,
    required this.editedLabel,
  });

  final DateTime? timestamp;
  final bool alignEnd;
  final MessageDeliveryStatus? status;
  final String? statusLabel;
  final String? editedLabel;

  @override
  Widget build(BuildContext context) {
    MessageMeta meta(String? label) => MessageMeta(
      timestamp: label,
      alignEnd: alignEnd,
      status: status,
      statusLabel: statusLabel,
      editedLabel: editedLabel,
    );

    final at = timestamp;
    if (at == null) return meta(null);

    return MessageTimestamp(timestamp: at, builder: (_, label) => meta(label));
  }
}

/// The bubble and everything that acts on it: selection, the context menus,
/// swipe-to-reply, the hover affordances, and the reaction chips.
class _MessageView extends HookWidget {
  const _MessageView({
    required this.stamp,
    required this.messageId,
    required this.contentMessage,
    required this.inReplyToMessage,
    required this.isSender,
    required this.status,
    required this.reactions,
    required this.mentions,
    required this.ownUserId,
    required this.timestamp,
    required this.showsTime,
    required this.bubbleKey,
    required this.detailsPreview,
  });

  /// The stamp under the bubble, or null on a row that carries none.
  final Widget? stamp;

  final MessageId messageId;
  final UiContentMessage contentMessage;
  final UiInReplyToMessage? inReplyToMessage;
  final bool isSender;
  final UiMessageStatus status;
  final List<UiReaction> reactions;
  final List<UiUserId> mentions;
  final UiUserId ownUserId;
  final DateTime timestamp;

  /// Whether the row already carries the time under the bubble, in which case
  /// the hover label has nothing left to tell the reader.
  final bool showsTime;

  /// Keys the bubble for everything that has to find it: the menus that anchor
  /// on it, and the time reveal around the row.
  final GlobalKey bubbleKey;

  /// The message as the message details show it.
  final Widget Function({required bool isHidden}) detailsPreview;

  @override
  Widget build(BuildContext context) {
    final isRevealed = useState(false);
    // Where the last right-click landed, kept only so the reaction bar raised
    // from the context menu opens at the pointer rather than on the bubble.
    final cursorPosition = useRef<Offset?>(null);
    final reactButtonKey = useMemoized(() => GlobalKey());
    final isDetached = useState(false);
    // A ValueNotifier (not useState) so hover changes rebuild only the hover
    // affordance via a ValueListenableBuilder, not the whole message tile (and
    // its reaction chips, which re-measure on every build).
    final isHovered = useMemoized(() => ValueNotifier(false));
    useEffect(() {
      return isHovered.dispose;
    }, [isHovered]);

    final platform = Theme.of(context).platform;
    final isMobilePlatform =
        platform == TargetPlatform.android || platform == TargetPlatform.iOS;
    final isDesktopPlatform =
        platform == TargetPlatform.macOS ||
        platform == TargetPlatform.linux ||
        platform == TargetPlatform.windows;

    // Persisted default skin tone applied to reactions and the picker.
    final skinToneIndex = context.select(
      (UserSettingsCubit cubit) => cubit.state.defaultEmojiSkinTone,
    );
    final skinTone = EmojiSkinVariation
        .values[skinToneIndex.clamp(0, EmojiSkinVariation.values.length - 1)];

    final isDeleted = contentMessage.content.isDeleted;
    final isSent = status != .error && status != .sending;
    final isReplyable = !isDeleted && isSent;
    final isHidden = status == UiMessageStatus.hidden && !isRevealed.value;

    return _MessageShell(
      stamp: stamp,
      contentMessage: contentMessage,
      inReplyToMessage: inReplyToMessage,
      mentions: mentions,
      isSender: isSender,
      commands: _MessageCommands(
        context: context,
        messageId: messageId,
        reactions: reactions,
        ownUserId: ownUserId,
        skinTone: skinTone,
        isMobilePlatform: isMobilePlatform,
        bubbleKey: bubbleKey,
        cursorPosition: cursorPosition,
        detailsPreview: () => detailsPreview(isHidden: isHidden),
      ),
      isDeleted: isDeleted,
      isHidden: isHidden,
      isReplyable: isReplyable,
      isSent: isSent,
      isMobilePlatform: isMobilePlatform,
      isDesktopPlatform: isDesktopPlatform,
      isRevealed: isRevealed,
      isDetached: isDetached,
      isHovered: isHovered,
      reactButtonKey: reactButtonKey,
      timestamp: timestamp,
      showsTime: showsTime,
    );
  }
}

/// The bubble with everything that acts on it hung around it.
///
/// Split from [_MessageView] so the hooks stay at the top of the subtree and
/// the layout below reads as plain widget code.
class _MessageShell extends StatelessWidget {
  const _MessageShell({
    required this.stamp,
    required this.contentMessage,
    required this.inReplyToMessage,
    required this.mentions,
    required this.isSender,
    required this.commands,
    required this.isDeleted,
    required this.isHidden,
    required this.isReplyable,
    required this.isSent,
    required this.isMobilePlatform,
    required this.isDesktopPlatform,
    required this.isRevealed,
    required this.isDetached,
    required this.isHovered,
    required this.reactButtonKey,
    required this.timestamp,
    required this.showsTime,
  });

  /// See [_MessageView.stamp].
  final Widget? stamp;

  final UiContentMessage contentMessage;
  final UiInReplyToMessage? inReplyToMessage;
  final List<UiUserId> mentions;
  final bool isSender;
  final _MessageCommands commands;
  final bool isDeleted;
  final bool isHidden;
  final bool isReplyable;
  final bool isSent;
  final bool isMobilePlatform;
  final bool isDesktopPlatform;
  final ValueNotifier<bool> isRevealed;
  final ValueNotifier<bool> isDetached;
  final ValueNotifier<bool> isHovered;
  final GlobalKey reactButtonKey;

  final DateTime timestamp;

  /// See [_MessageView.showsTime].
  final bool showsTime;

  /// Reveal-on-hover buttons.
  static const HoverActionTokens _hoverTokens = HoverActionTokens.standard;

  bool get _withHoverActions => !isMobilePlatform && isReplyable;

  /// Always reserve the space for hover buttons on non-mobile platforms
  /// independently of the status of the message.
  double get _hoverSlot =>
      isMobilePlatform ? 0.0 : 2 * (_hoverTokens.size + _hoverTokens.gap);

  @override
  Widget build(BuildContext context) {
    final actions = _messageActions(
      context,
      commands: commands,
      content: contentMessage.content,
      editableUntil: contentMessage.editableUntil,
      isSender: isSender,
      isDeleted: isDeleted,
      isReplyable: isReplyable,
      isSent: isSent,
    );

    return LayoutBuilder(
      builder: (_, constraints) {
        // The row's column already stops short of the far edge. The hover
        // buttons share it with the bubble, so they come off it first.
        final bubbleMaxWidth = constraints.maxWidth - _hoverSlot;
        return isMobilePlatform
            ? _mobileTile(context, actions, bubbleMaxWidth)
            : _desktopTile(context, actions, bubbleMaxWidth);
      },
    );
  }

  Widget _mobileTile(
    BuildContext context,
    List<MessageAction> actions,
    double bubbleMaxWidth,
  ) {
    final tile = _spanRow(
      _unit(
        context,
        bubbleMaxWidth: bubbleMaxWidth,
        onLongPress: actions.isEmpty
            ? null
            : () => _openMobileActions(
                context,
                actions: actions,
                overlayContent: _content(
                  bubbleMaxWidth: bubbleMaxWidth,
                  enableSelection: false,
                ),
              ),
        onSecondaryTapDown: null,
        enableSelection: false,
        detached: isDetached.value,
      ),
    );
    return isReplyable
        ? SwipeToReplyScope(onReply: commands.reply, child: tile)
        : tile;
  }

  Widget _desktopTile(
    BuildContext context,
    List<MessageAction> actions,
    double bubbleMaxWidth,
  ) {
    return MouseRegion(
      onEnter: (_) => isHovered.value = true,
      onExit: (_) => isHovered.value = false,
      child: _spanRow(
        _unit(
          context,
          bubbleMaxWidth: bubbleMaxWidth,
          onLongPress: null,
          onSecondaryTapDown: actions.isEmpty
              ? null
              : (details) => _openContextMenu(context, details, actions),
          enableSelection: isDesktopPlatform,
          detached: false,
          // Always hung on a desktop row: a message nobody can reply to still
          // answers for its time.
          affordance: _hoverAffordance(context),
        ),
      ),
    );
  }

  void _openContextMenu(
    BuildContext context,
    TapDownDetails details,
    List<MessageAction> actions,
  ) {
    final position = details.globalPosition;
    commands.cursorPosition.value = position;
    unawaited(
      showOverlayMenu(
        context: context,
        // The pointer keeps the menu off its own tip horizontally, and the
        // popup's own anchor gap carries the vertical clearance.
        anchor: Rect.fromLTWH(position.dx + S.s8, position.dy, 0, 0),
        items: _contextMenuItems(
          context,
          commands: commands,
          actions: actions,
          isReplyable: isReplyable,
        ),
        // The menu opens at the pointer, so it has no trigger to slide out of.
        slideDistance: 0,
      ),
    );
  }

  Widget _content({
    required double bubbleMaxWidth,
    required bool enableSelection,
  }) => _MessageContent(
    messageId: commands.messageId,
    content: contentMessage.content,
    inReplyToMessage: inReplyToMessage,
    isSender: isSender,
    senderId: contentMessage.sender,
    mentions: mentions,
    ownUserId: commands.ownUserId,
    isHidden: isHidden,
    enableSelection: enableSelection,
    maxWidth: bubbleMaxWidth,
  );

  /// The bubble, its reaction chips, the stamp under it, the gestures on it,
  /// and the hover buttons beside it -- everything that has to line up with
  /// the bubble's own box.
  Widget _unit(
    BuildContext context, {
    required double bubbleMaxWidth,
    required VoidCallback? onLongPress,
    required GestureTapDownCallback? onSecondaryTapDown,
    required bool enableSelection,
    required bool detached,
    Widget? affordance,
  }) {
    Widget bubble = KeyedSubtree(
      key: commands.bubbleKey,
      child: _content(
        bubbleMaxWidth: bubbleMaxWidth,
        enableSelection: enableSelection,
      ),
    );
    // Mobile: double-tap a message to react. Only wrap the bubble (not the
    // reaction chips), otherwise it will delay other taps.
    if (isMobilePlatform && isReplyable) {
      bubble = GestureDetector(
        onDoubleTap: () {
          AppHaptics.confirm();
          commands.openReactionMenu();
        },
        child: bubble,
      );
    }
    if (!enableSelection && isReplyable) {
      bubble = SwipeToReplyBubble(
        icon: AppIcon.cornerLeft(
          size: S.s16,
          color: SemanticPalette.of(context).text.secondary,
        ),
        child: bubble,
      );
    }
    final band = MessageBand(
      outgoing: isSender,
      bubble: bubble,
      stamp: stamp,
      affordance: affordance,
      reactions: commands.reactions,
      ownUserId: commands.ownUserId,
      onTapReaction: commands.showReactors,
    );

    return MouseRegion(
      cursor: SystemMouseCursors.basic,
      child: AnimatedOpacity(
        opacity: detached ? Alpha.a0 : Alpha.a100,
        duration: Effect.duration(MotionPreset.short),
        child: IgnorePointer(
          ignoring: detached,
          // Right-click: handled via raw pointer events to bypass the gesture
          // arena (won by _EagerSecondaryClickRecognizer).
          child: Listener(
            onPointerDown: onSecondaryTapDown == null
                ? null
                : (event) {
                    if (event.buttons == kSecondaryMouseButton) {
                      onSecondaryTapDown(
                        TapDownDetails(
                          globalPosition: event.position,
                          localPosition: event.localPosition,
                        ),
                      );
                    }
                  },
            // Tap and long-press: handled via the gesture arena as usual.
            child: GestureDetector(
              behavior: .deferToChild,
              onTap: isHidden ? () => isRevealed.value = true : null,
              onLongPress: onLongPress,
              child: band,
            ),
          ),
        ),
      ),
    );
  }

  /// Spreads [child] over the row's whole content column while keeping it
  /// hugged to its own side, so hovering or swiping beside the bubble still
  /// reaches the message.
  Widget _spanRow(Widget child) => Align(
    alignment: isSender ? Alignment.centerRight : Alignment.centerLeft,
    child: child,
  );

  /// What the pointer raises beside the bubble: react stays adjacent to it,
  /// reply sits on the outer edge, and the message's time hangs off the end of
  /// the two.
  ///
  /// A message nobody can reply to -- deleted, or failed on the way out --
  /// drops the buttons and keeps the time, which is the only way its time is
  /// reachable on a desktop.
  Widget _hoverAffordance(BuildContext context) {
    const tokens = _hoverTokens;
    final bubbleFill = MessageBubble.fillOf(context, isSelf: isSender);
    final withButtons = _withHoverActions;

    return Padding(
      // Only the gap to the bubble: the band centers the buttons on the bubble
      // itself, and the time carries its own clearance.
      padding: EdgeInsets.only(
        left: !isSender && withButtons ? tokens.gap : S.s0,
        right: isSender && withButtons ? tokens.gap : S.s0,
      ),
      child: ValueListenableBuilder<bool>(
        valueListenable: isHovered,
        builder: (context, hovered, _) {
          // The time keeps its own clearance from the buttons, so it sits
          // outside their row rather than inside its spacing.
          final time = MessageHoverTime(
            timestamp: timestamp,
            hovered: hovered,
            isSelf: isSender,
            enabled: !showsTime,
          );
          if (!withButtons) return time;

          final react = HoverAction(
            key: reactButtonKey,
            tokens: tokens,
            icon: AppIconType.smilePlus,
            fill: bubbleFill,
            revealed: hovered,
            onPressed: () => commands.openReactionMenu(anchor: reactButtonKey),
          );
          final reply = HoverAction(
            tokens: tokens,
            icon: AppIconType.cornerLeft,
            fill: bubbleFill,
            revealed: hovered,
            onPressed: commands.reply,
          );
          final buttons = Row(
            mainAxisSize: .min,
            spacing: tokens.gap,
            children: isSender ? [reply, react] : [react, reply],
          );
          return Row(
            mainAxisSize: .min,
            children: isSender ? [time, buttons] : [buttons, time],
          );
        },
      ),
    );
  }

  void _openMobileActions(
    BuildContext context, {
    required List<MessageAction> actions,
    required Widget overlayContent,
  }) {
    final anchorRect = commands.bubbleRect();
    if (anchorRect == null) return;
    AppHaptics.menuOpen();
    isDetached.value = true;
    final future = showMobileMessageActions(
      context: context,
      anchorRect: anchorRect,
      actions: actions,
      messageContent: overlayContent,
      alignEnd: isSender,
      reactionSkinTone: commands.skinTone,
      onReact: isReplyable ? commands.sendReaction : null,
      onReactMore: isReplyable
          ? () => unawaited(commands.openFullEmojiPicker())
          : null,
    );
    unawaited(future.whenComplete(() => isDetached.value = false));
  }
}

/// Everything a message tile can do, bound to one message.
///
/// The tile hands these to the gestures, the menus, and the hover buttons
/// alike, so a reply raised from a swipe and one raised from the context menu
/// go through the same call.
class _MessageCommands {
  _MessageCommands({
    required this.context,
    required this.messageId,
    required this.reactions,
    required this.ownUserId,
    required this.skinTone,
    required this.isMobilePlatform,
    required this.bubbleKey,
    required this.cursorPosition,
    required this.detailsPreview,
  });

  final BuildContext context;
  final MessageId messageId;
  final List<UiReaction> reactions;
  final UiUserId ownUserId;
  final EmojiSkinVariation skinTone;
  final bool isMobilePlatform;
  final GlobalKey bubbleKey;

  /// Where the last right-click landed, so a reaction bar raised from the
  /// context menu opens at the pointer.
  final ObjectRef<Offset?> cursorPosition;

  final Widget Function() detailsPreview;

  Rect? bubbleRect() => _globalRectOf(bubbleKey);

  static Rect? _globalRectOf(GlobalKey key) {
    final renderObject = key.currentContext?.findRenderObject();
    if (renderObject is! RenderBox || !renderObject.hasSize) return null;
    return renderObject.localToGlobal(Offset.zero) & renderObject.size;
  }

  void reply() {
    context.read<ChatDetailsCubit>().replyToMessage(messageId: messageId);
  }

  void edit() {
    context.read<ChatDetailsCubit>().editMessage(messageId: messageId);
  }

  void showDetails() {
    showMessageDetails(
      context,
      messageId: messageId,
      preview: detailsPreview(),
    );
  }

  void sendReaction(String emoji) {
    // May run after the reaction overlay's exit transition.
    if (!context.mounted) return;
    context.read<ChatDetailsCubit>().sendReaction(
      messageId: messageId,
      emoji: emoji,
    );
  }

  Future<void> openFullEmojiPicker() async {
    // Capture the cubit before the await so the picker can persist tone
    // changes.
    final settings = context.read<UserSettingsCubit>();
    void onSkinToneChanged(EmojiSkinVariation tone) {
      unawaited(settings.setDefaultEmojiSkinTone(value: tone.index));
    }

    final emoji = isMobilePlatform
        ? await showEmojiPickerSheet(
            context: context,
            initialSkinTone: skinTone,
            onSkinToneChanged: onSkinToneChanged,
          )
        : await showEmojiPickerPopover(
            context: context,
            initialSkinTone: skinTone,
            onSkinToneChanged: onSkinToneChanged,
          );
    if (emoji != null && context.mounted) {
      sendReaction(emoji);
    }
  }

  /// Anchors the bar to whatever raised it so it opens centered above it: the
  /// hover react button, else the right-click point, else the bubble as a last
  /// resort (a mobile double-tap raises no anchor of its own).
  void openReactionMenu({GlobalKey? anchor}) {
    final cursor = cursorPosition.value;
    final anchorRect =
        (anchor != null ? _globalRectOf(anchor) : null) ??
        (cursor != null ? cursor & Size.zero : null) ??
        bubbleRect();
    if (anchorRect == null) return;
    unawaited(
      showQuickReactionMenu(
        context: context,
        anchorRect: anchorRect,
        skinTone: skinTone,
        onReact: sendReaction,
        onMore: () => unawaited(openFullEmojiPicker()),
      ),
    );
  }

  void showReactors(String? tappedEmoji) {
    final chatDetailsCubit = context.read<ChatDetailsCubit>();
    unawaited(
      showWhoReactedSheet(
        context: context,
        reactions: reactions,
        ownUserId: ownUserId,
        initialEmoji: tappedEmoji,
        onRemove: (emoji) =>
            chatDetailsCubit.deleteReaction(messageId: messageId, emoji: emoji),
      ),
    );
  }
}

const double _menuIconSize = 16;

List<MessageAction> _messageActions(
  BuildContext context, {
  required _MessageCommands commands,
  required UiMimiContent content,
  required DateTime? editableUntil,
  required bool isSender,
  required bool isDeleted,
  required bool isReplyable,
  required bool isSent,
}) {
  final loc = AppLocalizations.of(context);
  final palette = SemanticPalette.of(context);
  final plainBody = content.plainBody?.trim();
  final attachments = content.attachments;
  final messageId = commands.messageId;
  final now = AppClock.maybeOf(context)?.value ?? DateTime.now();
  final isEditable = editableUntil != null && now.isBefore(editableUntil);

  return [
    if (isReplyable)
      MessageAction(
        label: loc.messageContextMenu_reply,
        leading: const AppIcon.cornerLeft(size: _menuIconSize),
        onSelected: commands.reply,
      ),
    if (plainBody != null && plainBody.isNotEmpty)
      MessageAction(
        label: loc.messageContextMenu_copy,
        leading: const AppIcon.copy(size: _menuIconSize),
        onSelected: () => Clipboard.setData(ClipboardData(text: plainBody)),
      ),
    if (isSender && isEditable)
      MessageAction(
        label: loc.messageContextMenu_edit,
        leading: const AppIcon.pencil(size: _menuIconSize),
        onSelected: commands.edit,
      ),
    if (isReplyable)
      MessageAction(
        label: loc.messageContextMenu_info,
        leading: const AppIcon.info(size: _menuIconSize),
        onSelected: commands.showDetails,
      ),
    MessageAction(
      label: loc.messageContextMenu_delete,
      leading: AppIcon.trash(
        size: _menuIconSize,
        color: palette.function.danger,
      ),
      isDestructive: true,
      insertSeparatorBefore: !isDeleted,
      onSelected: () {
        // In Notes to self, deleting for me already removes it everywhere.
        final isSelfChat =
            context.read<ChatDetailsCubit>().state.chat?.isSelfChat ?? false;
        if (isSender && isSent && !isDeleted && !isSelfChat) {
          _showDeleteMessageDialog(context: context, messageId: messageId);
        } else {
          showDeleteForMeDialog(context: context, messageId: messageId);
        }
      },
    ),
    if (attachments.isNotEmpty && !Platform.isIOS)
      MessageAction(
        label: loc.messageContextMenu_save,
        leading: const AppIcon.download(size: _menuIconSize),
        onSelected: () => unawaited(saveAttachment(context, attachments.first)),
      ),
    if (attachments.isNotEmpty && Platform.isIOS)
      MessageAction(
        label: loc.messageContextMenu_share,
        leading: const AppIcon.share(size: _menuIconSize),
        onSelected: () => unawaited(shareAttachments(context, attachments)),
      ),
  ];
}

List<MenuItem> _contextMenuItems(
  BuildContext context, {
  required _MessageCommands commands,
  required List<MessageAction> actions,
  required bool isReplyable,
}) {
  final loc = AppLocalizations.of(context);
  final items = <MenuItem>[
    if (isReplyable)
      MenuItem(
        label: loc.messageList_reactions_react,
        leading: const AppIcon.smilePlus(size: _menuIconSize),
        onPressed: commands.openReactionMenu,
      ),
  ];
  for (final action in actions) {
    if (action.insertSeparatorBefore) {
      items.add(const MenuItem.separator());
    }
    items.add(
      MenuItem(
        label: action.label,
        leading: action.leading,
        onPressed: action.onSelected,
        destructive: action.isDestructive,
      ),
    );
  }
  return items;
}

/// The bubble itself: the shape from [MessageBubble], the blocks inside it, and
/// the jump highlight that flashes around it.
class _MessageContent extends StatelessWidget {
  const _MessageContent({
    required this.messageId,
    required this.content,
    required this.inReplyToMessage,
    required this.isSender,
    required this.senderId,
    required this.mentions,
    required this.ownUserId,
    required this.isHidden,
    required this.enableSelection,
    required this.maxWidth,
  });

  final MessageId messageId;
  final UiMimiContent content;
  final UiInReplyToMessage? inReplyToMessage;
  final bool isSender;
  final UiUserId senderId;
  final List<UiUserId> mentions;
  final UiUserId ownUserId;
  final bool isHidden;
  final bool enableSelection;

  /// Widest the bubble may get. Applied to the content rather than to the
  /// bubble, so the bubble hugs what it carries and the reaction chips and
  /// hover buttons can line up with its edge.
  final double maxWidth;

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);

    if (content.isDeleted) {
      return MessageBubble(
        isSelf: isSender,
        variant: MessageBubbleVariant.outlined,
        child: _capped(
          MessageBubbleTokens.padding,
          _placeholder(context, _deletedBy(context, loc)),
        ),
      );
    }

    if (isHidden) {
      return _highlighted(
        context,
        MessageBubble(
          isSelf: isSender,
          child: _capped(
            MessageBubbleTokens.padding,
            _placeholder(
              context,
              DeviceType.isDesktop
                  ? loc.textMessage_hiddenPlaceholder_desktop
                  : loc.textMessage_hiddenPlaceholder,
            ),
          ),
        ),
      );
    }

    final inReplyTo = inReplyToMessage;
    final blocks = [
      for (final inner in content.content?.elements ?? [])
        buildBlockElement(
          context,
          inner.element,
          isSender,
          mentions: mentions,
          ownUserId: ownUserId,
        ),
    ];

    // An emoji-only body stands on the conversation without a bubble under it,
    // which also means without a jump highlight around it.
    if (inReplyTo == null &&
        content.linkPreview == null &&
        isJumboEmojiMessage(content)) {
      return MessageBubble(
        isSelf: isSender,
        variant: MessageBubbleVariant.naked,
        child: _capped(
          MessageBubbleTokens.padding,
          _selectable(_text(blocks, jumbo: true)),
        ),
      );
    }

    final attachment = content.attachments.firstOrNull;
    final imageMetadata = attachment?.imageMetadata;
    final hasMedia = attachment != null && imageMetadata != null;
    final linkPreview = content.linkPreview;
    final linkData = linkPreview?.toData();
    final linkBanner = linkData != null && linkPreviewLeadsWithBanner(linkData);
    final hasText = blocks.isNotEmpty;
    // A picture, a banner or the link divider runs to the bubble's edge, so
    // the blocks beside it carry the inset the bubble would otherwise apply to
    // all of them.
    final bleeds = hasMedia || linkBanner;
    final edgeToEdge = bleeds || linkPreview != null;
    final padding = edgeToEdge ? EdgeInsets.zero : MessageBubbleTokens.padding;
    Widget inset(Widget child) => edgeToEdge
        ? Padding(padding: MessageBubbleTokens.padding, child: child)
        : child;

    // Stacked blocks only share a width where they can be measured. A picture
    // or banner sizes itself against the available width and exposes none.
    final stretched = (inReplyTo != null || linkPreview != null) && !bleeds;

    // A picture drives the width of its bubble, so a quote or caption beside
    // it wraps to the picture instead of widening the bubble past it. A small
    // one leaves room for them.
    final mediaIsThumbnail =
        hasMedia &&
        MediaMessage.isThumbnail(
          naturalWidth: imageMetadata.width.toDouble(),
          naturalHeight: imageMetadata.height.toDouble(),
        );
    final mediaWidth = hasMedia && !linkBanner
        ? math.min(
            maxWidth,
            math.max(
              MediaMessageTokens.minScaleWidth,
              MediaMessage.frameWidth(
                naturalWidth: imageMetadata.width.toDouble(),
                naturalHeight: imageMetadata.height.toDouble(),
                maxWidth: maxWidth,
              ),
            ),
          )
        : null;
    // Alone in the bubble, the picture keeps its own frame.
    final mediaAlone =
        hasMedia && inReplyTo == null && linkPreview == null && !hasText;

    // The quote already leaves its inset below it. A picture or banner in
    // between starts a fresh run.
    const p = MessageBubbleTokens.padding;
    final linkTop = inReplyTo != null && !bleeds ? S.s0 : p.top;
    final linkCard = linkPreview != null && linkData != null
        ? _link(
            context,
            linkPreview,
            linkData,
            padding: EdgeInsets.fromLTRB(
              p.left,
              linkTop,
              p.right,
              hasText ? S.s8 : p.bottom,
            ),
          )
        : null;

    return _highlighted(
      context,
      MessageBubble(
        isSelf: isSender,
        padding: padding,
        intrinsicWidth: stretched,
        child: _capped(
          padding,
          _sized(
            mediaAlone ? null : mediaWidth,
            Column(
              mainAxisSize: .min,
              crossAxisAlignment:
                  stretched || (mediaWidth != null && !mediaAlone)
                  ? .stretch
                  : .start,
              spacing: edgeToEdge ? S.s0 : S.s8,
              children: [
                if (inReplyTo != null) inset(_reply(context, inReplyTo)),
                if (hasMedia)
                  SelectionContainer.disabled(
                    child: _centered(
                      mediaIsThumbnail && !mediaAlone,
                      _media(
                        context,
                        attachment,
                        imageMetadata,
                        square: !mediaAlone,
                      ),
                    ),
                  ),
                if (attachment != null && imageMetadata == null)
                  inset(
                    SelectionContainer.disabled(
                      child: _file(context, attachment),
                    ),
                  ),
                if (linkCard != null)
                  SelectionContainer.disabled(
                    // Only the banner takes the full width, so a picture above
                    // it keeps its own size.
                    child: linkBanner
                        ? SizedBox(width: double.infinity, child: linkCard)
                        : linkCard,
                  ),
                if (linkPreview != null && hasText)
                  SizedBox(
                    width: double.infinity,
                    height: LinkPreviewTokens.dividerWidth,
                    child: ColoredBox(
                      color: LinkPreview.dividerColorOf(context),
                    ),
                  ),
                if (hasText) inset(_selectable(_text(blocks, jumbo: false))),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _sized(double? width, Widget child) =>
      width == null ? child : SizedBox(width: width, child: child);

  Widget _centered(bool centered, Widget child) =>
      centered ? Center(child: child) : child;

  /// Caps the content rather than the bubble, so the bubble still hugs what it
  /// carries once the text wraps.
  Widget _capped(EdgeInsets padding, Widget child) => ConstrainedBox(
    constraints: BoxConstraints(
      maxWidth: (maxWidth - padding.horizontal).clamp(0.0, double.infinity),
    ),
    child: child,
  );

  Widget _highlighted(BuildContext context, Widget bubble) => JumpHighlight(
    id: messageId,
    borderRadius: BorderRadius.circular(MessageBubbleTokens.radius),
    baseColor: MessageBubble.fillOf(context, isSelf: isSender),
    child: bubble,
  );

  Widget _text(List<Widget> blocks, {required bool jumbo}) =>
      MessageText(isSelf: isSender, blocks: blocks, jumbo: jumbo);

  Widget _placeholder(BuildContext context, String text) =>
      SelectionContainer.disabled(
        child: Text(text, style: MessageText.placeholderStyleOf(context)),
      );

  Widget _selectable(Widget child) {
    if (!enableSelection) return SelectionContainer.disabled(child: child);
    return RawGestureDetector(
      // Prevents SelectableRegion from selecting words on right-click.
      gestures: {
        _EagerSecondaryClickRecognizer:
            GestureRecognizerFactoryWithHandlers<
              _EagerSecondaryClickRecognizer
            >(_EagerSecondaryClickRecognizer.new, (_) {}),
      },
      child: SelectableRegion(
        selectionControls: emptyTextSelectionControls,
        contextMenuBuilder: (context, _) => const SizedBox.shrink(),
        child: child,
      ),
    );
  }

  String _deletedBy(BuildContext context, AppLocalizations loc) {
    if (isSender) return loc.textMessage_deletedBySelf;
    return loc.textMessage_deletedByOther(
      context
          .select((UsersCubit cubit) => cubit.state.profile(userId: senderId))
          .displayName,
    );
  }

  Widget _reply(BuildContext context, UiInReplyToMessage inReplyTo) {
    final quote = quotedMessage(context, inReplyTo);
    final target = switch (inReplyTo) {
      UiInReplyToMessage_Resolved(:final messageId, :final mimiContent)
          when !mimiContent.isDeleted =>
        messageId,
      _ => null,
    };

    return ReplyBlock(
      preview: quote.preview,
      senderName: quote.senderName,
      fill: SemanticPalette.of(context).fill.secondary,
      showJumpIndicator: target != null,
      thumbnail: quotedThumbnail(context, inReplyTo),
      onTap: target == null
          ? null
          : () => context.read<MessageListCubit>().jumpToMessage(
              messageId: target,
            ),
    );
  }

  /// The card, nested in the bubble. A banner bleeds to the bubble's edges and
  /// [padding] insets the rest.
  Widget _link(
    BuildContext context,
    UiLinkPreview preview,
    LinkPreviewData data, {
    required EdgeInsets padding,
  }) {
    final image = preview.image;
    final metadata = image?.attachment.imageMetadata;
    return LinkPreview(
      url: preview.card.url,
      data: data,
      isSelf: isSender,
      nested: true,
      nestedPadding: padding,
      imageBuilder: image == null || metadata == null
          ? null
          : (fit) => AttachmentImage(
              attachment: image.attachment,
              imageMetadata: metadata,
              isSender: isSender,
              fit: fit,
              // Nothing the user attached, so no upload to watch or cancel.
              showTransfer: false,
            ),
      onTap: () {
        final uri = Uri.tryParse(preview.card.url);
        if (uri == null) return;
        unawaited(openMessageLink(context, uri, preview.card.url));
      },
    );
  }

  Widget _file(BuildContext context, UiAttachment attachment) {
    final message = SemanticPalette.of(context).message;
    return AttachmentFile(
      attachment: attachment,
      isSender: isSender,
      color: isSender ? message.selfText : message.otherText,
    );
  }

  Widget _media(
    BuildContext context,
    UiAttachment attachment,
    UiImageMetadata metadata, {
    required bool square,
  }) {
    return Hero(
      tag: imageViewerHeroTag(attachment),
      transitionOnUserGestures: true,
      child: MediaMessage.builder(
        naturalWidth: metadata.width.toDouble(),
        naturalHeight: metadata.height.toDouble(),
        isSelf: isSender,
        square: square,
        // The attachment drives its own frames -- an animated picture steps
        // them one by one -- and takes the fit the chosen branch needs.
        builder: (fit) => AttachmentImage(
          attachment: attachment,
          imageMetadata: metadata,
          isSender: isSender,
          fit: fit,
          onTap: (thumbnail) {
            FocusScope.of(context).unfocus();
            Navigator.of(context).push(
              imageViewerRoute(
                attachment: attachment,
                metadata: metadata,
                thumbnail: thumbnail,
              ),
            );
          },
        ),
      ),
    );
  }
}

void _showDeleteMessageDialog({
  required BuildContext context,
  required MessageId messageId,
}) {
  final loc = AppLocalizations.of(context);
  final cubit = context.read<ChatDetailsCubit>();

  showAdaptiveModal(
    context: context,
    builder: (modalContext) => AdaptiveDialogContent(
      title: loc.deleteMessageDialog_title,
      description: loc.deleteMessageDialog_description,
      primaryActionText: loc.deleteMessageDialog_forEveryone,
      onPrimaryAction: (_) {
        AppHaptics.destructive();
        cubit.deleteMessage(
          messageId: messageId,
          deleteMode: DeleteMode.forEveryone,
        );
      },
      primaryType: ButtonType.secondary,
      primaryTone: ButtonTone.danger,
      secondaryActionText: loc.deleteMessageDialog_forMe,
      onSecondaryAction: (_) {
        AppHaptics.destructive();
        cubit.deleteMessage(messageId: messageId, deleteMode: DeleteMode.forMe);
      },
      secondaryType: ButtonType.secondary,
      secondaryTone: ButtonTone.danger,
    ),
  );
}

/// Immediately wins the gesture arena for secondary (right) mouse button
/// clicks, preventing [SelectableRegion] from selecting words on right-click.
/// Ignores primary button events so text selection via left-click still works.
class _EagerSecondaryClickRecognizer extends EagerGestureRecognizer {
  @override
  bool isPointerAllowed(PointerDownEvent event) {
    return event.buttons == kSecondaryMouseButton;
  }
}
