// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:async';

import 'package:air/core/core.dart';
import 'package:air/features/chat/chats_repository.dart';
import 'package:air/features/developer/chat_debug_info_view.dart';
import 'package:air/l10n/l10n.dart';
import 'package:air/features/message_list/message_list_view.dart';
import 'package:air/features/message_list/file_drop_controller.dart';
import 'package:air/features/message_list/message_composer.dart';
import 'package:air/features/message_list/scroll_to_bottom_controller.dart';
import 'package:air/features/message_list/message_list_cubit.dart';
import 'package:air/features/message_list/message_cubit.dart';
import 'package:air/features/navigation/navigation_cubit.dart';
import 'package:air/ds/foundations/foundations.dart';
import 'package:air/ds/patterns/chat_header_bar/chat_header_bar.dart';
import 'package:air/ds/patterns/chat_header_bar/chat_header_bar_tokens.dart';
import 'package:air/ds/patterns/drop_overlay/drop_overlay.dart';
import 'package:air/ds/patterns/drop_overlay/drop_overlay_tokens.dart';
import 'package:air/features/user/contact_verification.dart';
import 'package:air/features/user/user_cubit.dart';
import 'package:air/features/user/users_cubit.dart';
import 'package:air/features/user/user_settings_cubit.dart';
import 'package:air/features/user/avatar.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/rendering.dart';
import 'package:desktop_drop/desktop_drop.dart';
import 'package:flutter_bloc/flutter_bloc.dart';

import 'package:air/ds/components/button/button.dart';

import 'package:air/features/chat/chat_details_cubit.dart';
import 'package:air/features/chat/contact_request_actions.dart';
import 'package:air/features/chat_details/delete_contact_button.dart';
import 'package:air/features/chat_details/report_spam_button.dart';
import 'package:air/features/chat_details/unblock_contact_button.dart';

class ChatScreen extends StatelessWidget {
  const ChatScreen({super.key});

  @override
  Widget build(BuildContext context) {
    final chatId = context.select(
      (NavigationCubit cubit) => cubit.state.chatId,
    );

    if (chatId == null) {
      return const _EmptyChatPane();
    }

    return MultiBlocProvider(
      providers: [
        BlocProvider(
          // rebuilds the cubit when a different chat is selected
          key: ValueKey("message-list-cubit-$chatId"),
          create: (context) => ChatDetailsCubit(
            userCubit: context.read<UserCubit>(),
            userSettingsCubit: context.read<UserSettingsCubit>(),
            chatId: chatId,
            chat: context.read<ChatsRepository>().getChat(chatId),
            attachmentsRepository: context.read<AttachmentsRepository>(),
          ),
        ),
        BlocProvider(
          // rebuilds the cubit when a different chat is selected
          key: ValueKey("message-list-cubit-$chatId"),
          create: (context) => MessageListCubit(
            userCubit: context.read<UserCubit>(),
            chatId: chatId,
          ),
        ),
      ],
      child: PendingShareRedirect(
        key: ValueKey("pending-share-redirect-$chatId"),
        chatId: chatId,
        child: const ChatScreenView(),
      ),
    );
  }
}

/// Sends a pending share back to the destination picker when the chat it is
/// addressed to cannot take it.
///
/// Public only so it can be tested apart from [ChatScreen], whose cubits need
/// the Rust side.
class PendingShareRedirect extends StatefulWidget {
  const PendingShareRedirect({
    super.key,
    required this.chatId,
    required this.child,
  });

  final ChatId chatId;
  final Widget child;

  @override
  State<PendingShareRedirect> createState() => _PendingShareRedirectState();
}

class _PendingShareRedirectState extends State<PendingShareRedirect> {
  late final List<StreamSubscription<void>> _subscriptions;

  @override
  void initState() {
    super.initState();
    final repository = context.read<ChatsRepository>();
    // The order arrives with the initial load and both repository streams
    // replay on subscription.
    _subscriptions = [
      repository.watchOrder().listen((_) => _check()),
      repository.watchChat(widget.chatId).listen((_) => _check()),
      context.read<NavigationCubit>().stream.listen((_) => _check()),
    ];
  }

  void _check() {
    if (!mounted) return;
    final repository = context.read<ChatsRepository>();
    final navigationCubit = context.read<NavigationCubit>();
    final navigationState = navigationCubit.state;
    final share = navigationState.pendingShare;
    if (share == null ||
        navigationState.chatId != widget.chatId ||
        !repository.isLoaded) {
      return;
    }
    final chat = repository.getChat(widget.chatId);
    if (chat == null || !chat.canShareInto) {
      navigationCubit.openShare(share);
    }
  }

