// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:air/core/core.dart';
import 'package:air/ds/components/button/button.dart';
import 'package:air/ds/components/counter/counter.dart';
import 'package:air/ds/components/counter/counter_tokens.dart';
import 'package:air/ds/components/menu/menu.dart';
import 'package:air/ds/components/panel/panel_surface.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/chat_list/chat_list.dart';
import 'package:air/ds/patterns/chat_list/chat_list_item.dart';
import 'package:air/ds/patterns/chat_list/chat_list_item_tokens.dart';
import 'package:air/ds/patterns/chat_list/chat_list_mention_marker.dart';
import 'package:air/ds/patterns/chat_list/chat_list_status_indicator.dart';
import 'package:air/ds/patterns/chat_list/chat_list_timestamp.dart';
import 'package:air/ds/patterns/chat_list/chat_list_tokens.dart';
import 'package:air/ds/patterns/message_meta/message_meta.dart';
import 'package:air/ds/patterns/popup_menu/popup_menu.dart';
import 'package:air/features/chat/chat_list_item_cubit.dart';
import 'package:air/features/chat/chats_repository.dart';
import 'package:air/features/chat/mute_chat_sheet.dart';
import 'package:air/features/chat_list/add_contact_dialog.dart';
import 'package:air/features/chat_list/doze_reminder.dart';
import 'package:air/features/chat_list/invite_sheet.dart';
import 'package:air/features/chat_list/update_reminder.dart';
import 'package:air/features/message_list/display_message_tile.dart';
import 'package:air/features/navigation/navigation_cubit.dart';
import 'package:air/features/user/avatar.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/features/user/users_cubit.dart';
import 'package:air/l10n/app_localizations.dart';
import 'package:air/platform/haptics.dart';
import 'package:air/util/time/app_clock.dart';
import 'package:air/util/time/time_labels.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_hooks/flutter_hooks.dart';

/// The chats, resolved from [ChatsRepository.watchOrder] and handed to the
/// design system's list: each row gets its own [ChatListItemCubit], and every
/// piece of localized copy is picked here.
class ChatListContent extends HookWidget {
  const ChatListContent({
    super.key,
    this.header = const SizedBox.shrink(),
    this.headerHeight = 0,
    this.onScrollOffset,
    this.scrollController,
    this.shareMode = false,
  });

  /// Pinned over the list, which scrolls behind it. It floats over a full-bleed
  /// list, so the host insets it for the status bar itself.
  final Widget header;

  /// What the first row clears, before the list's own header clearance.
  final double headerHeight;

  /// Reports the offset as the list moves, for a header that reveals its title
  /// once rows slide under it.
  final ValueChanged<double>? onScrollOffset;

  /// See [ChatList.controller].
  final ScrollController? scrollController;

  /// Whether the list asks which chat to send shared content to (instead of
  /// navigating to a chat).
  final bool shareMode;

  @override
  Widget build(BuildContext context) {
    final repository = context.read<ChatsRepository>();
    final chatIdsStream = useMemoized(() => repository.watchOrder());
    final chatIdsSnapshot = useStream(chatIdsStream);
    // Always show the current order
    final orderedChatIds = chatIdsSnapshot.data ?? repository.order;

    // If a chat turns unshareable while the picker is open it won't vanish.
    final chatIds = shareMode
        ? [
            for (final chatId in orderedChatIds)
              if (repository.getChat(chatId)?.canShareInto ?? false) chatId,
          ]
        : orderedChatIds;

    final appExpiresAt = context.select(
      (UserCubit cubit) => switch (cubit.state.versionStatus) {
        VersionStatus_ExpiresAt(field0: final expiresAt) => expiresAt,
        _ => null,
      },
    );
    final dismissedFor = context.select(
      (UserSettingsCubit cubit) => cubit.state.dismissedVersionExpiry,
    );
    final showDozeReminder = useShowDozeReminder();
    final showUpdateReminder =
        !shareMode &&
        appExpiresAt != null &&
        !(dismissedFor?.isAtSameMomentAs(appExpiresAt) ?? false);

    // Every user has the self chat, so on its own it still means no chats.
    final onlyChatId = chatIds.singleOrNull;
    final onlySelfChat =
        onlyChatId != null &&
        (repository.getChat(onlyChatId)?.isSelfChat ?? false);

    final list = ChatList(
      tokens: ChatListTokens.current,
      backgroundColor: PanelSurface.colorOf(context),
      header: header,
      headerHeight: headerHeight,
      topBanner: showUpdateReminder
          ? UpdateReminder(expiresAt: appExpiresAt)
          : !shareMode && showDozeReminder.value
          ? DozeReminder(onDismiss: () => showDozeReminder.value = false)
          : null,
      itemCount: chatIds.length + (onlySelfChat ? 1 : 0),
      itemBuilder: (context, index) {
        if (index == chatIds.length) {
          return Padding(
            padding: const EdgeInsets.symmetric(vertical: S.s24),
            child: _NoChats(shareMode: shareMode),
          );
        }
        final chatId = chatIds[index];
        final isLast = index == chatIds.length - 1;
        return BlocProvider(
          key: ValueKey(chatId),
          create: (context) => ChatListItemCubit(
            repository: context.read(),
            chatId: chatId,
            withMembers: shareMode,
          ),
          child: _ListTile(
            chatId: chatId,
            nextChatId: isLast ? null : chatIds[index + 1],
            shareMode: shareMode,
          ),
        );
      },
      cacheExtent: const ScrollCacheExtent.viewport(3),
      controller: scrollController,
      onScrollOffset: onScrollOffset,
    );

    if (chatIds.isNotEmpty) return list;

    // The frame and its header stay, so an account with no chats still opens on
    // the same screen as one with them.
    return Stack(
      children: [
        list,
        Positioned.fill(child: _NoChats(shareMode: shareMode)),
      ],
    );
  }
}