  @override
  void dispose() {
    for (final subscription in _subscriptions) {
      subscription.cancel();
    }
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}

class _EmptyChatPane extends StatelessWidget {
  const _EmptyChatPane();

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    return Center(
      child: Text(
        style: Theme.of(context).textTheme.bodyLarge
            ?.copyWith(color: SemanticPalette.of(context).text.tertiary),
        loc.chatScreen_emptyChat,
      ),
    );
  }
}

class ChatScreenView extends StatefulWidget {
  const ChatScreenView({
    super.key,
    this.createMessageCubit = MessageCubit.new,
    this.textEditingController,
  });

  final MessageCubitCreate createMessageCubit;
  final TextEditingController? textEditingController;

  @override
  State<ChatScreenView> createState() => _ChatScreenViewState();
}

class _ChatScreenViewState extends State<ChatScreenView> {
  final _scrollToBottomController = ScrollToBottomController();
  final _fileDropController = FileDropController();

  @override
  void dispose() {
    _scrollToBottomController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final chatId = context.select(
      (NavigationCubit cubit) => cubit.state.chatId,
    );
    final ownUserId = context.select((UserCubit cubit) => cubit.state.userId);
    if (chatId == null) {
      return const _EmptyChatPane();
    }

    final (
      :status,
      :blockedUserId,
      :blockedUserDisplayName,
      :isCurrentUserMember,
      :isGroupChat,
      :isConfirmed,
      :requestState,
      :canAttach,
    ) = context.select((ChatDetailsCubit cubit) {
      final chat = cubit.state.chat;
      final status = chat?.status;
      return (
        status: status,
        blockedUserId: switch (status) {
          UiChatStatus_Blocked() => chat?.userId,
          _ => null,
        },
        blockedUserDisplayName: switch (status) {
          UiChatStatus_Blocked() => chat?.displayName,
          _ => null,
        },
        // The members list is a new instance on every state.
        isCurrentUserMember:
            cubit.state.members.isEmpty ||
            cubit.state.members.contains(ownUserId),
        isGroupChat: switch (chat?.chatType) {
          UiChatType_Group() => true,
          _ => false,
        },
        isConfirmed: chat?.isConfirmed ?? false,
        requestState: chat?.requestState,
        canAttach: cubit.state.canAttach,
      );
    });

    final bool showInactiveFooter =
        switch (status) {
          UiChatStatus_Pending() || UiChatStatus_Inactive() => true,
          _ => false,
        } ||
        (isGroupChat && !isCurrentUserMember);

    final bool showBlockedFooter =
        blockedUserId != null && blockedUserDisplayName != null;

    final bool experimentalFeatures = context.select(
      (UserSettingsCubit cubit) => cubit.state.experimentalFeaturesActive,
    );
    final pendingCommitFailed = context.select(
      (ChatDetailsCubit cubit) =>
          cubit.state.chat?.pendingCommitFailed ?? false,
    );
    final resyncFailed = context.select(
      (ChatDetailsCubit cubit) => cubit.state.chat?.resyncFailed ?? false,
    );
    final bool showPendingCommitBanner =
        experimentalFeatures && (pendingCommitFailed || resyncFailed);

    Widget footer = MessageComposer(
      scrollToBottomController: _scrollToBottomController,
      fileDropController: _fileDropController,
      textEditingController: widget.textEditingController,
    );
    if (requestState == ContactRequestState.closed) {
      footer = _ClosedRequestFooter(chatId: chatId);
    } else if (showInactiveFooter) {
      footer = const _InactiveChatFooter();
    } else if (showBlockedFooter) {
      footer = _BlockedChatFooter(
        chatId: chatId,
        userId: blockedUserId,
        displayName: blockedUserDisplayName,
      );
    } else if (!isConfirmed) {
      footer = const SizedBox.shrink();
    }
    final isNotice =
        footer is _ClosedRequestFooter ||
        footer is _InactiveChatFooter ||
        footer is _BlockedChatFooter;

    final scaffold = Scaffold(
      backgroundColor: MessageListView.backgroundColor(context),
      extendBodyBehindAppBar: true,
      appBar: const _ChatHeader(),
      body: Stack(
        children: [
          MessageListView(
            createMessageCubit: widget.createMessageCubit,
            scrollToBottomController: _scrollToBottomController,
          ),
          if (showPendingCommitBanner)
            Positioned(
              top: 0,
              left: 0,
              right: 0,
              child: SafeArea(
                bottom: false,
                child: Padding(
                  padding: const EdgeInsets.only(top: Chrome.barHeight),
                  child: _PendingCommitFailedBanner(resyncFailed: resyncFailed),
                ),
              ),
            ),
          Positioned.fill(
            top: null,
            child: ColoredBox(
              color: isNotice
                  ? MessageListView.backgroundColor(context)
                  : Colors.transparent,
              child: SafeArea(
                top: false,
                minimum: const EdgeInsets.only(bottom: S.s12),
                child: _MeasureHeight(
                  onChange: (height) {
                    _scrollToBottomController.composerHeight.value = height;
                  },
                  child: footer,
                ),
              ),
            ),
          ),
        ],
      ),
    );
    if (!DeviceType.isDesktop) {
      return scaffold;
    }
    return _FileDropArea(
      enabled: footer is MessageComposer && canAttach,
      onDrop: _fileDropController.drop,
      child: scaffold,
    );
  }
}

/// Covers the chat with the drop overlay while files are dragged over it, and
/// hands the dropped files to [onDrop].
class _FileDropArea extends StatefulWidget {
  const _FileDropArea({
    required this.enabled,
    required this.onDrop,
    required this.child,
  });

  final bool enabled;
  final ValueSetter<List<DropItem>> onDrop;
  final Widget child;

  @override
  State<_FileDropArea> createState() => _FileDropAreaState();
}

class _FileDropAreaState extends State<_FileDropArea> {
  bool _dragging = false;

  void _setDragging(bool dragging) {
    if (_dragging != dragging) setState(() => _dragging = dragging);
  }

  @override
  Widget build(BuildContext context) {
    // The target goes by its bounds, not by hit testing. A route pushed over
    // the chat would otherwise still take the drop.
    final enabled = widget.enabled && (ModalRoute.isCurrentOf(context) ?? true);
    // A target turned off mid-drag reports the exit while we build. We clear
    // the flag first, which keeps that exit from calling setState.
    if (!enabled) _dragging = false;
    return DropTarget(
      enable: enabled,
      onDragEntered: (_) => _setDragging(true),
      onDragExited: (_) => _setDragging(false),
      onDragDone: (details) => widget.onDrop(details.files),
      child: Stack(
        children: [
          widget.child,
          if (_dragging)
            Positioned.fill(
              child: DropOverlay(
                tokens: DropOverlayTokens.defaults(SemanticPalette.of(context)),
                label: AppLocalizations.of(context).chatScreen_dropFiles,
              ),
            ),
        ],
      ),
    );
  }
}

class _ChatHeader extends StatelessWidget implements PreferredSizeWidget {
  const _ChatHeader();

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final developerMode = context.select(
      (UserSettingsCubit cubit) => cubit.state.developerMode,
    );
    final (chatId, title, hasDetails, contactId) = context.select((
      ChatDetailsCubit cubit,
    ) {
      final chat = cubit.state.chat;
      // Currently, only confirmed chats have a chat details page.
      // The self-chat for multi-device is also excluded.
      final hasDetails = switch (chat?.chatType) {
        UiChatType_Group() ||
        UiChatType_Connection() => !(chat?.isSelfChat ?? false),
        _ => false,
      };
      final contactId = switch (chat?.chatType) {
        UiChatType_Connection(field0: final profile) => profile.userId,
        _ => null,
      };

      return (chat?.id, chat?.title(loc), hasDetails, contactId);
    });
    // The header leaves an unverified contact alone, the line only appears
    // once there is something to say.
    final verified = context.select(
      (UsersCubit cubit) =>
          contactId != null &&
          cubit.state.verification(userId: contactId) ==
              UiContactVerification.verified,
    );

    VoidCallback? onTap;
    if (hasDetails) {
      onTap = () => context.read<NavigationCubit>().openChatDetails();
    } else if (developerMode) {
      onTap = () => showChatDebugInfo(context);
    }