class _NoChats extends StatelessWidget {
  const _NoChats({required this.shareMode});

  /// See [ChatListContent.shareMode].
  final bool shareMode;

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final palette = SemanticPalette.of(context);
    if (shareMode) {
      return Container(
        alignment: AlignmentDirectional.center,
        padding: const EdgeInsets.symmetric(horizontal: S.s16),
        child: Text(
          loc.shareScreen_noChats,
          style: TextStyle(color: palette.text.secondary),
        ),
      );
    }

    return Center(
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: S.s32),
        child: Column(
          mainAxisSize: .min,
          children: [
            _BalancedText(
              loc.chatList_noChats,
              style: typeScale.header.m.style(color: palette.text.quaternary),
            ),
            const SizedBox(height: S.s24),
            // Each button as wide as the wider one, which makes the pair read
            // as one block. Both are primary since the two ways out weigh the
            // same.
            IntrinsicWidth(
              child: Column(
                mainAxisSize: .min,
                crossAxisAlignment: .stretch,
                spacing: S.s12,
                children: [
                  Button(
                    size: ButtonSize.current,
                    type: .primary,
                    label: loc.chatList_addContact,
                    onPressed: () => showDialog(
                      context: context,
                      builder: (context) => const AddContactDialog(),
                    ),
                  ),
                  Button(
                    size: ButtonSize.current,
                    type: .primary,
                    label: loc.chatList_inviteToAir,
                    onPressed: () => showInviteSheet(context),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Centered text at the narrowest width that keeps its natural line count.
///
/// The lines come out even, and a lone last word moves up to the line before
/// it. Flutter has no balanced wrapping of its own, which is why this measures
/// with a [TextPainter] and searches for that width.
class _BalancedText extends StatelessWidget {
  const _BalancedText(this.text, {required this.style});

  final String text;
  final TextStyle style;

  @override
  Widget build(BuildContext context) {
    final direction = Directionality.of(context);
    final scaler = MediaQuery.textScalerOf(context);
    return LayoutBuilder(
      builder: (context, constraints) {
        final maxWidth = constraints.maxWidth;
        final text = Text(this.text, style: style, textAlign: .center);
        if (maxWidth == double.infinity) return text;

        final painter = TextPainter(
          text: TextSpan(text: this.text, style: style),
          textAlign: .center,
          textDirection: direction,
          textScaler: scaler,
        );
        painter.layout(maxWidth: maxWidth);
        final lines = painter.computeLineMetrics().length;

        var low = 0.0;
        var high = maxWidth;
        // 14 halvings get within a fraction of a pixel of any screen width.
        for (var i = 0; i < 14; i++) {
          final mid = (low + high) / 2;
          painter.layout(maxWidth: mid);
          if (painter.computeLineMetrics().length <= lines) {
            high = mid;
          } else {
            low = mid;
          }
        }
        painter.dispose();

        return SizedBox(width: high, child: text);
      },
    );
  }
}

class _ListTile extends StatelessWidget {
  const _ListTile({
    required this.chatId,
    required this.nextChatId,
    required this.shareMode,
  });

  final ChatId chatId;

  /// The row below this one, null on the last row.
  final ChatId? nextChatId;

  /// See [ChatListContent.shareMode].
  final bool shareMode;

  @override
  Widget build(BuildContext context) {
    final currentChatId = context.select(
      (NavigationCubit cubit) => cubit.state.openChatId,
    );
    final isActive = !shareMode && currentChatId == chatId;

    // The last row drops its rule so the list does not end on a dangling line.
    // Only the two-pane layout keeps a selection, and there the rules above and
    // below it go too, so the selection reads as one surface.
    final hideSeparator =
        nextChatId == null ||
        (!context.breakpoint.isSmall &&
            (isActive || (!shareMode && currentChatId == nextChatId)));

    final (chat, members) = context.select(
      (ChatListItemCubit cubit) => (cubit.state.chat, cubit.state.members),
    );

    return _ChatRow(
      chat: chat,
      members: members,
      shareMode: shareMode,
      isActive: isActive,
      hideSeparator: hideSeparator,
      onTap: shareMode
          ? () => context.read<NavigationCubit>().openShareDestination(chatId)
          : () => context.read<NavigationCubit>().openChat(chatId),
      // Disable muting when in sharing mode.
      onLongPress: shareMode
          ? null
          : (position) => _openMuteMenu(context, position),
    );
  }

  void _openMuteMenu(BuildContext context, Offset position) {
    AppHaptics.menuOpen();
    unawaited(
      showOverlayMenu(
        context: context,
        anchor: Rect.fromLTWH(position.dx, position.dy, 0, 0),
        items: _muteMenuItems(context),
        // The menu opens at the pointer, so it has no trigger to slide out of.
        slideDistance: 0,
      ),
    );
  }

  List<MenuItem> _muteMenuItems(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final cubit = context.read<ChatListItemCubit>();

    if (cubit.state.chat.isMuted) {
      return [
        MenuItem(
          label: loc.chatList_contextMenu_unmute,
          leading: const AppIcon.bell(size: 16),
          onPressed: () => cubit.unmute(),
        ),
      ];
    }

    if (!DeviceType.isDesktop) {
      return [
        MenuItem(
          label: loc.chatList_contextMenu_mute,
          leading: const AppIcon.bellOff(size: 16),
          onPressed: () => showMuteChatSheet(
            context,
            onMute: ({until}) {
              if (until != null) {
                cubit.mute(until: until);
              } else {
                cubit.unmute();
              }
            },
          ),
        ),
      ];
    }

    return [
      MenuItem(
        label: loc.chatList_contextMenu_mute,
        leading: const AppIcon.bellOff(size: 16),
        subItems: [
          MenuItem(
            label: loc.muteDurationSheet_1hour,
            onPressed: () =>
                cubit.mute(until: UiChatMutedExtension.inOneHour()),
          ),
          MenuItem(
            label: loc.muteDurationSheet_8hours,
            onPressed: () =>
                cubit.mute(until: UiChatMutedExtension.inEightHours()),
          ),
          MenuItem(
            label: loc.muteDurationSheet_untilTomorrow,
            onPressed: () =>
                cubit.mute(until: UiChatMutedExtension.untilTomorrow()),
          ),
          MenuItem(
            label: loc.muteDurationSheet_untilNextMonday,
            onPressed: () =>
                cubit.mute(until: UiChatMutedExtension.untilNextMonday()),
          ),
          MenuItem(
            label: loc.muteDurationSheet_always,
            onPressed: () => cubit.mute(until: const UiChatMuted.forever()),
          ),
        ],
      ),
    ];
  }
}

/// Maps a chat onto the design system's row: it resolves the copy, picks the
/// slots, and leaves the geometry to [ChatListItem].
class _ChatRow extends StatelessWidget {
  const _ChatRow({
    required this.chat,
    required this.members,
    required this.shareMode,
    required this.isActive,
    required this.hideSeparator,
    required this.onTap,
    required this.onLongPress,
  });

  final UiChatDetails chat;
  final bool isActive;
  final bool hideSeparator;

  /// See [ChatListContent.shareMode].
  final bool shareMode;
  final List<UiUserId>? members;

  final VoidCallback onTap;
  final void Function(Offset position)? onLongPress;

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final tokens = ChatListItemTokens.current;
    final palette = SemanticPalette.of(context);

    UiUserId? ownId;
    try {
      ownId = context.select((UserCubit cubit) => cubit.state.userId);
    } on ProviderNotFoundException {
      ownId = null;
    }

    final isBlocked = chat.status == const UiChatStatus.blocked();
    final isGroup = chat.chatType is UiChatType_Group;

    final selectable = !shareMode || chat.canShareInto;

    final Widget? preview;
    if (isBlocked) {
      preview = const _BlockedPreview();
    } else if (shareMode) {
      preview = isGroup
          ? _ParticipantNames(members: members, ownClientId: ownId)
          : null;
    } else if (ownId != null) {
      preview = _LastMessage(chat: chat, ownClientId: ownId);
    } else {
      preview = null;
    }

    final lastUsed = chat.lastUsed;
    return ChatListItem(
      tokens: tokens,
      title: chat.title(loc),
      avatar: ChatAvatarView(chat: chat, size: tokens.avatarSize),
      titleIcon: chat.isMuted
          ? AppIcon.bellOff(
              size: ChatListItemTokens.titleIconSize,
              color: palette.text.tertiary,
            )
          : null,
      timestamp: shareMode || lastUsed == null
          ? null
          : _LastUpdated(lastUsed: lastUsed),
      preview: preview,
      trailing: isBlocked || ownId == null || shareMode
          ? null
          : _TrailingIndicator(ownClientId: ownId),
      isActive: isActive,
      hideSeparator: hideSeparator,
      enabled: selectable,
      onTap: onTap,
      onLongPress: chat.isSelfChat ? null : onLongPress,
    );
  }
}

/// Group members, comma separated, own name excluded.
class _ParticipantNames extends StatelessWidget {
  const _ParticipantNames({required this.members, required this.ownClientId});

  final List<UiUserId>? members;
  final UiUserId? ownClientId;

  @override
  Widget build(BuildContext context) {
    final displayNames = context.select(
      (UsersCubit cubit) => [
        for (final userId in members ?? const <UiUserId>[])
          if (userId != ownClientId) cubit.state.displayName(userId: userId),
      ].join(", "),
    );

    return Text(
      displayNames,
      style: typeScale.body.s.style(
        color: PanelSurface.textOf(context).tertiary,
      ),
      maxLines: 2,
      softWrap: true,
      overflow: .ellipsis,
    );
  }
}

/// Stands in for the preview on a blocked chat: a ban glyph inline with the
/// label, so it shares the preview's baseline and two-line reserve.
class _BlockedPreview extends StatelessWidget {
  const _BlockedPreview();

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final color = PanelSurface.textOf(context).tertiary;
    return Text.rich(
      TextSpan(
        children: [
          WidgetSpan(
            alignment: .baseline,
            baseline: .alphabetic,
            child: Padding(
              padding: const EdgeInsets.only(
                right: ChatListItemTokens.previewIconGap,
              ),
              child: AppIcon.ban(
                size: ChatListItemTokens.previewIconSize,
                color: color,
              ),
            ),
          ),
          TextSpan(text: loc.chatList_blocked),
        ],
      ),
      style: typeScale.body.s.style(color: color).copyWith(fontStyle: .italic),
    );
  }
}

class _TrailingIndicator extends StatelessWidget {
  const _TrailingIndicator({required this.ownClientId});

  final UiUserId ownClientId;

  @override
  Widget build(BuildContext context) {
    final (experimentalFeatures, readReceipts) = context.select(
      (UserSettingsCubit cubit) =>
          (cubit.state.experimentalFeaturesActive, cubit.state.readReceipts),
    );

    final (
      unreadMessages,
      unreadMentions,
      lastMessage,
      pendingCommitFailed,
    ) = context.select((ChatListItemCubit cubit) {
      final chat = cubit.state.chat;
      return (
        chat.unreadMessages,
        chat.unreadMentions,
        chat.lastMessage,
        chat.pendingCommitFailed,
      );
    });

    if (experimentalFeatures && pendingCommitFailed) {
      return const ChatListStatusIndicator(
        status: MessageDeliveryStatus.failed,
      );
    }

    if (unreadMessages > 0) {
      final counter = Counter(
        tokens: CounterTokens.current,
        count: unreadMessages,
      );
      if (unreadMentions == 0) return counter;
      return Row(
        mainAxisSize: .min,
        spacing: ChatListItemTokens.mentionMarkerGap,
        children: [
          ChatListMentionMarker(tokens: ChatListItemTokens.current),
          counter,
        ],
      );
    }

    if (lastMessage == null) return const SizedBox.shrink();

    final lastSender = switch (lastMessage.message) {
      UiMessage_Content(field0: final content) => content.sender,
      _ => null,
    };
    if (lastSender != ownClientId) return const SizedBox.shrink();

    final status = _deliveryStatus(
      lastMessage.status,
      readReceipts: readReceipts,
    );
    if (status == null) return const SizedBox.shrink();

    return ChatListStatusIndicator(status: status);
  }
}

/// Null where there is no delivery state to report. A reader with read receipts
/// off must not report back more than the setting does, so a read message stops
/// at delivered. A deleted message reports nothing at all.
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

class _LastMessage extends HookWidget {
  const _LastMessage({required this.chat, required this.ownClientId});

  final UiChatDetails chat;
  final UiUserId ownClientId;

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final textTertiary = PanelSurface.textOf(context).tertiary;
    final previewStyle = typeScale.body.s.style(color: textTertiary);
    final italicStyle = previewStyle.copyWith(fontStyle: .italic);

    final lastMessage = chat.lastMessage;
    final lastSystemMessage = switch (lastMessage?.message) {
      UiMessage_Display(field0: UiEventMessage_System(field0: final message)) =>
        message,
      _ => null,
    };
    final groupChatTitle = useRequestGroupChatTitle(lastSystemMessage);
    final lastSender = switch (lastMessage?.message) {
      UiMessage_Content(field0: final content) => content.sender,
      _ => null,
    };
    final senderDisplayName = lastSender == null
        ? null
        : context.select(
            (UsersCubit cubit) => cubit.state.displayName(userId: lastSender),
          );
    final isGroupChat = chat.chatType is UiChatType_Group;

    // === Hidden messages ===
    final isHidden = lastMessage?.status == UiMessageStatus.hidden;
    if (isHidden) {
      return Text(
        DeviceType.isDesktop
            ? loc.textMessage_hiddenPlaceholder_desktop
            : loc.textMessage_hiddenPlaceholder,
        style: italicStyle,
      );
    }

    // === Deleted messages ===
    final isDeleted = switch (lastMessage?.message) {
      UiMessage_Content(field0: final content) =>
        content.content.replaces != null && content.content.content == null,
      _ => false,
    };
    if (isDeleted) {
      return Text(loc.textMessage_deleted, style: italicStyle);
    }

    final showDraft = chat.draft?.previewText.isNotEmpty == true;

    final contentPreview = switch (lastMessage) {
      UiChatMessage(
        message: UiMessage_Content(field0: final content),
        :final mentions,
      ) =>
        content.content.plaintextPreview(
          mentions: mentions,
          nameOf: (userId) => context.select(
            (UsersCubit cubit) => cubit.state.displayName(userId: userId),
          ),
        ),
      _ => null,
    };

    // === Reactions ===
    final reaction = chat.lastReaction;
    if (!showDraft && reaction != null && contentPreview != null) {
      final reactor = reaction.reactor == ownClientId
          ? null
          : context.select(
              (UsersCubit cubit) =>
                  cubit.state.displayName(userId: reaction.reactor),
            );
      return Text(
        reactor == null
            ? loc.chatList_reactionByYou(reaction.emoji, contentPreview)
            : loc.chatList_reaction(reactor, reaction.emoji, contentPreview),
        style: previewStyle,
        maxLines: 2,
        softWrap: true,
        overflow: .ellipsis,
      );
    }

    final prefixStyle = showDraft
        ? italicStyle
        : typeScale.body.s.style(
            color: textTertiary,
            weight: Weight.emphasized,
          );

    final prefix = showDraft
        ? "${loc.chatList_draft}: "
        : switch (lastSender) {
            final sender when sender == ownClientId => "${loc.chatList_you}: ",
            final sender when sender != null && isGroupChat =>
              senderDisplayName != null ? "$senderDisplayName: " : null,
            _ => null,
          };

    final suffix = showDraft
        ? chat.draft?.plaintextPreview
        : switch (lastMessage?.message) {
            UiMessage_Content() => contentPreview,
            UiMessage_Display() when lastSystemMessage != null =>
              buildSystemMessageText(
                context,
                lastSystemMessage,
                groupChatTitle: groupChatTitle,
              ).toPlainText(),
            _ => null,
          };

    return Text.rich(
      TextSpan(
        children: [
          TextSpan(text: prefix, style: prefixStyle),
          TextSpan(text: suffix, style: previewStyle),
        ],
      ),
      maxLines: 2,
      softWrap: true,
      overflow: .ellipsis,
    );
  }
}

/// The "last activity" stamp on a row, kept current by the app clock.
class _LastUpdated extends StatelessWidget {
  const _LastUpdated({required this.lastUsed});

  final DateTime lastUsed;

  @override
  Widget build(BuildContext context) {
    // Resolved here rather than inside [format], which runs on every clock tick
    // for every live row. TimeFormats.of walks the element tree looking for an
    // SDTFScope, which is not for free. Both of these change only with the locale
    // or the platform's patterns, and either rebuilds this widget.
    final formats = TimeFormats.of(context);
    final loc = AppLocalizations.of(context);

    return LiveTime(
      format: (context, now) =>
          chatListStampLabel(lastUsed, now: now, formats: formats, loc: loc),
      builder: (context, label) => ChatListTimestamp(label: label),
    );
  }
}