    final tokens = ChatHeaderBarTokens.current;
    return SafeArea(
      bottom: false,
      child: ChatHeaderBar(
        tokens: tokens,
        name: title ?? "",
        statusLabel: verified
            ? UiContactVerification.verified.label(loc)
            : null,
        statusIcon: verified ? UiContactVerification.verified.icon : null,
        avatar: ChatAvatar(chatId: chatId, size: tokens.avatarSize),
        onTap: onTap,
        onBack: context.breakpoint.isSmall ? () => _back(context) : null,
      ),
    );
  }

  /// The DS pattern renders its own back button, so the pop that the shared
  /// app-bar button used to run lives here.
  Future<void> _back(BuildContext context) async {
    final navigator = Navigator.of(context);
    final popped = await navigator.maybePop();
    if (!popped && context.mounted) {
      context.read<NavigationCubit>().pop();
    }
  }

  @override
  Size get preferredSize => const Size.fromHeight(Chrome.barHeight);
}

class _BlockedChatFooter extends StatelessWidget {
  const _BlockedChatFooter({
    required this.chatId,
    required this.userId,
    required this.displayName,
  });

  final ChatId chatId;
  final UiUserId userId;
  final String displayName;

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    final buttonWidth = context.breakpoint.isSmall ? double.infinity : null;
    return Container(
      padding: const EdgeInsets.all(S.s16),
      child: Column(
        children: [
          Text(loc.blockedChatFooter_message(displayName)),
          const SizedBox(height: S.s16),
          Wrap(
            runSpacing: S.s8,
            alignment: .center,
            children: [
              SizedBox(
                width: buttonWidth,
                child: DeleteContactButton(
                  chatId: chatId,
                  displayName: displayName,
                ),
              ),
              const SizedBox(width: S.s16),
              SizedBox(
                width: buttonWidth,
                child: ReportSpamButton(userId: userId),
              ),
              const SizedBox(width: S.s16),
              SizedBox(
                width: buttonWidth,
                child: UnblockContactButton(
                  userId: userId,
                  displayName: displayName,
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

/// Reports its child's height via [onChange] after every layout pass.
class _MeasureHeight extends SingleChildRenderObjectWidget {
  const _MeasureHeight({required this.onChange, required super.child});

  final ValueChanged<double> onChange;

  @override
  RenderObject createRenderObject(BuildContext context) {
    return _RenderMeasureHeight(onChange);
  }

  @override
  void updateRenderObject(
    BuildContext context,
    covariant _RenderMeasureHeight renderObject,
  ) {
    renderObject.onChange = onChange;
  }
}

class _RenderMeasureHeight extends RenderProxyBox {
  _RenderMeasureHeight(this.onChange);

  ValueChanged<double> onChange;
  double? _lastHeight;

  @override
  void performLayout() {
    super.performLayout();
    final h = size.height;
    if (_lastHeight == null || (_lastHeight! - h).abs() > 0.5) {
      _lastHeight = h;
      WidgetsBinding.instance.addPostFrameCallback((_) => onChange(h));
    }
  }
}

class _PendingCommitFailedBanner extends StatelessWidget {
  const _PendingCommitFailedBanner({required this.resyncFailed});

  final bool resyncFailed;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: SemanticPalette.of(context).function.warning.primary,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: S.s16, vertical: S.s8),
        child: Row(
          children: [
            Expanded(
              child: Text(
                resyncFailed
                    ? "Resync failed, chat is broken"
                    : "Pending commit stuck/failed",
                style: Theme.of(context).textTheme.bodySmall,
              ),
            ),
            Button(
              size: ButtonSize.small,
              type: ButtonType.primary,
              tone: ButtonTone.danger,
              onPressed: () => context.read<ChatDetailsCubit>().requestResync(),
              label: 'Resync',
            ),
          ],
        ),
      ),
    );
  }
}

/// Replaces the composer in the chat of a contact request that ended without a
/// connection. The chat is only a record by then, so the one thing left to do
/// with it is to delete it.
class _ClosedRequestFooter extends StatelessWidget {
  const _ClosedRequestFooter({required this.chatId});

  final ChatId chatId;

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    return Container(
      padding: const EdgeInsets.all(S.s16),
      alignment: .center,
      child: Button(
        onPressed: () => deleteClosedContactRequest(context, chatId),
        size: ButtonSize.current,
        type: ButtonType.secondary,
        tone: ButtonTone.danger,
        label: loc.closedContactRequest_delete,
      ),
    );
  }
}

class _InactiveChatFooter extends StatelessWidget {
  const _InactiveChatFooter();

  @override
  Widget build(BuildContext context) {
    final loc = AppLocalizations.of(context);
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.all(S.s16),
      child: Text(
        loc.inactiveChatFooter_message,
        textAlign: .center,
        style: Theme.of(context).textTheme.bodyMedium
            ?.copyWith(color: SemanticPalette.of(context).text.tertiary),
      ),
    );
  }
}
